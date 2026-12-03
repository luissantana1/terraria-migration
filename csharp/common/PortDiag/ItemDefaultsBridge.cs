using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.GameContent.Items;
using Terraria.Graphics.Shaders;
using Terraria.ID;

namespace Terraria.PortDiag;

// ABI 36 (plans/59 step 1, D8 and I36-003): the bridge for Item.SetDefaults. The managed item is packed into the native
// record, the native run applies SetDefaults (rust item/defaults.rs), and the record is applied back. Every registry value
// the run reads is passed with the call: Main.projHook and ItemID.Sets.IsAMaterial as the managed bool arrays (pinned for
// the call), the two dye lookups of the call's type, the variant conditions and Main.infectedSeed. The variant and the
// sound are not in the record: the variant is an id (D8) mapped to the managed ItemVariant, the sound is a name mapped to
// the SoundID object. The colour is a native output (the last write, or the reset), set from the run; the reference fields
// ResetStats clears are reset here.
internal static unsafe class ItemDefaultsBridge
{
	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_item_set_defaults(int itemType, int variantArg, uint conditions, int infectedSeed, int dyeType, int dyeArmor, int dyeHair, int dyeType2, int dyeArmor2, int dyeHair2, int itemCount, byte* projHook, int projLen, byte* isAMaterial, int materialLen, NativeItemRecord* record, DefaultsOut* result);

	[StructLayout(LayoutKind.Sequential)]
	internal struct DefaultsOut
	{
		public int Variant;
		public int SoundKind;
		public IntPtr SoundPtr;
		public int SoundLen;
		public int ColorKind;
		public int ColorR, ColorG, ColorB, ColorA;
		public int RebuildTooltip;
		public int DyeRequest;
	}

	/// The native run's shadow state: the record and the colour it leaves.
	internal sealed class ShadowState
	{
		public NativeItemRecord Rec;
		public Color Color;
	}

	/// Returned by the native run when it read the dye of another type (the record's `type` changed in the switch): the
	/// bridge answers with that type's dye values and runs again.
	private const int ErrDyeRequest = -9;

	internal const int SoundNone = 0, SoundNull = 1, SoundName = 2;

	private static readonly bool LiveOn = Environment.GetEnvironmentVariable("ITEM_DEFAULTS_LIVE") == "1";
	private static readonly bool ShadowOn = Environment.GetEnvironmentVariable("ITEM_DEFAULTS_SHADOW") == "1";
	private static readonly Dictionary<string, LegacySoundStyle> _sounds = new Dictionary<string, LegacySoundStyle>();
	private static readonly MethodInfo VariantSetter = typeof(Item).GetProperty("Variant", BindingFlags.Public | BindingFlags.Instance).GetSetMethod(true);
	private static int _liveCalls, _liveManaged, _liveErrors, _shadowCalls, _shadowMismatches, _shadowRefused;
	// ITEM_TIMING=1 (measurement only): the wall time of the live route (the native run and the apply), summed.
	private static readonly bool TimingOn = PortDiagEnv.Get("ITEM_TIMING") == "1";
	private static long _liveTicks;

	static ItemDefaultsBridge()
	{
		if (LiveOn || ShadowOn) AppDomain.CurrentDomain.ProcessExit += (sender, e) => Console.WriteLine("[ITEM] defaults hook: " + Counters());
	}

	/// True when the hook routes SetDefaults through the native run (ITEM_DEFAULTS_LIVE=1).
	internal static bool Live => LiveOn;

	/// The live route of `Item.SetDefaults(type, variant)`: applies the native run to `item` and returns true. Returns
	/// false, leaving `item` untouched, for the managed body: a negative type or a native error (the first three are
	/// printed).
	internal static bool TryLive(Item item, int type, ItemVariant variant)
	{
		if (!TimingOn) return TryLiveCore(item, type, variant);
		long start = Stopwatch.GetTimestamp();
		try { return TryLiveCore(item, type, variant); }
		finally { _liveTicks += Stopwatch.GetTimestamp() - start; }
	}

