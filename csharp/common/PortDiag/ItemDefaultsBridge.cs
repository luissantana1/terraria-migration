using System;
using System.Collections.Generic;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using Terraria.GameContent.Items;
using Terraria.Graphics.Shaders;
using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// ABI 36 (plans/59 step 1, D8 and I36-003): the production bridge for Item.SetDefaults. The managed item is packed into
// the native record, the native run applies SetDefaults (rust item/defaults.rs), and the record is applied back. The
// registry tables (the item count, Main.projHook, the two dye lookups for every item id) are pushed once; the world
// conditions of the variants and Main.infectedSeed come in with each call. The variant and the sound are not in the
// record: the variant is an id (D8) that this bridge maps to the managed ItemVariant, and the sound is a name that it
// maps to the SoundID object. Presentation (color, ToolTip) is not in the record and stays with the managed call.
internal static unsafe class ItemDefaultsBridge
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_item_env_set(int itemCount, byte* projHook, int projLen, int* dyeArmor, int* dyeHair, int dyeLen, byte* isAMaterial, int materialLen);
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_item_set_defaults(int itemType, int variantArg, uint conditions, int infectedSeed, NativeItemRecord* record, DefaultsOut* result);

	[StructLayout(LayoutKind.Sequential)]
	internal struct DefaultsOut
	{
		public int Variant;
		public int SoundKind;
		public IntPtr SoundPtr;
		public int SoundLen;
	}

	internal const int SoundNone = 0, SoundNull = 1, SoundName = 2;

	private static bool _pushed;
	private static readonly Dictionary<string, LegacySoundStyle> _sounds = new Dictionary<string, LegacySoundStyle>();

	/// Pushes the registry tables once. False if the native library rejects them (the caller stays managed).
	internal static bool EnsureTables()
	{
		if (_pushed) return true;
		int n = ItemID.Count;
		bool[] hook = Main.projHook;
		byte[] hookBytes = new byte[hook.Length];
		for (int i = 0; i < hook.Length; i++) hookBytes[i] = hook[i] ? (byte)1 : (byte)0;
		int[] armor = new int[n];
		int[] hair = new int[n];
		byte[] material = new byte[n];
		for (int i = 0; i < n; i++)
		{
			armor[i] = GameShaders.Armor.GetShaderIdFromItemId(i);
			hair[i] = GameShaders.Hair.GetShaderIdFromItemId(i);
			material[i] = ItemID.Sets.IsAMaterial[i] ? (byte)1 : (byte)0;
		}
		int rc;
		fixed (byte* h = hookBytes)
		fixed (int* a = armor)
		fixed (int* b = hair)
		fixed (byte* m = material)
		{
			rc = trs_item_env_set(n, h, hookBytes.Length, a, b, n, m, n);
		}
		if (rc != 0)
		{
			Console.WriteLine("[ITEM] defaults tables rejected: code " + rc);
			return false;
		}
		_pushed = true;
		return true;
	}

	/// The variant id of a managed variant (D8: 1 Stronger, 2 Weaker, 3 Rebalanced, 4 Enabled, 5 DisabledBossSummon),
	/// 0 for null, -2 for a variant this table does not know.
	internal static int VariantId(ItemVariant v)
	{
		if (v == null) return 0;
		if (v == ItemVariants.StrongerVariant) return 1;
		if (v == ItemVariants.WeakerVariant) return 2;
		if (v == ItemVariants.RebalancedVariant) return 3;
		if (v == ItemVariants.EnabledVariant) return 4;
		if (v == ItemVariants.DisabledBossSummonVariant) return 5;
		return -2;
	}

	internal static ItemVariant VariantOf(int id)
	{
		switch (id)
		{
			case 0: return null;
			case 1: return ItemVariants.StrongerVariant;
			case 2: return ItemVariants.WeakerVariant;
			case 3: return ItemVariants.RebalancedVariant;
			case 4: return ItemVariants.EnabledVariant;
			case 5: return ItemVariants.DisabledBossSummonVariant;
			default: throw new InvalidOperationException("unknown variant id " + id);
		}
	}

	/// The condition bits (bit k-1 is CONDITION k of `item::variant_table`): Remix, Get Good, Mechdusa, Skyblock.
	internal static uint Conditions()
	{
		uint m = 0;
		if (ItemVariants.RemixWorld.IsMet()) m |= 1u << 0;
		if (ItemVariants.GetGoodWorld.IsMet()) m |= 1u << 1;
		if (ItemVariants.MechdusaWorld.IsMet()) m |= 1u << 2;
		if (ItemVariants.SkyblockWorld.IsMet()) m |= 1u << 3;
		return m;
	}

	/// `Item.SetDefaults(type, variant)` through the native run. `variant` null is the world's choice. False with `code`
	/// set on a native error (the item is then unchanged).
	internal static bool SetDefaults(Item item, int type, ItemVariant variant, out int code)
	{
		code = 0;
		if (!EnsureTables()) { code = -2; return false; }
		NativeItemRecord rec = default;
		ItemRecordBridge.Pack(item, ref rec);
		int variantArg = variant == null ? -1 : VariantId(variant);
		if (variantArg == -2) { code = -8; return false; }
		DefaultsOut o = default;
		int rc = trs_item_set_defaults(type, variantArg, Conditions(), Main.infectedSeed ? 1 : 0, &rec, &o);
		if (rc != 0) { code = rc; return false; }
		ItemRecordBridge.Apply(item, ref rec);
		VariantSetter.Invoke(item, new object[] { VariantOf(o.Variant) });
		if (o.SoundKind == SoundName)
		{
			string name = Encoding.UTF8.GetString((byte*)o.SoundPtr, o.SoundLen);
			item.UseSound = SoundByName(name);
		}
		else if (o.SoundKind == SoundNull)
		{
			item.UseSound = null;
		}
		return true;
	}

	private static readonly MethodInfo VariantSetter = typeof(Item).GetProperty("Variant", BindingFlags.Public | BindingFlags.Instance).GetSetMethod(true);

	/// `SoundID.<field>` as the managed object (the name is the pristine statement's, e.g. "SoundID.Item1").
	internal static LegacySoundStyle SoundByName(string name)
	{
		if (_sounds.TryGetValue(name, out LegacySoundStyle s)) return s;
		const string prefix = "SoundID.";
		if (!name.StartsWith(prefix, StringComparison.Ordinal)) throw new InvalidOperationException("sound name " + name);
		FieldInfo f = typeof(SoundID).GetField(name.Substring(prefix.Length), BindingFlags.Public | BindingFlags.Static);
		if (f == null) throw new InvalidOperationException("no SoundID field for " + name);
		s = (LegacySoundStyle)f.GetValue(null);
		_sounds[name] = s;
		return s;
	}
}
