using System;
using System.Collections.Generic;
using System.Reflection;
using System.Runtime.ExceptionServices;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.GameContent;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.Drawing;
using Terraria.ID;
using Terraria.Testing;

namespace Terraria.PortDiag;

// Plan 72, 10b-11: the item services (`GetPickedUpByMonsters_Special`, `GetPickedUpByMonsters_Money`, `UpdateItem_VisualEffects`,
// `GetShimmered`, `ShimmerEffect`), `Player.ItemSpace`, `Item.Prefix`, `CraftingRequests.CraftItem` (single player and the linked player) and
// `Main.ReforgeItemInReforgeSlot` run natively (`terraria_rs` `item_fx`, `item/prefix.rs`). The rewriter mode `item-fx-native` puts the call
// first in each method. The dust and rand operations are NpcHitBridge's; the calls from 200 are here. With RUST_LIVE off, or when the library
// or the layout check fails, the managed bodies run unchanged. A managed exception inside an op stops the native body and is rethrown.
[StructLayout(LayoutKind.Sequential)]
internal struct ItemFxCtx
{
	public uint Color;
	public float EssScale, DemonTorch;
	public int DiscoR, DiscoG, DiscoB, NetMode, MyPlayer, MoonPhase, MaxNpcs, Flags;
}

[StructLayout(LayoutKind.Sequential)]
internal struct ItemFxNpc
{
	public int Active, Type, LifeMax, Spared, ExtraValue, RealLife;
	public float PosX, PosY;
	public int Width, Height;
}

[StructLayout(LayoutKind.Sequential)]
internal struct ItemFxSlot
{
	public int Type, Stack, MaxStack, Flags;
}