	private static bool TryLiveCore(Item item, int type, ItemVariant variant)
	{
		if (!LiveOn || type < 0) return false;
		_liveCalls++;
		if (!RunNative(item, type, variant, out NativeItemRecord rec, out DefaultsOut o, out int code))
		{
			_liveErrors++;
			if (_liveErrors <= 3) Console.WriteLine("[ITEM] live SetDefaults(" + type + ") native code " + code + "; managed body runs");
			return false;
		}
		Apply(item, ref rec, o);
		return true;
	}

	/// The shadow route: the native run on the item's state before the managed body (which the caller runs after this).
	/// Null when shadow is off or the native run refuses.
	internal static ShadowState ShadowBegin(Item item, int type, ItemVariant variant)
	{
		if (!ShadowOn || type < 0) return null;
		if (!RunNative(item, type, variant, out NativeItemRecord rec, out DefaultsOut o, out int code))
		{
			_shadowRefused++;
			if (_shadowRefused <= 3) Console.WriteLine("[ITEM] shadow SetDefaults(" + type + ") native refused: code " + code);
			return null;
		}
		return new ShadowState { Rec = rec, Color = ColorOf(o) };
	}

	/// Compares the managed body's result with the native run from ShadowBegin (the record and the colour).
	internal static void ShadowCompare(Item managed, ShadowState native, int type)
	{
		if (native == null) return;
		_shadowCalls++;
		NativeItemRecord m = default;
		ItemRecordBridge.Pack(managed, ref m);
		NativeItemRecord n = native.Rec;
		string diff = ItemRecordBridge.FirstDifference(&m, &n);
		if (diff == null && managed.color != native.Color) diff = "color";
		if (diff != null)
		{
			_shadowMismatches++;
			if (_shadowMismatches <= 3) Console.WriteLine("[ITEM] shadow SetDefaults(" + type + ") differs at " + diff);
		}
	}

	/// The colour the native run leaves (`color` is not in the record): the reset value, a literal, or a colour of the
	/// local player (`Main.player[Main.myPlayer]`, read here: the run names the source).
	internal static Color ColorOf(DefaultsOut o)
	{
		switch (o.ColorKind)
		{
			case 0: return default;
			case 1: return new Color((byte)o.ColorR, (byte)o.ColorG, (byte)o.ColorB, (byte)o.ColorA);
			case 2: return Main.player[Main.myPlayer].hairColor;
			case 3: return Main.player[Main.myPlayer].pantsColor;
			case 4: return Main.player[Main.myPlayer].shirtColor;
			case 5: return Main.player[Main.myPlayer].skinColor;
			default: throw new InvalidOperationException("unknown colour kind " + o.ColorKind);
		}
	}

	internal static string Counters()
	{
		return "live calls " + _liveCalls + ", managed " + _liveManaged + ", errors " + _liveErrors
			+ "; shadow calls " + _shadowCalls + ", mismatches " + _shadowMismatches + ", refused " + _shadowRefused
			+ (TimingOn ? "; timing live route " + (_liveTicks * 1000.0 / Stopwatch.Frequency).ToString("F3", System.Globalization.CultureInfo.InvariantCulture) + " ms total, "
				+ (_liveCalls > 0 ? (_liveTicks * 1000000.0 / Stopwatch.Frequency / _liveCalls).ToString("F2", System.Globalization.CultureInfo.InvariantCulture) : "0") + " us per call" : "");
	}

	/// `Item.SetDefaults(type, variant)` through the native run, for the sweep: applies to `item` and returns true, or
	/// false with `code` set on a native error.
	internal static bool SetDefaults(Item item, int type, ItemVariant variant, out int code)
	{
		if (!RunNative(item, type, variant, out NativeItemRecord rec, out DefaultsOut o, out code)) return false;
		ItemRecordBridge.Apply(item, ref rec);
		VariantSetter.Invoke(item, new object[] { VariantOf(o.Variant) });
		if (o.SoundKind == SoundName) item.UseSound = SoundByName(Encoding.UTF8.GetString((byte*)o.SoundPtr, o.SoundLen));
		else if (o.SoundKind == SoundNull) item.UseSound = null;
		item.color = ColorOf(o);
		return true;
	}

	/// The native run on `item`'s packed state, without writing it back. The registry arrays are pinned for the call.
	private static bool RunNative(Item item, int type, ItemVariant variant, out NativeItemRecord rec, out DefaultsOut o, out int code)
	{
		code = 0;
		rec = default;
		o = default;
		int variantArg = variant == null ? -1 : VariantId(variant);
		if (variantArg == -2) { code = -8; return false; }
		ItemRecordBridge.Pack(item, ref rec);
		bool[] hook = Main.projHook;
		bool[] material = ItemID.Sets.IsAMaterial;
		// Locals are the addresses taken (out parameters may be fields, which the GC can move).
		NativeItemRecord r = rec;
		DefaultsOut d = default;
		uint conditions = Conditions();
		// Two dye slots: the call's own type, and the type a nested SetDefaults reads (the first run asks for it).
		int dyeType = type, dyeType2 = -1;
		int rc = 0;
		for (int attempt = 0; attempt < 4; attempt++)
		{
			r = rec;
			d = default;
			fixed (bool* h = hook)
			fixed (bool* m = material)
			{
				rc = trs_item_set_defaults(type, variantArg, conditions, Main.infectedSeed ? 1 : 0,
					dyeType, GameShaders.Armor.GetShaderIdFromItemId(dyeType), GameShaders.Hair.GetShaderIdFromItemId(dyeType),
					dyeType2, dyeType2 < 0 ? 0 : GameShaders.Armor.GetShaderIdFromItemId(dyeType2), dyeType2 < 0 ? 0 : GameShaders.Hair.GetShaderIdFromItemId(dyeType2),
					ItemID.Count, (byte*)h, hook.Length, (byte*)m, material.Length, &r, &d);
			}
			if (rc != ErrDyeRequest) break;
			dyeType2 = d.DyeRequest;
		}
		rec = r;
		o = d;
		if (rc != 0) { code = rc; return false; }
		return true;
	}

	/// Writes the native outputs to `item`: the record, the variant, the sound, and the reference fields that ResetStats
	/// clears (`color`, `ToolTip`, `BestiaryNotes`, `shopCustomPrice`, the name override); then RebuildTooltip, as the body does.
	private static void Apply(Item item, ref NativeItemRecord rec, DefaultsOut o)
	{
		ItemRecordBridge.Apply(item, ref rec);
		VariantSetter.Invoke(item, new object[] { VariantOf(o.Variant) });
		if (o.SoundKind == SoundName) item.UseSound = SoundByName(Encoding.UTF8.GetString((byte*)o.SoundPtr, o.SoundLen));
		else if (o.SoundKind == SoundNull) item.UseSound = null;
		item.color = ColorOf(o);
		item.ToolTip = null;
		item.BestiaryNotes = null;
		item.shopCustomPrice = null;
		item.ClearNameOverride();
		if (o.RebuildTooltip != 0) item.RebuildTooltip();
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

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl)] private static extern int trs_item_set_world_conditions(uint bits);

	/// Pushes the variant conditions and Main.infectedSeed (bit 16) for the native envs that set item defaults outside
	/// trs_item_set_defaults (world items, loot, drops, the player's pickups). Called where each bridge packs its world.
	internal static void PushWorldConditions()
	{
		uint bits = Conditions();
		if (Main.infectedSeed) bits |= 1u << 16;
		trs_item_set_world_conditions(bits);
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