internal static unsafe class ItemFxBridge
{
	private const CallingConvention C = CallingConvention.Cdecl;
	[DllImport("terraria_rs", CallingConvention = C)] private static extern int trs_item_fx_layout(int* sizes);
	[DllImport("terraria_rs", CallingConvention = C)] private static extern int trs_item_fx(int which, NativeItemWorld* row, ItemFxCtx* ctx, ItemFxNpc* npcs, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = C)] private static extern int trs_item_fx_shimmer_effect(float x, float y, int netMode, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = C)] private static extern int trs_item_fx_reforge(float x, float y, float gravDir, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = C)] private static extern int trs_item_fx_recipe(int recipe, int* output, int cap);
	[DllImport("terraria_rs", CallingConvention = C)] private static extern int trs_item_fx_craft(int recipe, int qty, int quick, int alchemyTable, int* owned, int* rows, int* boxes, int boxCount, IntPtr host);
	[DllImport("terraria_rs", CallingConvention = C)] private static extern int trs_item_fx_space(NativeItemRecord* item, ItemFxSlot* slots, int bankLen);
	[DllImport("terraria_rs", CallingConvention = C)] private static extern int trs_item_prefix(int want, int accessory, int vanity, uint inext, int* seed, NativeItemRecord* record, int* top, uint* outInext, int* outSeed);

	private const BindingFlags All = BindingFlags.Static | BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic;
	private const int THREW = int.MinValue;
	private static int _ready = -1; // -1 not checked, 0 off, 1 on
	private static NpcHitBridge.HostOp _op; // kept alive for the native side
	private static IntPtr _opPtr;
	private static ItemFxNpc* _npcs;
	/// The managed bodies run while this is set (the differential checks, the prefix sweep).
	internal static bool Off;
	/// Runs per native method: special, money, visuals, shimmered, shimmer effect, space, prefix, craft, reforge.
	internal static readonly long[] Calls = new long[9];

	// The run in progress: the item of the row, or the craft.
	private static Exception _pending;
	private static WorldItem _item;
	private static NativeItemWorld* _row;
	private static Recipe _recipe;
	private static Item[][] _boxes;
	private static int[] _boxIndex, _boxStart, _boxLen;
	private static int* _rows;

	public static bool Live
	{
		get
		{
			if (_ready >= 0) return _ready == 1 && !Off;
			_ready = 0;
			if (!PortDiagEnv.RustLive) return false;
			try
			{
				int* s = stackalloc int[4];
				if (trs_item_fx_layout(s) != 0 || s[0] != Marshal.SizeOf<ItemFxCtx>() || s[1] != Marshal.SizeOf<ItemFxNpc>() || s[2] != Marshal.SizeOf<ItemFxSlot>() || s[3] != sizeof(NativeItemWorld))
				{
					Console.WriteLine("[ITEM-FX] layout mismatch (native " + s[0] + " " + s[1] + " " + s[2] + " " + s[3] + "); the item services stay managed");
					return false;
				}
				_npcs = (ItemFxNpc*)Marshal.AllocHGlobal(sizeof(ItemFxNpc) * (Main.maxNPCs + 1));
				_op = Op;
				_opPtr = Marshal.GetFunctionPointerForDelegate(_op);
				_ready = 1;
				Console.WriteLine("[ITEM-FX] item services, ItemSpace, prefix rolls, crafting and the reforge run natively");
				return !Off;
			}
			catch (Exception e)
			{
				Console.WriteLine("[ITEM-FX] native item services unavailable, they stay managed: " + e.Message);
				return false;
			}
		}
	}

	private static float F(int bits) => *(float*)&bits;
	private static int B(float f) => *(int*)&f;
	private static T Bind<T>(Type t, string name, params Type[] args) where T : class => (T)(object)Delegate.CreateDelegate(typeof(T), t.GetMethod(name, All, null, args, null));

	// The row's values go to the managed item. A changed type takes its defaults first, for the fields a row does not hold (sounds, colour).
	private static void Store()
	{
		int t = _row->Inner.type;
		if (t > 0 && t != _item.inner.type) _item.inner.SetDefaults(t);
		ItemBridge.UnpackRow(_item, ref *_row);
	}

	private static void FillNpcs()
	{
		for (int i = 0; i <= Main.maxNPCs; i++)
		{
			NPC n = Main.npc[i];
			ItemFxNpc r = default;
			if (n != null && n.active)
			{
				r.Active = 1; r.Type = n.type; r.LifeMax = n.lifeMax; r.Spared = n.friendly || n.immortal || n.dontTakeDamage || n.SpawnedFromStatue ? 1 : 0;
				r.ExtraValue = n.extraValue; r.RealLife = n.realLife; r.PosX = n.position.X; r.PosY = n.position.Y; r.Width = n.width; r.Height = n.height;
			}
			_npcs[i] = r;
		}
	}

	private static void FillRows()
	{
		for (int k = 0; k < _boxes.Length; k++)
		{
			int* at = _rows + _boxStart[k] * 2;
			Item[] items = _boxes[k];
			for (int i = 0; i < _boxLen[k]; i++) { at[i * 2] = items[i].type; at[i * 2 + 1] = items[i].stack; }
		}
	}

	private static Func<Recipe, Item> _createResult;
	private static readonly FieldInfo CooldownField = typeof(Main).GetField("reforgeCooldown", All);

	private static int CallWith(int code, int* x)
	{
		switch (code)
		{
		case 200: Lighting.AddLight(x[0], x[1], F(x[2]), F(x[3]), F(x[4])); return 0;
		case 201: Lighting.AddLight(new Vector2(F(x[0]), F(x[1])), x[2]); return 0;
		case 202: Store(); _item.SyncItem(); return 0;
		case 203: NPC.TransformCopperSlime(x[0]); return 0;
		case 204:
		{
			NPC n = Main.npc[x[0]];
			n.extraValue += x[1];
			if (Main.netMode == 0) n.moneyPing(_item.position);
			else NetMessage.SendData(92, -1, -1, null, x[2], x[1], _item.position.X, _item.position.Y);
			return 0;
		}
		case 205: Store(); _item.TurnToAir(); ItemBridge.PackRow(_item, ref *_row); return 0;
		case 206: WorldItem.ShimmerEffect(new Vector2(F(x[0]), F(x[1]))); return 0;
		case 207: Store(); _item.SpawnShimmeredItem(x[0], x[1], x[2]); return 0;
		case 208: Main.player[Main.myPlayer].AddCoinLuck(new Vector2(F(x[0]), F(x[1])), x[2]); return 0;
		case 209: NetMessage.SendData(146, -1, -1, null, 1, F(x[0]), F(x[1]), x[2]); return 0;
		case 210: FillNpcs(); return 0;
		case 211: Main.StartSlimeRain(); return 0;
		case 212: NPC.unlockedSlimeRainbowSpawn = true; NetMessage.SendData(7); return 0;
		case 213: return NPC.NewNPC(_item.GetNPCSource_FromThis(), x[0], x[1], x[2]);
		case 214: Main.npc[x[0]].velocity = new Vector2(F(x[1]), F(x[2])); Main.npc[x[0]].shimmerTransparency = 1f; return 0;
		case 215: WorldGen.CheckAchievement_RealEstateAndTownSlimes(); return 0;
		case 216: return NPC.GetAvailableAmountOfNPCsToSpawnUpToSlot(x[0], Main.maxNPCs);
		case 217: return NPC.ReleaseNPC(x[0], x[1], x[2], x[3], x[4]);
		case 218: Main.npc[x[0]].shimmerTransparency = 1f; return 0;
		case 219: AchievementsHelper.NotifyProgressionEvent(x[0]); return 0;
		case 220: NetMessage.SendData(146, -1, -1, null, 0, F(x[0]), F(x[1])); return 0;
		case 221: SoundEngine.PlaySound(SoundID.Item176, x[0], x[1]); return 0;
		case 240:
		{
			Item[] items = _boxes[x[0]];
			if (x[2] > 0) items[x[1]].stack = x[2];
			else items[x[1]] = new Item();
			if (_boxIndex[x[0]] >= 0) NetMessage.SendData(32, -1, -1, null, _boxIndex[x[0]], x[1]);
			return 0;
		}
		case 241:
			_createResult ??= Bind<Func<Recipe, Item>>(typeof(CraftingRequests), "CreateResult", typeof(Recipe));
			Main.CraftItem_GrantItem(_recipe, _createResult(_recipe), x[0] != 0);
			FillRows();
			return 0;
		case 242: Recipe.SubtractOwnedItem(new Recipe.RequiredItemEntry(x[0], x[1])); return 0;
		case 243: CraftingEffects.OnCraft(_recipe, x[0] != 0); return 0;
		case 244:
		{
			Item c = FakeCursorItem.Item.IsAir ? Main.mouseItem : FakeCursorItem.Item;
			x[0] = c.IsAir ? 1 : 0; x[1] = c.CanHavePrefixes() ? 1 : 0; x[2] = c.type; x[3] = c.prefix; x[4] = c.stack; x[5] = c.maxStack;
			return 0;
		}
		case 245: Invariant.Assert(false, "Not enough items for local craft"); return 0;
		case 250:
		{
			Main.reforgeItem.ResetPrefix();
			Main.reforgeItem.Prefix(-2, out bool top);
			return top ? 1 : 0;
		}
		case 251: PopupText.NewText(x[0] != 0 ? PopupTextContext.ItemReforge_Best : PopupTextContext.ItemReforge, Main.reforgeItem, Main.LocalPlayer.Center, Main.reforgeItem.stack, noStack: true); return 0;
		case 252:
			if (x[0] == 0) SoundEngine.PlaySound(SoundID.Item37);
			else { SoundEngine.PlaySound(SoundID.BestReforge); CooldownField.SetValue(null, 60); }
			return 0;
		case 253:
			ParticleOrchestrator.RequestParticleSpawn(clientOnly: true, x[0] != 0 ? ParticleOrchestraType.BestReforge : ParticleOrchestraType.RainbowRodHit, new ParticleOrchestraSettings
			{
				PositionInWorld = new Vector2(F(x[1]), F(x[2])),
				MovementVector = new Vector2(F(x[3]), F(x[4]))
			}, Main.myPlayer);
			return 0;
		default: throw new InvalidOperationException("item fx: unknown call " + code);
		}
	}

	private static int Op(int op, int a, int b, int* args)
	{
		if (op == 30) return 0; // the HitEffect frame's snapshot refresh: there is no NPC here
		try
		{
			args[14] = op == 41 ? CallWith(a, args) : NpcHitBridge.Op2(op, a, b, args);
			return 0;
		}
		catch (Exception e)
		{
			_pending = e;
			return THREW;
		}
	}

	// Status 0 ran, 1 refused (the managed body runs), 2 a managed exception (rethrown), else the module goes off.
	private static bool Done(int status, Exception e, int which)
	{
		Calls[which]++;
		if (status == 0) return true;
		if (status == 2 && e != null) ExceptionDispatchInfo.Capture(e).Throw();
		Console.WriteLine("[ITEM-FX] native call failed (method " + which + ", status " + status + ")" + (status == 1 ? "; managed body runs" : "; the item services stay managed from now on"));
		if (status != 1) _ready = 0;
		return false;
	}

	private static bool RunItem(WorldItem w, int which)
	{
		ItemFxCtx c = default;
		c.Color = w.color.PackedValue; c.EssScale = Main.essScale; c.DemonTorch = Main.demonTorch;
		c.DiscoR = Main.DiscoR; c.DiscoG = Main.DiscoG; c.DiscoB = Main.DiscoB;
		c.NetMode = Main.netMode; c.MyPlayer = Main.myPlayer; c.MoonPhase = Main.moonPhase; c.MaxNpcs = Main.maxNPCs;
		c.Flags = (NPC.unlockedSlimeCopperSpawn ? 1 : 0) | (NPC.unlockedSlimeRainbowSpawn ? 2 : 0) | (Main.slimeRain ? 4 : 0) | (WorldGen.crimson ? 8 : 0) | (Main.remixWorld ? 16 : 0);
		NativeItemWorld row = default;
		ItemBridge.PackRow(w, ref row);
		WorldItem si = _item; NativeItemWorld* sr = _row; Exception se = _pending;
		_item = w; _row = &row; _pending = null;
		int status; Exception e;
		try
		{
			status = trs_item_fx(which, &row, &c, _npcs, _opPtr);
			e = _pending;
			if (status == 0 && which != 2) Store();
		}
		finally { _item = si; _row = sr; _pending = se; }
		return Done(status, e, which);
	}

	// Each true when the native body ran.
	public static bool Special(WorldItem w)
	{
		if (w.type != 89 && w.type != 3507) return true; // the native body's own first check, without a row
		return RunItem(w, 0);
	}
	public static bool Money(WorldItem w) => RunItem(w, 1);
	public static bool Visuals(WorldItem w) => RunItem(w, 2);
	public static bool GetShimmered(WorldItem w) => RunItem(w, 3);

	public static bool ShimmerEffect(Vector2 at)
	{
		Exception se = _pending; _pending = null;
		int status; Exception e;
		try { status = trs_item_fx_shimmer_effect(at.X, at.Y, Main.netMode, _opPtr); e = _pending; }
		finally { _pending = se; }
		return Done(status, e, 4);
	}

	public static bool Reforge()
	{
		Player p = Main.LocalPlayer;
		Vector2 c = p.MountedCenter;
		Exception se = _pending; _pending = null;
		int status; Exception e;
		try { status = trs_item_fx_reforge(c.X, c.Y, p.gravDir, _opPtr); e = _pending; }
		finally { _pending = se; }
		return Done(status, e, 8);
	}

	private static void PackSlot(Item s, ItemFxSlot* r)
	{
		r->Type = s.type; r->Stack = s.stack; r->MaxStack = s.maxStack;
		r->Flags = s.prefix | (s.favorited && s.type != 0 && s.OnlyNeedOneInInventory() ? 256 : 0);
	}

	/// `Player.ItemSpace(Item)`.
	public static bool ItemSpace(Player p, Item item, out Player.ItemSpaceStatus status)
	{
		status = default;
		Item[] bank = p.IsVoidVaultEnabled ? p.bank4.item : null;
		int n = bank == null ? 0 : bank.Length;
		ItemFxSlot* slots = stackalloc ItemFxSlot[58 + n];
		for (int i = 0; i < 58; i++) PackSlot(p.inventory[i], slots + i);
		for (int i = 0; i < n; i++) PackSlot(bank[i], slots + 58 + i);
		NativeItemRecord rec = default;
		ItemRecordBridge.Pack(item, ref rec);
		int r = trs_item_fx_space(&rec, slots, n);
		if (r < 0) return Done(1, null, 5);
		status = new Player.ItemSpaceStatus((r & 1) != 0, (r & 2) != 0);
		Calls[5]++;
		return true;
	}

	[ThreadStatic] private static int[] _seed;

	/// `Item.Prefix(int, out bool)`: the stream is `WorldGen.genRand` while a world is made or loaded, `Main.rand` otherwise.
	public static bool Prefix(Item item, int want, out bool top, out bool result)
	{
		top = false; result = false;
		if (!WorldGen.isGeneratingOrLoadingWorld && Main.rand == null) Main.rand = new Terraria.Utilities.UnifiedRandom();
		if (want == 0) return true;
		var rand = WorldGen.isGeneratingOrLoadingWorld ? WorldGen.genRand : Main.rand;
		int[] seed = _seed ??= new int[56];
		if (!UnifiedRandomBridge.ReadManagedState(rand, out uint inext, seed)) return false;
		NativeItemRecord r = default;
		ItemRecordBridge.Pack(item, ref r);
		int* after = stackalloc int[56];
		int isTop = 0, code; uint next = 0; bool drew;
		fixed (int* s = seed)
		{
			code = trs_item_prefix(want, item.accessory ? 1 : 0, item.vanity ? 1 : 0, inext, s, &r, &isTop, &next, after);
			if (code < 0) return Done(1, null, 6);
			drew = next != inext;
			for (int i = 0; i < 56 && !drew; i++) drew = s[i] != after[i];
			if (drew) for (int i = 0; i < 56; i++) s[i] = after[i];
		}
		if (drew) UnifiedRandomBridge.WriteManagedState(rand, next, seed);
		Calls[6]++;
		if (code == 0) return true;
		top = isTop != 0; result = true;
		if (want == -3) return true;
		item.damage = r.damage; item.useAnimation = r.useAnimation; item.useTime = r.useTime; item.reuseDelay = r.reuseDelay; item.mana = r.mana;
		item.knockBack = r.knockBack; item.scale = r.scale; item.shootSpeed = r.shootSpeed; item.crit = r.crit; item.bonusTagDamage = r.bonusTagDamage;
		item.armorPenetration = r.armorPenetration; item.rare = r.rare; item.value = r.value; item.prefix = r.prefix;
		return true;
	}

	private static readonly FieldInfo OwnedField = typeof(Recipe).GetField("_ownedItems", All);

	/// `CraftingRequests.CraftItem` for a local craft: single player, or the linked host's player. A multiplayer client's request path stays
	/// managed until step 13.
	public static bool CraftItem(Recipe recipe, int qty, bool quick)
	{
		if (Main.netMode != 0 && !LinkedLocal.Active) return false;
		int index = Array.IndexOf(Main.recipe, recipe);
		int* keys = stackalloc int[64];
		int n = index < 0 ? -1 : trs_item_fx_recipe(index, keys, 64);
		if (n < 0 || keys[0] != recipe.createItem.type || keys[1] != recipe.createItem.stack) return Done(1, null, 7);
		var have = (Dictionary<int, int>)OwnedField.GetValue(null);
		int* owned = stackalloc int[n + 1];
		for (int i = 0; i < n; i++)
		{
			if (recipe.requiredItemQuickLookup[i].itemIdOrRecipeGroup != keys[2 + i * 2] || recipe.requiredItemQuickLookup[i].stack != keys[3 + i * 2]) return Done(1, null, 7);
			owned[i] = have.TryGetValue(keys[2 + i * 2], out int v) ? v : 0;
		}
		Recipe rr = _recipe; Item[][] sb = _boxes; int[] si = _boxIndex, ss = _boxStart, sl = _boxLen; int* sr = _rows; Exception se = _pending;
		List<Chest> chests = Recipe._recipeChests;
		int count = chests.Count + 1;
		_recipe = recipe; _pending = null;
		_boxes = new Item[count][]; _boxIndex = new int[count]; _boxStart = new int[count]; _boxLen = new int[count];
		_boxes[0] = Main.LocalPlayer.inventory; _boxIndex[0] = -1; _boxLen[0] = 58;
		int total = 58;
		for (int k = 1; k < count; k++)
		{
			Chest c = chests[k - 1];
			_boxes[k] = c.item; _boxIndex[k] = c.bankChest ? -1 : c.index; _boxLen[k] = c.maxItems; _boxStart[k] = total;
			total += c.maxItems;
		}
		int status; Exception e;
		int[] rows = new int[total * 2], boxes = new int[count * 2];
		for (int k = 0; k < count; k++) { boxes[k * 2] = _boxStart[k]; boxes[k * 2 + 1] = _boxLen[k]; }
		try
		{
			fixed (int* rp = rows) fixed (int* bp = boxes)
			{
				_rows = rp;
				FillRows();
				status = trs_item_fx_craft(index, qty, quick ? 1 : 0, Main.LocalPlayer.alchemyTable ? 1 : 0, owned, rp, bp, count, _opPtr);
				e = _pending;
			}
		}
		finally { _recipe = rr; _boxes = sb; _boxIndex = si; _boxStart = ss; _boxLen = sl; _rows = sr; _pending = se; }
		return Done(status, e, 7);
	}

	private static Action<Player> _collect;

	// `Recipe.PlayerMeetsEnvironmentConditions` without the names of what is missing: vanilla reads the station's map name first, and the
	// dedicated host has no map tables.
	private static bool MeetsEnvironment(Recipe r, Player p) =>
		(r.requiredTile < 0 || p.adjTile[r.requiredTile]) && (!r.needWater || p.adjWaterSource) && (!r.needHoney || p.adjHoney) && (!r.needLava || p.adjLava)
		&& (!r.needSnowBiome || p.ZoneSnow) && (!r.needGraveyardBiome || p.ZoneGraveyard) && (!r.needMechdusa || SpecialSeedFeatures.Mechdusa)
		&& (!r.needTorchGodsFavor || p.unlockedBiomeTorches);

	/// The linked host's crafts that entry 905 declines (quick craft, prefix and alchemy rolls, banks, the void bag, zone recipes): vanilla's
	/// checks for the record's click, then `CraftItem`. `word` is the facts word of kind 11 (player/craft_cmd.rs `CraftWord`).
	internal static bool LinkedCraft(Player p, int recipe, int button, int word)
	{
		if (!Live || !LinkedLocal.Active || !ReferenceEquals(p, Main.LocalPlayer)) return false;
		if (recipe < 0 || recipe >= Main.recipe.Length || (button != 0 && button != 1) || word < 0 || word >> 28 != 0 || (word >> 25 & 1) != 0) return false;
		Recipe r = Main.recipe[recipe];
		if (r == null || r.createItem.type == 0) return false;
		bool quick = (word >> 27 & 1) != 0, near = Player.Settings.CraftFromNearbyChests;
		_collect ??= Bind<Action<Player>>(typeof(Recipe), "CollectItemsToCraftWithFrom", typeof(Player));
		try { Player.Settings.CraftFromNearbyChests = (word >> 16 & 1) != 0; _collect(p); }
		finally { Player.Settings.CraftFromNearbyChests = near; }
		if (!MeetsEnvironment(r, p) || !Recipe.CollectedEnoughItemsToCraft(r)) return false;
		if (quick)
		{
			// UILinksInitializer.TryQuickCrafting's gate.
			if (Main.mouseItem.type != 0 || r.createItem.maxStack <= 1 || !p.ItemSpace(r.createItem).CanTakeItemToPersonalInventory || p.HasLockedInventory()) return false;
			CraftingRequests.CraftItem(r, 1, quickCraft: true);
			return true;
		}
		if (!Main.CursorHasSpaceToCraftRecipe(r)) return false;
		CraftingRequests.CraftItem(r, ((word >> 8 & 0xFF) + 1) * ((word >> 26 & 1) != 0 ? 10 : 1));
		return true;
	}

	internal static string Counters() => "special " + Calls[0] + " money " + Calls[1] + " visuals " + Calls[2] + " shimmered " + Calls[3] + " shimmer-effect " + Calls[4] + " space " + Calls[5] + " prefix " + Calls[6] + " craft " + Calls[7] + " reforge " + Calls[8];
}
