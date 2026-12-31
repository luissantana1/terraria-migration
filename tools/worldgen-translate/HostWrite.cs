using Terraria.Localization;
// What the host tells the client every tick, written from the game's state. Not part of vanilla: the translator reads this file beside vanilla's
// sources and writes it as rust/crates/trs_game/src/state/host_write.rs. The layouts are those of terraria_rs/src/sim/snapshot.rs and of the
// frames in trs_client/src/host_link.rs.
using System;
using System.Collections.Generic;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.Achievements;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Creative;
using Terraria.GameContent.Events;
using Terraria.GameContent.Items;
using Terraria.GameContent.UI;
using Terraria.ID;
using Terraria.UI;

namespace Terraria.Host;

public static class HostWrite
{
	private const int UiHeaderSize = 77, UiPlayerSlots = 256, UiNpcSlots = 200, UiItemSlots = 400;
	private const int UiBaseSize = UiHeaderSize + UiPlayerSlots * 2 + UiNpcSlots + UiItemSlots * 6;
	private const int UiChatBuf = 1024, UiTalkAt = UiBaseSize, UiNpcChatAt = UiTalkAt + 4, UiEditSignAt = UiNpcChatAt + 3 + UiChatBuf;
	private const int UiSignIndexAt = UiEditSignAt + 1, UiMapAt = UiSignIndexAt + 4, UiInvasionAt = UiMapAt + 47, UiReforgeAt = UiInvasionAt + 21;
	private const int UiGuideAt = UiReforgeAt + 268, UiChestAt = UiGuideAt + 268;
	private const byte UiLocalPvpDeath = 1, UiLocalSkipAllowed = 2, UiLocalDetectCreature = 4, UiLocalStinky = 8, UiLocalMagicQuiver = 16, UiLocalSpaceGun = 32;
	private const byte UiWorldDownedPlantBoss = 1, UiWorldTenthAnniversary = 2;
	private const byte UiPlayerHostile = 1, UiPlayerMouseInterface = 2, UiNpcTown = 1, UiNpcHunterFriendly = 2;
	private const byte SnapPlayer = 0, SnapNpc = 1, SnapProjectile = 2, SnapItem = 3, SnapNpcFlagFriendly = 1, SnapNpcFlagDontCountMe = 2;
	private const byte ItemOwnerNone = 255, ItemListChest = 13, ItemListReforge = 14, ItemListGuide = 15;

	/// By hand in crate::tell: the achievements are a table there, and texts are what is read.
	public static extern int NextInReach(Projectile shot, int from, Rectangle hit);
	private static extern int AchievementCount();
	/// `Main.UnpausedUpdateSeed = Utils.RandomNextSeed(Main.UnpausedUpdateSeed)`.
	private static extern void NextSeed();
	private static extern void AchievementRows(List<byte> b, bool names);
	private static extern void AchievementTrackers(List<byte> b);
	private static extern string SetDescription(ArmorSetBonus bonus);
	private static extern string AffixName(Item item);

	/// One tick: what vanilla's `Main.DoUpdate` does around the world in single player, without what only draws or sounds (the client's;
	/// also `AmbienceServer`, which says when birds and the like cross the sky: no frame carries it).
	/// Saving is left out: the client says when. The pause is the client's too: it sends no tick.
	public static void Tick()
	{
		Main.LocalPlayer.cursorItemIconReversed = false;
		Main.UpdateCreativeGameModeOverride();
		if (Player.BlockInteractionWithProjectiles > 0 && !Main.mouseRight && Main.mouseRightRelease) Player.BlockInteractionWithProjectiles--;
		WorldGen.destroyObject = false;
		NPC.UpdateProtectedSpawnSlots();
		ItemSlot.UpdateInterface();
		Main.UpdateOldNPCShop();
		if (Main.reforgeCooldown > 0) Main.reforgeCooldown--;
		if (Main.teamCooldown > 0) Main.teamCooldown--;
		EmoteBubble.UpdateAll();
		Main.CheckInvasionProgressDisplay();
		Main.instance.UpdateWindyDayState();
		// The client raises and lowers its own clouds from this.
		Main.cloudAlpha = Main.maxRaining;
		Main.LocalGolfState.Update();
		Main.instance.updateCloudLayer();
		// Lightning belongs to the first round of the first day rate: the client's.
		for (int i = 0; i < Main.dayRate; i++) Main.instance.UpdateWeather(null, i + 1);
		NextSeed();
		PortalHelper.UpdatePortalPoints();
		LucyAxeMessage.UpdateMessageCooldowns();
		Main.instance.DoUpdateInWorld();
	}

	/// The clocks of what moves by itself (`Main.DoUpdate`, `Main.UpdateGlowmasks`), `ticks` since the start.
	public static void Clocks(long ticks)
	{
		if (++Main.timeForVisualEffects >= 216000.0) Main.timeForVisualEffects = 0.0;
		Main.GlobalTimeWrappedHourly = (float)((double)ticks / 60.0 % 3600.0);
		Main.DoUpdate_AnimateCursorColors();
		Main.DoUpdate_AnimateTileGlows();
		Main.instance.DoUpdate_AnimateDiscoRGB();
		Main.DoUpdate_AnimateVisualPlayerAura();
		Main.essScale += (float)Main.essDir * 0.01f;
		if (Main.essScale > 1f) { Main.essDir = -1; Main.essScale = 1f; }
		if ((double)Main.essScale < 0.7) { Main.essDir = 1; Main.essScale = 0.7f; }
	}

	/// Whether the player can make this now: the stations, the place and what he and the chests around have (`Recipe.FindRecipes`), then the cursor
	/// or, for a quick craft, `UILinksInitializer.TryQuickCrafting`'s gate.
	public static bool CanCraft(Player p, Recipe r, bool quick, bool chests)
	{
		if (r == null || r.createItem.type == 0) return false;
		bool near = Player.Settings.CraftFromNearbyChests;
		Player.Settings.CraftFromNearbyChests = chests;
		Recipe.CollectItemsToCraftWithFrom(p);
		Player.Settings.CraftFromNearbyChests = near;
		if (r.requiredTile >= 0 && !p.adjTile[r.requiredTile] || r.needWater && !p.adjWaterSource || r.needHoney && !p.adjHoney || r.needLava && !p.adjLava) return false;
		if (r.needSnowBiome && !p.ZoneSnow || r.needGraveyardBiome && !p.ZoneGraveyard || r.needMechdusa && !SpecialSeedFeatures.Mechdusa || r.needTorchGodsFavor && !p.unlockedBiomeTorches) return false;
		if (!ModHooks.MayMake(r, p)) return false;
		if (!Recipe.CollectedEnoughItemsToCraft(r)) return false;
		if (!quick) return Main.CursorHasSpaceToCraftRecipe(r);
		return Main.mouseItem.type == 0 && r.createItem.maxStack > 1 && p.ItemSpace(r.createItem).CanTakeItemToPersonalInventory && !p.HasLockedInventory();
	}

	/// `WorldGen.Hooks.OnWorldLoad`: everybody who listens. (`Player.Hooks.EnterWorld` is part of `Player.Spawn`.)
	public static void WorldLoaded()
	{
		Main.AmbienceServer = new Terraria.GameContent.Ambience.AmbienceServer();
		Main.LocalGolfState = new Terraria.GameContent.Golf.GolfState();
		WorldGen.mysticLogsEvent.StartWorld();
		Main.checkHalloween();
		Main.checkXMas();
	}

	private static void U8(List<byte> b, byte v) { b.Add(v); }
	private static void I8(List<byte> b, sbyte v) { b.Add((byte)v); }
	private static void Flag(List<byte> b, bool v) { b.Add((byte)(v ? 1 : 0)); }
	private static void I16(List<byte> b, int v) { b.Add((byte)v); b.Add((byte)(v >> 8)); }
	private static void U16(List<byte> b, ushort v) { b.Add((byte)v); b.Add((byte)(v >> 8)); }
	/// Four bytes, and so many empty ones, at once: every tick writes some hundred thousand of them (crate::tell).
	private static extern void Four(List<byte> b, int v);
	private static extern void Nothing(List<byte> b, int count);
	private static extern void Floats(List<byte> b, float[] all);
	private static extern void Letters(List<byte> b, ushort[] all);
	private static void I32(List<byte> b, int v) { Four(b, v); }
	private static void U32(List<byte> b, uint v) { I32(b, (int)v); }
	private static void I64(List<byte> b, long v) { I32(b, (int)v); I32(b, (int)(v >> 32)); }
	private static void U64(List<byte> b, ulong v) { I64(b, (long)v); }
	private static void F32(List<byte> b, float v) { I32(b, BitConverter.SingleToInt32Bits(v)); }
	private static void F64(List<byte> b, double v) { I64(b, BitConverter.DoubleToInt64Bits(v)); }
	private static void Rgba(List<byte> b, Color c) { b.Add(c.R); b.Add(c.G); b.Add(c.B); b.Add(c.A); }
	private static void SetI32(List<byte> b, int at, int v) { b[at] = (byte)v; b[at + 1] = (byte)(v >> 8); b[at + 2] = (byte)(v >> 16); b[at + 3] = (byte)(v >> 24); }
	private static void SetI16(List<byte> b, int at, int v) { b[at] = (byte)v; b[at + 1] = (byte)(v >> 8); }

	/// The bytes of a text (crate::given::utf8).
	private static byte[] Utf8(string text) { return System.Text.Encoding.UTF8.GetBytes(text ?? ""); }

	/// A text behind its length: four bytes, or two and at most `most` bytes.
	private static void LongText(List<byte> b, string text)
	{
		byte[] u = Utf8(text);
		I32(b, u.Length);
		b.AddRange(u);
	}

	private static void ShortText(List<byte> b, string text, int most)
	{
		byte[] u = Utf8(text);
		int n = Math.Min(u.Length, most);
		I16(b, n);
		for (int i = 0; i < n; i++) b.Add(u[i]);
	}

	/// A text as at most `most` letters of two bytes behind their count.
	private static void Letters(List<byte> b, string text, int most)
	{
		string s = text ?? "";
		int n = Math.Min(s.Length, most);
		I16(b, n);
		for (int i = 0; i < n; i++) I16(b, s[i]);
	}

	private static void PutI32(byte[] b, int at, int v) { b[at] = (byte)v; b[at + 1] = (byte)(v >> 8); b[at + 2] = (byte)(v >> 16); b[at + 3] = (byte)(v >> 24); }
	private static void PutF32(byte[] b, int at, float v) { PutI32(b, at, BitConverter.SingleToInt32Bits(v)); }
	private static void PutVec2(byte[] b, int at, Vector2 v) { PutF32(b, at, v.X); PutF32(b, at + 4, v.Y); }

	private static void PutOptVec2(byte[] b, int at, Vector2? v)
	{
		if (!v.HasValue) return;
		b[at] = 1;
		PutF32(b, at + 1, v.Value.X);
		PutF32(b, at + 5, v.Value.Y);
	}

	/// At most 1,024 bytes of a text, cut between two letters.
	private static void PutChatText(byte[] b, int at, string text)
	{
		byte[] utf8 = Utf8(text);
		int len = utf8.Length;
		bool truncated = len > UiChatBuf;
		if (truncated)
		{
			len = UiChatBuf;
			while (len > 0 && (utf8[len] & 0xC0) == 0x80) len--;
		}
		b[at] = (byte)(truncated ? 1 : 0);
		b[at + 1] = (byte)len;
		b[at + 2] = (byte)(len >> 8);
		for (int i = 0; i < len; i++) b[at + 3 + i] = utf8[i];
	}

	private static void PackUtf16(string s, int capacity, out byte len, ushort[] dst)
	{
		if (s == null) s = "";
		len = (byte)Math.Min(s.Length, capacity);
		for (int k = 0; k < capacity; k++) dst[k] = k < len ? s[k] : (ushort)0;
	}

	private static void WriteRgba(byte[] dst, Color c)
	{
		dst[0] = c.R; dst[1] = c.G; dst[2] = c.B; dst[3] = c.A;
	}

	private static int ItemOwnerSlot()
	{
		int m = Main.myPlayer;
		if (m >= 0 && m < 255 && Main.player[m].active) return m;
		for (int i = 0; i < 255; i++) if (Main.player[i].active) return i;
		return -1;
	}

	private static Player Local()
	{
		return Main.player[Math.Min(Math.Max(Main.myPlayer, 0), 254)];
	}

	/// One item, 268 bytes: list, slot, the record, the colour.
	private static void Item(List<byte> b, int list, int slot, Item item)
	{
		U8(b, (byte)list);
		U8(b, (byte)slot);
		ItemRecord r = new ItemRecord();
		if (item != null) Pack(item, r);
		r.ext = 0;
		r.Write(b);
		if (item != null) Rgba(b, item.color); else I32(b, 0);
	}

	private static void PutItemRowBytes(byte[] b, int at, int list, Item item)
	{
		var row = new List<byte>();
		Item(row, list, 0, item);
		for (int i = 0; i < row.Count; i++) b[at + i] = row[i];
	}

	/// The world's values, the first section.
	public static void World(List<byte> b)
	{
		var w = new WorldSnap();
		w.Tick = Main.GameUpdateCount;
		w.Time = Main.time;
		w.DayTime = (byte)(Main.dayTime ? 1 : 0);
		w.MoonPhase = Main.moonPhase;
		w.WindSpeed = Main.windSpeedCurrent;
		w.Raining = (byte)(Main.raining ? 1 : 0);
		w.TimeForVisualEffects = Main.timeForVisualEffects;
		w.GlobalTimeWrappedHourly = Main.GlobalTimeWrappedHourly;
		w.EventFlags = EventFlags();
		w.CloudBGActive = Main.cloudBGActive;
		w.CloudAlpha = Main.cloudAlpha;
		w.DayRate = Main.dayRate;
		w.MouseTextColor = Main.mouseTextColor;
		w.ShieldStrengthTowerSolar = (ushort)NPC.ShieldStrengthTowerSolar;
		w.ShieldStrengthTowerVortex = (ushort)NPC.ShieldStrengthTowerVortex;
		w.ShieldStrengthTowerNebula = (ushort)NPC.ShieldStrengthTowerNebula;
		w.ShieldStrengthTowerStardust = (ushort)NPC.ShieldStrengthTowerStardust;
		w.SmartCursorShowing = (byte)(Main.SmartCursorShowing ? 1 : 0);
		w.SmartCursorX = Main.SmartCursorX;
		w.SmartCursorY = Main.SmartCursorY;
		Point? d = SmartCursorHelper.LockedDesiredDirection;
		if (d.HasValue)
		{
			w.LockedDirectionSet = 1;
			w.LockedDirectionX = (sbyte)d.Value.X;
			w.LockedDirectionY = (sbyte)d.Value.Y;
		}
		w.VampireSeed = (byte)(Main.vampireSeed ? 1 : 0);
		w.WorldSurface = Main.worldSurface;
		w.RockLayer = Main.rockLayer;
		w.MaxRaining = Main.maxRaining;
		w.NumClouds = Main.numClouds;
		w.Sandstorm = (byte)(Sandstorm.Happening ? 1 : 0);
		w.Storm = (byte)(Main.IsItStorming ? 1 : 0);
		w.BestOreType = Main.PlayerSceneMetrics.BestOreType;
		w.BestOreX = Main.PlayerSceneMetrics.BestOrePosition.X;
		w.BestOreY = Main.PlayerSceneMetrics.BestOrePosition.Y;
		w.Write(b);
	}

	/// The rows of everything that moves; `ran`, `emote` and `frame` are what the NPCs held before their frame was chosen.
	public static int Entities(List<byte> b, bool[] ran, float[] emote, float[] frame)
	{
		int n = 0;
		for (int i = 0; i < 255; i++) if (Main.player[i].active) { PlayerRow(i).Write(b); n++; }
		for (int i = 0; i < Main.maxNPCs; i++)
		{
			if (!Main.npc[i].active) continue;
			float[] e = new float[4], f = new float[4];
			for (int k = 0; k < 4; k++) { e[k] = emote[i * 4 + k]; f[k] = frame[i * 4 + k]; }
			NpcRow(i, ran[i], e, f).Write(b);
			n++;
		}
		for (int i = 0; i < Main.maxProjectiles; i++) if (Main.projectile[i].active) { ProjectileRow(i).Write(b); n++; }
		for (int i = 0; i < 400; i++) if (Main.item[i].active) { ItemRow(i).Write(b); n++; }
		return n;
	}

	/// Where the NPCs and projectiles were whose drawing shows it: the rows, then the points.
	public static void Trails(List<byte> b)
	{
		var points = new List<byte>();
		int rows = 0, count = 0, at = b.Count;
		I32(b, 0);
		I32(b, 0);
		for (int i = 0; i < Main.maxNPCs; i++)
		{
			NPC n = Main.npc[i];
			if (!n.active || !NpcTrail(ModHooks.NpcLikeKind(n.type))) continue;
			int len = NPCID.Sets.TrailCacheLength[n.type];
			U8(b, SnapNpc); I32(b, i); I32(b, ModHooks.NpcLikeKind(n.type)); I32(b, len);
			rows++;
			for (int k = 0; k < len; k++) { F32(points, n.oldPos[k].X); F32(points, n.oldPos[k].Y); F32(points, n.oldRot[k]); U8(points, 0); }
			count += len;
		}
		for (int i = 0; i < Main.maxProjectiles; i++)
		{
			Projectile j = Main.projectile[i];
			if (!j.active || !ProjectileTrail(j.type, j.aiStyle)) continue;
			int len = j.oldPos.Length;
			U8(b, SnapProjectile); I32(b, i); I32(b, j.type); I32(b, len);
			rows++;
			for (int k = 0; k < len; k++) { F32(points, j.oldPos[k].X); F32(points, j.oldPos[k].Y); F32(points, j.oldRot[k]); I8(points, (sbyte)j.oldSpriteDirection[k]); }
			count += len;
		}
		SetI32(b, at, rows);
		SetI32(b, at + 4, count);
		b.AddRange(points);
	}

	public static void Players(List<byte> b)
	{
		int at = b.Count, n = 0;
		I32(b, 0);
		for (int i = 0; i < 255; i++) if (Main.player[i].active) { PlayerSnapOf(i).Write(b); n++; }
		SetI32(b, at, n);
	}

	private static void Items(List<byte> b, int list, Item[] items, int count)
	{
		for (int k = 0; k < count; k++) Item(b, list, k, items[k]);
	}

	/// The owner's 191 items, the open container, the crafting stations.
	public static void Items(List<byte> b, int[] stationTiles)
	{
		int slot = ItemOwnerSlot();
		byte owner = slot < 0 ? ItemOwnerNone : (byte)slot;
		I32(b, 191);
		U8(b, owner);
		if (slot < 0)
		{
			Nothing(b, 191 * 268);
			I32(b, 0); U8(b, owner); U8(b, 0); U8(b, 0); I32(b, Main.npcShop);
			for (int i = 0; i < 4; i++) I64(b, 0L);
			U8(b, owner); U8(b, 0); I64(b, 0L);
			return;
		}
		Player p = Main.player[slot];
		Items(b, 0, p.inventory, 59);
		Items(b, 1, p.armor, 20);
		Items(b, 2, p.dye, 10);
		Items(b, 3, p.miscEquips, 5);
		Items(b, 4, p.miscDyes, 5);
		Item(b, 5, 0, p.trashItem);
		for (int l = 0; l < 3; l++)
		{
			Items(b, 6 + 2 * l, p.Loadouts[l].Armor, 20);
			Items(b, 7 + 2 * l, p.Loadouts[l].Dye, 10);
		}
		Item(b, 12, 0, Main.mouseItem);

		// The container: a chest, a bank, or with neither the open shop.
		int chest = p.chest, kind = 0, bank = 0;
		Chest c = null;
		if (chest >= 0 && chest < Main.chest.Length) { kind = 1; c = Main.chest[chest]; }
		else if (chest <= -2 && chest >= -5) { kind = 2; bank = -2 - chest; c = bank == 0 ? p.bank : bank == 1 ? p.bank2 : bank == 2 ? p.bank3 : p.bank4; }
		else if (chest == -1 && Main.npcShop > 0) { kind = 3; if (Main.npcShop < Main.instance.shop.Length) c = Main.instance.shop[Main.npcShop]; }
		int rows = c == null ? 0 : Math.Min(c.item.Length, 40);
		I32(b, rows);
		U8(b, owner);
		U8(b, (byte)kind);
		U8(b, (byte)bank);
		I32(b, Main.npcShop);
		if (kind == 0) for (int i = 0; i < 4; i++) I64(b, 0L);
		else
		{
			I64(b, Coins(p.bank));
			I64(b, Coins(p.bank2));
			I64(b, Coins(p.bank3));
			I64(b, Coins(p.bank4));
		}
		for (int k = 0; k < rows; k++) Item(b, ItemListChest, k, c.item[k]);
		if (rows > 0 && kind != 3) ContainerScalarsOf(p, c).Write(b);
		if (rows > 0 && kind == 3)
		{
			ulong mask = 0;
			for (int k = 0; k < rows; k++) if (c.item[k] != null && c.item[k].shopCustomPrice.HasValue) mask |= 1UL << k;
			U64(b, mask);
			for (int k = 0; k < 40; k++) I32(b, k < rows && c.item[k] != null && c.item[k].shopCustomPrice.HasValue ? c.item[k].shopCustomPrice.Value : 0);
		}

		int flags = (p.adjWaterSource ? 1 : 0) | (p.adjHoney ? 2 : 0) | (p.adjLava ? 4 : 0) | (SpecialSeedFeatures.Mechdusa ? 8 : 0) | (ModHooks.ByShimmer(p) ? 16 : 0);
		ulong tiles = 0;
		for (int k = 0; k < stationTiles.Length; k++) if (p.adjTile[stationTiles[k]]) tiles |= 1UL << k;
		U8(b, owner);
		U8(b, (byte)flags);
		U64(b, tiles);
	}

	private static long Coins(Chest c)
	{
		bool overflow;
		return Utils.CoinsCount(out overflow, c.item);
	}

	/// The slots that pulse because an item did not go in.
	public static void Pulse(List<byte> b)
	{
		var times = new List<byte>();
		bool any = false;
		for (int k = 0; k < 80; k++)
		{
			int slot = k < 40 ? PlayerItemSlotID.Inventory0 + 10 + k : PlayerItemSlotID.Bank4_0 + (k - 40);
			ItemSlot.PulseEffect e = ItemSlot.playerSlotPulseEffects[slot];
			U8(times, (byte)(e.IsActive ? Math.Min(e.time + 1, 255) : 0));
			any |= e.IsActive;
		}
		Flag(b, any);
		if (any) b.AddRange(times);
	}

	private static void MapNpc(List<byte> b, NPC n)
	{
		int town = -1, boss = n.GetBossHeadTextureIndex();
		Vector2 at = Vector2.Zero, bossAt = Vector2.Zero;
		if (n.townNPC)
		{
			int head = TownNPCProfiles.GetHeadIndexSafe(n);
			if (head > 0) { town = head; at = n.Center + new Vector2(0f, n.gfxOffY) + n.netOffset; }
		}
		if (boss != -1) bossAt = BossHeadCentre(n);
		I32(b, town);
		I32(b, boss);
		F32(b, boss != -1 ? n.GetBossHeadRotation() : 0f);
		Flag(b, town != -1 && n.direction > 0);
		U8(b, (byte)(boss != -1 ? (int)n.GetBossHeadSpriteEffects() : 0));
		F32(b, at.X); F32(b, at.Y);
		F32(b, bossAt.X); F32(b, bossAt.Y);
	}

	/// 0x82: what of the world hardly changes, and the money in the banks.
	public static void Side(List<byte> b)
	{
		U8(b, 0x82); U8(b, 0); U8(b, 0); U8(b, 0);
		I32(b, Main.dungeonY);
		U8(b, (byte)((Main.drunkWorld ? 1 : 0) | (Main.remixWorld ? 2 : 0) | (Main.infectedSeed ? 4 : 0) | (Main.dualDungeonsSeed ? 8 : 0) | (WorldGen.Skyblock.lowTiles ? 16 : 0)
			| (Main.tenthAnniversaryWorld ? 32 : 0) | (Main.moreLightningSeed ? 64 : 0) | (Main.noLightningSeed ? 128 : 0)));
		U8(b, 1);
		U8(b, (byte)Main.moonType);
		I32(b, Main.worldID);
		for (int i = 0; i < 3; i++) I32(b, Main.treeX[i]);
		for (int i = 0; i < 4; i++) I32(b, Main.treeStyle[i]);
		for (int i = 0; i < 3; i++) I32(b, Main.caveBackX[i]);
		for (int i = 0; i < 4; i++) I32(b, Main.caveBackStyle[i]);
		I32(b, Main.iceBackStyle);
		I32(b, Main.jungleBackStyle);
		I32(b, Main.hellBackStyle);
		U8(b, (byte)WorldGen.treeBG1); U8(b, (byte)WorldGen.corruptBG); U8(b, (byte)WorldGen.jungleBG); U8(b, (byte)WorldGen.snowBG); U8(b, (byte)WorldGen.hallowBG);
		U8(b, (byte)WorldGen.crimsonBG); U8(b, (byte)WorldGen.desertBG); U8(b, (byte)WorldGen.oceanBG); U8(b, (byte)WorldGen.mushroomBG); U8(b, (byte)WorldGen.underworldBG);
		U8(b, (byte)WorldGen.treeBG2); U8(b, (byte)WorldGen.treeBG3); U8(b, (byte)WorldGen.treeBG4);
		for (int i = 0; i < 13; i++) I32(b, WorldGen.TreeTops.GetTreeStyle(i));
		Player p = Local();
		I64(b, Coins(p.bank));
		I64(b, Coins(p.bank2));
		I64(b, Coins(p.bank3));
		I64(b, Coins(p.bank4));
	}

	/// 0x83: the banners to claim, which are new, and the kills.
	public static void Banners(List<byte> b)
	{
		U8(b, 0x83); U8(b, 0); U8(b, 0); U8(b, 0);
		ushort[] claimable = BannerSystem.GetClaimableBannerCounts();
		for (int i = 0; i < 293; i++) U16(b, claimable[i]);
		for (int i = 0; i < 37; i++)
		{
			int bits = 0;
			for (int k = 0; k < 8 && i * 8 + k < 293; k++) if (BannerSystem.IsNewBanner(i * 8 + k)) bits |= 1 << k;
			U8(b, (byte)bits);
		}
		for (int i = 0; i < 293; i++) I32(b, BannerSystem.GetKillCount(i));
	}

	/// 0x87: which NPCs live, and the life the parts of the big bosses start with at the same scale and difficulty.
	public static void Bosses(List<byte> b)
	{
		int[] types = new int[] { 267, 14, 245, 246, 398, 396, 397, 395, 394, 393, 492 };
		var rows = new List<byte>();
		var keys = new List<byte>();
		var scales = new List<float>();
		var players = new List<int>();
		var hard = new List<float>();
		for (int i = 0; i < Main.maxNPCs; i++)
		{
			NPC n = Main.npc[i];
			if (!n.active)
			{
				for (int k = 0; k < 20; k++) U8(rows, 0);
				continue;
			}
			I32(rows, 1);
			I32(rows, n.netID);
			F32(rows, n.scale);
			I32(rows, n.statsAreScaledForThisManyPlayers);
			F32(rows, n.difficulty);
			bool known = false;
			for (int k = 0; k < scales.Count; k++) known |= scales[k] == n.scale && players[k] == n.statsAreScaledForThisManyPlayers && hard[k] == n.difficulty;
			if (known) continue;
			scales.Add(n.scale);
			players.Add(n.statsAreScaledForThisManyPlayers);
			hard.Add(n.difficulty);
			F32(keys, n.scale);
			I32(keys, n.statsAreScaledForThisManyPlayers);
			F32(keys, n.difficulty);
			using (Main.SwapRandom("BossBarReference"))
			{
				NPC reference = new NPC();
				for (int t = 0; t < types.Length; t++)
				{
					reference.SetDefaults(types[t], new NPCSpawnParams { sizeScaleOverride = n.scale, playerCountForMultiplayerDifficultyOverride = n.statsAreScaledForThisManyPlayers, difficultyOverride = n.difficulty });
					I32(keys, reference.lifeMax);
				}
			}
		}
		Player p = Local();
		U8(b, 0x87);
		U8(b, (byte)((NPC.IsDeerclopsHostile() ? 1 : 0) | (p.ZoneTowerSolar ? 2 : 0) | (p.ZoneTowerVortex ? 4 : 0) | (p.ZoneTowerNebula ? 8 : 0) | (p.ZoneTowerStardust ? 16 : 0)));
		U8(b, 0); U8(b, 0);
		I16(b, Main.maxNPCs);
		I16(b, scales.Count);
		b.AddRange(rows);
		b.AddRange(keys);
	}

	/// 0x88: what the one talked to offers.
	public static void Choices(List<byte> b)
	{
		Player p = Local();
		bool talking = p.talkNPC != -1;
		U8(b, 0x88);
		Flag(b, talking);
		U8(b, 0); U8(b, 0);
		int at = b.Count, count = 0;
		I32(b, 0);
		if (!talking) return;
		for (int i = 0; i < NPCInteractions.All.Count && count < 128; i++)
		{
			NPCInteraction it = NPCInteractions.All[i];
			if (!it.Condition()) continue;
			bool show = it.ShowExclamation;
			string text = it.GetText();
			Color chat = Color.White;
			int coin = 0;
			bool coins = it.TryAddCoins(ref chat, out coin) && coin > 0;
			I16(b, i);
			U8(b, (byte)((show ? 1 : 0) | (coins ? 6 : 0)));
			U8(b, (byte)(it is NPCInteractions.Actions.StylistHairWindow ? 1 : it is NPCInteractions.Actions.OpenSign ? 2 : it is NPCInteractions.Actions.OpenShop ? 3 : 0));
			I64(b, coin);
			Rgba(b, chat);
			Letters(b, text, 128);
			count++;
		}
		SetI16(b, at, count);
	}

	/// 0x89: the hair window.
	public static void Hair(List<byte> b)
	{
		Player p = Local();
		Main.Hairstyles.UpdateUnlocks();
		List<int> ids = Main.Hairstyles.AvailableHairstyles;
		int count = Math.Min(ids.Count, 256);
		U8(b, 0x89);
		U8(b, (byte)((Main.hairWindow ? 1 : 0) | (p.discountAvailable ? 2 : 0)));
		I32(b, Main.oldHairStyle);
		Rgba(b, Main.oldHairColor);
		F32(b, p.currentShoppingSettings.PriceAdjustment);
		I16(b, count);
		for (int i = 0; i < count; i++) I16(b, ids[i]);
	}

	/// 0x8A: the dresser's window.
	public static void Dresser(List<byte> b)
	{
		Player p = Local();
		int x = Main.interactedDresserTopLeftX, y = Main.interactedDresserTopLeftY;
		bool near = false, active = false;
		if (x >= 0 && y >= 0 && x < Main.maxTilesX && y < Main.maxTilesY)
		{
			near = p.IsInInteractionRangeToMultiTileHitbox(x, y);
			active = Main.tile[x, y].active();
		}
		U8(b, 0x8A);
		U8(b, (byte)((Main.clothesWindow ? 1 : 0) | (near ? 2 : 0) | (active ? 4 : 0) | (p.Male ? 8 : 0) | (!string.IsNullOrEmpty(Main.npcChatText) ? 16 : 0) | (Main.playerInventory ? 32 : 0)
			| (p.chest != -1 ? 64 : 0) | (Main.npcShop != 0 ? 128 : 0)));
		U8(b, (byte)((p.talkNPC != -1 ? 1 : 0) | (Main.InGuideCraftMenu ? 2 : 0)));
		U8(b, 0);
		I32(b, p.voiceVariant);
		F32(b, p.voicePitchOffset);
		I32(b, x);
		I32(b, y);
	}

	/// 0x8B: the colours that change by themselves.
	public static void Visual(List<byte> b)
	{
		U8(b, 0x8B);
		U8(b, (byte)Main.DiscoR); U8(b, (byte)Main.DiscoG); U8(b, (byte)Main.DiscoB);
		U8(b, (byte)Main.instance.DiscoStyle);
		U8(b, Main.gFade);
		U8(b, (byte)(Main.masterColorDir < 0 ? 0xFF : 1));
		U8(b, 0);
		F32(b, Main.masterColor); F32(b, Main.demonTorch); F32(b, Main.martianLight);
	}

	/// 0x8D: the emotes over players, the achievements (their names when `names`), and `bestiary`, the rows below when they changed.
	public static void Progress(List<byte> b, bool names, byte[] bestiary)
	{
		var bubbles = new List<byte>();
		int count = 0;
		bool cut = false;
		foreach (EmoteBubble e in EmoteBubble.byID.Values)
		{
			if (e.anchor == null || e.anchor.type != WorldUIAnchor.AnchorType.Entity) continue;
			if (!(e.anchor.entity is Player p) || p.whoAmI < 0 || p.whoAmI > 255) continue;
			if (count >= 64)
			{
				cut = true;
				break;
			}
			I32(bubbles, e.ID); I32(bubbles, e.emote); I32(bubbles, e.lifeTime); I32(bubbles, e.lifeTimeStart); I32(bubbles, p.whoAmI);
			count++;
		}
		int a = Math.Min(AchievementCount(), 1024);
		U8(b, 0x8D);
		U8(b, 1);
		U8(b, (byte)((names ? 1 : 0) | (cut ? 2 : 0) | (bestiary != null ? 4 : 0)));
		U8(b, 0);
		I16(b, count);
		I16(b, a);
		I16(b, bestiary == null ? 0 : bestiary.Length / 8);
		I16(b, 0);
		b.AddRange(bubbles);
		AchievementRows(b, names);
		if (bestiary != null) b.AddRange(bestiary);
	}

	/// Kills, seen, talked to: 8 bytes for every kind of NPC.
	public static void Bestiary(List<byte> b)
	{
		for (int type = 0; type < NPCID.Count; type++)
		{
			int kills = 0, flags = 0;
			if (ContentSamples.NpcsByNetId.TryGetValue(type, out NPC sample))
			{
				kills = Math.Max(0, Main.BestiaryTracker.Kills.GetKillCount(sample));
				flags = (Main.BestiaryTracker.Sights.GetWasNearbyBefore(sample) ? 1 : 0) | (Main.BestiaryTracker.Chats.GetWasChatWith(sample) ? 2 : 0);
			}
			I32(b, kills);
			I32(b, flags);
		}
	}

	private static void Power(List<byte> b, bool on, bool unlocked, PowerPermissionLevel level, float value)
	{
		U8(b, (byte)((on ? 1 : 0) | (unlocked ? 2 : 0)));
		U8(b, (byte)(int)level);
		I16(b, 0);
		F32(b, value);
	}
	private static void Toggle(List<byte> b, CreativePowers.ASharedTogglePower p) { Power(b, p.Enabled, p.GetIsUnlocked(), p.CurrentPermissionLevel, 0f); }
	private static void Button(List<byte> b, CreativePowers.ASharedButtonPower p) { Power(b, false, p.GetIsUnlocked(), p.CurrentPermissionLevel, 0f); }
	private static void Own(List<byte> b, CreativePowers.APerPlayerTogglePower p) { Power(b, p.IsEnabledForPlayer(Local().whoAmI), p.GetIsUnlocked(), p.CurrentPermissionLevel, 0f); }
	private static void Slider(List<byte> b, CreativePowers.ASharedSliderPower p) { Power(b, false, p.GetIsUnlocked(), p.CurrentPermissionLevel, p._sliderCurrentValueCache); }

	/// 0x8E: Journey's powers, the item in the research slot, the achievements that count, and what is researched when `research`.
	public static void Creative(List<byte> b, byte[] research)
	{
		var all = CreativePowerManager.Instance;
		U8(b, 0x8E);
		U8(b, 1);
		U8(b, (byte)((Main.IsJourneyMode ? 1 : 0) | (research != null ? 2 : 0)));
		U8(b, (byte)Local().whoAmI);
		I16(b, 15);
		I16(b, research == null ? 0 : research.Length / 12);
		Toggle(b, all.GetPower<CreativePowers.FreezeTime>());
		Button(b, all.GetPower<CreativePowers.StartDayImmediately>());
		Button(b, all.GetPower<CreativePowers.StartNoonImmediately>());
		Button(b, all.GetPower<CreativePowers.StartNightImmediately>());
		Button(b, all.GetPower<CreativePowers.StartMidnightImmediately>());
		Own(b, all.GetPower<CreativePowers.GodmodePower>());
		Slider(b, all.GetPower<CreativePowers.ModifyWindDirectionAndStrength>());
		Slider(b, all.GetPower<CreativePowers.ModifyRainPower>());
		Slider(b, all.GetPower<CreativePowers.ModifyTimeRate>());
		Toggle(b, all.GetPower<CreativePowers.FreezeRainPower>());
		Toggle(b, all.GetPower<CreativePowers.FreezeWindDirectionAndStrength>());
		Own(b, all.GetPower<CreativePowers.FarPlacementRangePower>());
		Slider(b, all.GetPower<CreativePowers.DifficultySliderPower>());
		Toggle(b, all.GetPower<CreativePowers.StopBiomeSpreadPower>());
		var spawn = all.GetPower<CreativePowers.SpawnRateSliderPerPlayerPower>();
		Power(b, false, spawn.GetIsUnlocked(), spawn.CurrentPermissionLevel, spawn._cachePerPlayer[Local().whoAmI]);
		Item slot = Main.CreativeMenu.GetItemByIndex(0);
		bool air = slot == null || slot.IsAir;
		I32(b, air ? 0 : slot.type);
		I32(b, air ? 0 : Math.Max(0, slot.stack));
		AchievementTrackers(b);
		if (research != null) b.AddRange(research);
	}

	/// What the player has researched: 12 bytes for every item that can be.
	public static void Research(List<byte> b)
	{
		for (int item = 0; item < ItemID.Count; item++)
		{
			if (!Main.LocalPlayerCreativeTracker.ItemSacrifices.TryGetSacrificeNumbers(item, out int have, out int needed) || needed <= 0) continue;
			I32(b, item);
			I32(b, Math.Max(0, have));
			I32(b, needed);
		}
	}

	/// 0x8F: the item in the hand, and the chests with a name.
	public static void Extras(List<byte> b)
	{
		Player p = Local();
		U8(b, 0x8F);
		U8(b, 2);
		U8(b, 0);
		I32(b, Main.worldID);
		I32(b, p.inventory[p.selectedItem].type);
		Flag(b, p.happyFunTorchTime);
		Flag(b, p.detectCreature);
		int at = b.Count, count = 0;
		I16(b, 0);
		for (int i = 0; i < Main.chest.Length; i++)
		{
			Chest c = Main.chest[i];
			if (c == null || string.IsNullOrEmpty(c.name)) continue;
			byte[] name = Utf8(c.name);
			int n = Math.Min(name.Length, 40);
			I16(b, c.x);
			I16(b, c.y);
			U8(b, (byte)n);
			for (int k = 0; k < n; k++) U8(b, name[k]);
			count++;
		}
		SetI16(b, at, count);
	}

	/// `ArmorSetBonus.GetTooltipForSinglePiece`.
	private static string SingleText(ArmorSetBonus a, int item)
	{
		string d = a.PrimaryPart != ArmorSetBonus.PartType.None && a.GetPart(a.PrimaryPart) != item ? DecidedBy(a) : SetDescription(a);
		return Language.GetTextValueWith("UI.ItemSetBonusGeneral", new { Description = d });
	}

	/// `ArmorSetBonus.GetTooltipForWornArmor`.
	private static string WornText(ArmorSetBonus a, ArmorSetBonus.QueryContext context, ArmorSetBonus.QueryResult result)
	{
		string d = a.PrimaryPart != ArmorSetBonus.PartType.None && context.GetPart(a.PrimaryPart) != a.GetPart(a.PrimaryPart) ? DecidedBy(a) : SetDescription(a);
		return Language.GetTextValueWith("UI.ItemSetBonusEquipped", new { Description = d, Numerator = result.ItemsFound, Denominator = result.ItemsNeeded });
	}

	private static string DecidedBy(ArmorSetBonus a)
	{
		return Language.GetTextValue(a.PrimaryPart == ArmorSetBonus.PartType.Head ? "UI.ItemSetBonusDecidedByHead" : a.PrimaryPart == ArmorSetBonus.PartType.Body ? "CommonItemTooltip.ItemSetBonusDecidedByBody" : "CommonItemTooltip.ItemSetBonusDecidedByLegs");
	}

	private static int Worn(Player p, int slot)
	{
		Item it = p.GetEffectiveArmor(slot);
		return it == null ? 0 : it.type;
	}

	/// The three pieces worn: the texts of the armour sets change with them.
	public static int WornSet()
	{
		Player p = Local();
		return Worn(p, 0) * 1000003 ^ Worn(p, 1) * 7919 ^ Worn(p, 2);
	}

	/// 0x92: what the pointer's texts need.
	public static void Hover(List<byte> b, bool sets)
	{
		Player p = Local();
		U8(b, 0x92);
		U8(b, 1);
		Flag(b, sets);
		F32(b, p.manaSickReduction);
		F32(b, p.manaHeat);
		int at = b.Count, n = 0;
		U8(b, 0);
		for (int i = 0; i < Main.npc.Length && n < 200; i++)
		{
			NPC npc = Main.npc[i];
			if (npc == null || !npc.active) continue;
			U8(b, (byte)i);
			Flag(b, npc.townNPC);
			I16(b, npc.catchItem);
			n++;
		}
		b[at] = (byte)n;
		if (!sets) return;
		var context = new ArmorSetBonus.QueryContext(p);
		at = b.Count;
		n = 0;
		I16(b, 0);
		for (int t = 0; t < ArmorSetBonuses.SetsContaining.Length; t++)
		{
			ArmorSetBonus[] array = ArmorSetBonuses.SetsContaining[t];
			if (array == null || array.Length == 0) continue;
			ArmorSetBonus best = array[0];
			ArmorSetBonus.QueryResult result = default(ArmorSetBonus.QueryResult);
			for (int k = 0; k < array.Length; k++)
			{
				ArmorSetBonus.QueryResult q = array[k].QueryCount(context);
				if (result.ItemsNeeded < q.ItemsNeeded || (result.ItemsNeeded == q.ItemsNeeded && result.ItemsFound < q.ItemsFound))
				{
					result = q;
					best = array[k];
				}
			}
			I16(b, t);
			ShortText(b, SingleText(array[0], t), 0xFFFF);
			ShortText(b, WornText(best, context, result), 0xFFFF);
			Flag(b, result.Complete);
			n++;
		}
		SetI16(b, at, n);
	}

	/// Before a tick: nothing is under the pointer yet.
	public static void ForgetPointer(Player p)
	{
		p.cursorItemIconEnabled = false;
		p.cursorItemIconID = 0;
		p.cursorItemIconText = "";
		p.cursorItemIconPush = 0;
		p.cursorItemIconReversed = false;
		Main._itemIconCacheTime = 0;
	}

	/// 0x94: the item shown at the pointer, and the cracks.
	public static void Interact(List<byte> b)
	{
		Player p = Local();
		bool cache = Main._itemIconCacheTime > 0;
		U8(b, 0x94);
		U8(b, 1);
		U8(b, (byte)((p.cursorItemIconEnabled ? 1 : 0) | (p.cursorItemIconReversed ? 2 : 0) | (cache ? 4 : 0)));
		I32(b, p.cursorItemIconID);
		I32(b, p.cursorItemIconPush);
		I32(b, cache ? Main._itemIconCacheSelectedItemID : 0);
		ShortText(b, p.cursorItemIconText, 0xFFFF);
		int at = b.Count, count = 0;
		I16(b, 0);
		for (int pass = 0; pass < 2; pass++)
		{
			HitTile h = pass == 0 ? p.hitReplace : p.hitTile;
			for (int kind = 1; kind <= 2; kind++)
				for (int i = 0; i < h.data.Length && count < 255; i++)
				{
					HitTile.HitTileObject d = h.data[i];
					if (d.type != kind || d.damage < 20) continue;
					U8(b, (byte)((kind == 2 ? 1 : 0) | (pass == 0 ? 2 : 0)));
					I32(b, d.X); I32(b, d.Y); I32(b, d.damage); I32(b, d.crackStyle);
					count++;
				}
		}
		SetI16(b, at, count);
	}

	/// 0x95: the big map when a pylon opened it, and who lives where.
	public static void Town(List<byte> b, int accepted)
	{
		U8(b, 0x95);
		U8(b, 1);
		U8(b, (byte)((Main.mapFullscreen ? 1 : 0) | (Main.resetMapFull ? 2 : 0)));
		U8(b, (byte)accepted);
		I16(b, Main.MapPylonTile.X);
		I16(b, Main.MapPylonTile.Y);
		F32(b, Main.mapFullscreenPos.X);
		F32(b, Main.mapFullscreenPos.Y);
		F32(b, Main.mapFullscreenScale);
		Main.mapFullscreen = false;
		int at = b.Count, count = 0;
		I16(b, 0);
		for (int i = 0; i < Main.maxNPCs; i++)
		{
			NPC n = Main.npc[i];
			if (!n.active) continue;
			int head = TownNPCProfiles.GetHeadIndexSafe(n);
			if (head <= 0 && !n.townNPC) continue;
			U8(b, (byte)i);
			U8(b, (byte)((n.homeless ? 1 : 0) | (n.townNPC ? 2 : 0)));
			I32(b, n.type); I32(b, n.homeTileX); I32(b, n.homeTileY); I32(b, n.housingCategory); I32(b, head);
			ShortText(b, n.FullName, 0xFFFF);
			count++;
		}
		SetI16(b, at, count);
		I16(b, WorldGen.TownManager._roomLocationPairs.Count);
		foreach (Tuple<int, Point> t in WorldGen.TownManager._roomLocationPairs)
		{
			I32(b, t.Item1); I32(b, t.Item2.X); I32(b, t.Item2.Y);
		}
	}

	/// 0x84: the containers crafting may take from.
	public static void Nearby(List<byte> b)
	{
		int slot = ItemOwnerSlot();
		var chests = new List<Chest>();
		U8(b, 0x84);
		U8(b, 0); U8(b, 0); U8(b, 0);
		int open = -1;
		Player p = slot < 0 ? null : Main.player[slot];
		if (p != null)
		{
			if (p.chest != -1)
			{
				open = Key(p.GetCurrentContainer(), slot);
				AddOnce(chests, p.GetCurrentContainer(), slot);
			}
			if (p.useVoidBag() && p.chest != -5) AddOnce(chests, p.bank4, slot);
			if (Player.Settings.CraftFromNearbyChests)
			{
				foreach (PositionedChest c in NearbyChests.GetBanksInRangeOf(p)) AddOnce(chests, c.chest, slot);
				foreach (PositionedChest c in NearbyChests.GetChestsInRangeOf(p.position)) if (!c.chest.IsLockedOrInUse()) AddOnce(chests, c.chest, slot);
			}
		}
		I32(b, chests.Count);
		foreach (Chest c in chests)
		{
			int key = Key(c, slot);
			I32(b, key);
			I32(b, (key == open ? 1 : 0) | (key >= 8000 ? 2 : 0));
			I32(b, c.item.Length);
			for (int k = 0; k < c.item.Length; k++)
			{
				U8(b, ItemListChest);
				U8(b, (byte)k);
				ItemRecord r = new ItemRecord();
				if (c.item[k] != null) Pack(c.item[k], r);
				r.ext = 0;
				r.Write(b);
				I32(b, 0);
			}
		}
	}

	private static int Key(Chest c, int slot)
	{
		if (c == null) return -1;
		if (c.bankChest)
		{
			int bank = -2 - c.index;
			return bank < 0 || bank > 3 ? -1 : 8000 + 4 * slot + bank;
		}
		return c.index >= 0 && c.index < 8000 && Main.chest[c.index] == c ? c.index : -1;
	}

	private static void AddOnce(List<Chest> all, Chest c, int slot)
	{
		int key = Key(c, slot);
		if (key < 0) return;
		foreach (Chest o in all) if (Key(o, slot) == key) return;
		all.Add(c);
	}

	/// A record of 0x86: an item picked up.
	/// `CraftingEffects.GetEffectDetails`, whose text the decompiler left with a jump.
	private static CraftingEffectDetails EffectOf(Item item)
	{
		var r = new CraftingEffectDetails { Rarity = item.rare };
		bool potion = item.healLife > 0 || item.healMana > 0 || item.buffType > 0 || ItemID.Sets.IsFood[item.type] || ItemID.Sets.SortingPriorityPotionsBuffs[item.type] != -1;
		if (potion && item.consumable) r.Style = PopupEffectStyle.Potion;
		bool metal = item.GetRollablePrefixes() != null || item.accessory || item.bodySlot != -1 || item.headSlot != -1 || item.legSlot != -1
			|| item.shoot != 0 && Main.projHook[item.shoot] || item.mountType != -1;
		if (metal) r.Style = PopupEffectStyle.Metal;
		if (metal && item.magic) r.Style = PopupEffectStyle.MagicWeapon;
		if (metal && item.melee) r.Style = PopupEffectStyle.MeleeWeapon;
		if (metal && item.ranged) r.Style = PopupEffectStyle.RangedWeapon;
		if (r.Style != PopupEffectStyle.None) r.Intensity = item.rare;
		return r;
	}

	public static void PickedUp(List<byte> b, int context, Item item, Vector2 at, int stack, bool noStack, bool longText)
	{
		CraftingEffectDetails effect = EffectOf(item);
		Color colour = Terraria.Item.GetPopupRarityColor(effect.Rarity);
		U8(b, 3);
		F32(b, at.X); F32(b, at.Y);
		I32(b, context);
		I32(b, stack);
		Flag(b, noStack);
		Flag(b, longText);
		I32(b, item.type);
		I32(b, item.rare);
		Flag(b, item.expert);
		I32(b, item.width);
		I32(b, item.height);
		string name = item.Name;
		Flag(b, name != null);
		Letters(b, name, 256);
		Letters(b, name != null ? AffixName(item) : "", 256);
		Rgba(b, colour);
		U8(b, (byte)(int)effect.Style);
		I32(b, effect.Intensity);
	}

	/// A record of 0x86: an NPC's name.
	public static void Named(List<byte> b, int context, int npc, Vector2 at, bool longer)
	{
		U8(b, 2);
		F32(b, at.X); F32(b, at.Y);
		I32(b, context);
		I32(b, npc);
		Flag(b, longer);
		Letters(b, npc > 0 ? Lang.GetNPCNameValue(npc) : "", 256);
	}

	/// A record of 0x86: an achievement.
	public static void Achieved(List<byte> b, Achievement a)
	{
		U8(b, 4);
		I64(b, 0L);
		Letters(b, a.Name, 256);
		Letters(b, a.FriendlyName.Value, 256);
		I32(b, Main.Achievements.GetIconIndex(a.Name));
	}

	/// The projectiles and NPCs whose drawing reads where they were (tools/gen-proj-trail-readers.py, tools/gen-npc-trail-readers.py).
	private static bool ProjectileTrail(int type, int style)
	{
		return type is 16 or 34 or 79 or 94 or 106 or 121 or 122 or 123 or 124 or 125 or 126 or 261 or 385 or 388 or 408 or 409 or 424 or 425 or 426 or 435 or 436 or 437 or 438 or 452 or 454 or 459 or 462 or 466 or 502 or 503 or 532 or 533 or 563 or 573 or 580 or 582 or 585 or 592 or 597 or 601 or 632 or 636 or 638 or 639 or 640 or 642 or 660 or 661 or 664 or 666 or 668 or 671 or 675 or 680 or 682 or 684 or 686 or 700 or 706 or 709 or 710 or 711 or 715 or 716 or 717 or 718 or 721 or 729 or 731 or 732 or 739 or 740 or 741 or 742 or 743 or 744 or 745 or 746 or 747 or 748 or 749 or 750 or 751 or 752 or 755 or 764 or 811 or 814 or 818 or 819 or 833 or 834 or 835 or 856 or 857 or 864 or 872 or 873 or 894 or 901 or 902 or 909 or 916 or 931 or 933 or 946 or 964 or 965 or 973 or 976 or 977 or 1001 or 1020 or 1024 or 1026 or 1037 or 1039 or 1045 or 1047 or 1049 or 1055 or 1089 or 1090 or 1097 or 1100 or 1114 or 1120 || style is 160 or 174;
	}

	private static bool NpcTrail(int type)
	{
		return type is 4 or 94 or 120 or 125 or 126 or 127 or 128 or 129 or 130 or 131 or 137 or 138 or 139 or 140 or 370 or 372 or 373 or 402 or 417 or 418 or 419 or 426 or 427 or 428 or 439 or 440 or 471 or 473 or 474 or 475 or 476 or 477 or 479 or 516 or 519 or 521 or 522 or 523 or 541 or 542 or 543 or 544 or 545 or 546 or 551 or 552 or 553 or 554 or 555 or 556 or 557 or 558 or 559 or 560 or 561 or 562 or 563 or 566 or 567 or 568 or 569 or 570 or 571 or 572 or 573 or 574 or 575 or 578 or 581 or 583 or 584 or 585 or 618 or 620 or 657 or 661 or 677 or 685;
	}

	/// The names `GetFairyQueenWeaponsColorFull` and `GetLastPrismHue` know; 0 for any other.
	private static byte DevName(string name)
	{
		switch (name)
		{
			case "Cenx": return 1;
			case "Crowno": return 2;
			case "Yoraiz0r": return 3;
			case "Jaxrud": return 4;
			case "Lazure": return 5;
			case "Leinfors": return 6;
			case "Grox The Great": return 7;
			case "Acamaeda": return 8;
			case "Alchemystics": return 9;
			case "Antithesis": return 10;
			case "Artyrian": return 11;
			case "Aurora3500": return 12;
			case "Bame": return 13;
			case "CheesyPaninie": return 14;
			case "Criddle": return 15;
			case "Darthkitten": return 16;
			case "darthmorf": return 17;
			case "Discipile": return 18;
			case "Doylee": return 19;
			case "Ghostar": return 20;
			case "GreyL1me": return 21;
			case "Jenosis": return 22;
			case "jopojelly": return 23;
			case "Jopojelly": return 24;
			case "Kazzymodus": return 25;
			case "Khaios": return 26;
			case "Loki": return 27;
			case "Luna": return 28;
			case "ManaUser": return 29;
			case "Mid": return 30;
			case "Nimbus": return 31;
			case "Nike Leon": return 32;
			case "ppowersteef": return 33;
			case "RBrandon": return 34;
			case "Redigit": return 35;
			case "Serenity": return 36;
			case "Shadouette": return 37;
			case "Sigma": return 38;
			case "teiull": return 39;
			case "Unit One": return 40;
			case "Vulpes Inculta": return 41;
			case "Waze3174": return 42;
			case "Xman101": return 43;
			case "Zoomo": return 44;
			case "Tsuki": return 45;
			case "Devalaous": return 46;
			case "Aeroblop": return 47;
			case "Darkhalis": return 48;
			case "Arkhalis": return 49;
			case "Suweeka": return 50;
			case "W1K": return 51;
			case "Random": return 52;
		}
		return 0;
	}

	public static List<byte> Ui(int reports)
	{

		int slot = ItemOwnerSlot();
		Player lp = slot >= 0 ? Main.player[slot] : null;
		int sign = lp != null ? lp.sign : -1;
		if (sign < 0 || sign >= global::Terraria.Sign.maxSigns) sign = -1;
		int hover = Main.signHover;
		if (hover < -1 || hover >= global::Terraria.Sign.maxSigns) hover = -1;
		global::Terraria.Sign open = sign >= 0 ? Main.sign[sign] : null;
		global::Terraria.Sign hovered = hover >= 0 ? Main.sign[hover] : null;
		byte[] b = new byte[4833];
		Array.Clear(b, 0, b.Length);
		b[0] = slot < 0 ? ItemOwnerNone : (byte)slot;
		byte world = 0;
		if (NPC.downedPlantBoss) world |= UiWorldDownedPlantBoss;
		if (Main.tenthAnniversaryWorld) world |= UiWorldTenthAnniversary;
		b[16] = world;
		if (slot >= 0)
		{
			Player p = Main.player[slot];
			PutI32(b, 1, p.respawnTimer);
			long lost = p.lostCoins;
			for (int i = 0; i < 8; i++) b[5 + i] = (byte)(lost >> (8 * i));
			byte lf = 0;
			if (p.pvpDeath) lf |= UiLocalPvpDeath;
			if (p.AllowsRespawnTimerSkip()) lf |= UiLocalSkipAllowed;
			if (p.detectCreature) lf |= UiLocalDetectCreature;
			if (p.stinky) lf |= UiLocalStinky;
			if (p.magicQuiver) lf |= UiLocalMagicQuiver;
			if (p.spaceGun) lf |= UiLocalSpaceGun;
			b[13] = lf;
			int owned = Math.Min(Math.Max(p.ownedProjectileCounts[651], 0), 65535);
			b[14] = (byte)owned;
			b[15] = (byte)(owned >> 8);
			PutF32(b, 17, p.meleeDamage);
			PutF32(b, 21, p.rangedDamage);
			PutF32(b, 25, p.magicDamage);
			PutF32(b, 29, p.minionDamage);
			PutF32(b, 33, p.bowEffectiveDamage);
			PutF32(b, 37, p.gunEffectiveDamage);
			PutF32(b, 41, p.specialistEffectiveDamage);
			PutF32(b, 45, p.rapidAttackBonus);
			PutI32(b, 49, p.meleeCrit);
			PutI32(b, 53, p.rangedCrit);
			PutI32(b, 57, p.magicCrit);
			PutI32(b, 61, p.revolverCritChanceBonus);
			PutF32(b, 65, p.minionKB);
			PutF32(b, 69, p.manaCost);
			Item held = p.inventory[p.selectedItem];
			b[73] = held.color.R; b[74] = held.color.G; b[75] = held.color.B; b[76] = held.color.A;
		}
		for (int i = 0; i < UiPlayerSlots; i++)
		{
			Player q = Main.player[i];
			if (!q.active) continue;
			byte f = 0;
			if (q.hostile) f |= UiPlayerHostile;
			if (q.mouseInterface) f |= UiPlayerMouseInterface;
			b[UiHeaderSize + 2 * i] = f;
			b[UiHeaderSize + 2 * i + 1] = q.difficulty;
		}
		int npcAt = UiHeaderSize + 2 * UiPlayerSlots;
		for (int i = 0; i < UiNpcSlots && i < Main.maxNPCs; i++)
		{
			NPC n = Main.npc[i];
			if (!n.active) continue;
			byte f = 0;
			if (n.townNPC) f |= UiNpcTown;
			if (n.AppearsFriendlyToHunterPotion()) f |= UiNpcHunterFriendly;
			b[npcAt + i] = f;
		}
		int itemAt = npcAt + UiNpcSlots;
		for (int i = 0; i < UiItemSlots; i++)
		{
			WorldItem it = Main.item[i];
			if (!it.active) continue;
			int at = itemAt + 6 * i;
			b[at] = it.prefix;
			b[at + 1] = (byte)(it.inner.expert ? 1 : 0);
			PutI32(b, at + 2, it.inner.rare);
		}

		PutI32(b, UiMapAt, Main.spawnTileX);
		PutI32(b, UiMapAt + 4, Main.spawnTileY);
		PutI32(b, UiMapAt + 8, lp != null ? lp.SpawnX : -1);
		PutI32(b, UiMapAt + 12, lp != null ? lp.SpawnY : -1);
		if (lp != null)
		{
			PutOptVec2(b, UiMapAt + 16, lp.PotionOfReturnHomePosition);
			PutOptVec2(b, UiMapAt + 25, lp.PotionOfReturnOriginalUsePosition);
		}
		Projectile ball = Main.LocalGolfState != null ? Main.LocalGolfState.GetLastHitBall() : null;
		if (ball != null)
		{
			b[UiMapAt + 34] = 1;
			PutI32(b, UiMapAt + 35, ball.type);
			PutVec2(b, UiMapAt + 39, ball.Center);
		}

		PutI32(b, UiInvasionAt, Main.invasionProgress);
		PutI32(b, UiInvasionAt + 4, Main.invasionProgressMax);
		PutI32(b, UiInvasionAt + 8, Main.invasionProgressIcon);
		PutI32(b, UiInvasionAt + 12, Main.invasionProgressWave);
		b[UiInvasionAt + 16] = Main.invasionProgressNearInvasion ? (byte)1 : (byte)0;
		PutI32(b, UiInvasionAt + 17, reports);

		PutItemRowBytes(b, UiReforgeAt, ItemListReforge, Main.reforgeItem);
		PutItemRowBytes(b, UiGuideAt, ItemListGuide, Main.guideItem);
		PutI32(b, UiChestAt, lp != null ? lp.chest : -1);

		PutI32(b, UiTalkAt, lp != null ? lp.talkNPC : -1);
		PutI32(b, UiSignIndexAt, sign);
		PutChatText(b, UiNpcChatAt, Main.npcChatText);
		b[UiEditSignAt] = Main.editSign ? (byte)1 : (byte)0;

		var o = new List<byte>();
		o.AddRange(b);
		I32(o, hover);
		LongText(o, open != null ? open.text : null);
		LongText(o, hovered != null ? hovered.text : null);
		LongText(o, Main.editSign ? Main.npcChatText : null);
		int at0 = o.Count, n0 = 0;
		I32(o, 0);
		for (int i = 0; i < 256; i++)
		{
			Player q = Main.player[i];
			if (!q.active) continue;
			n0++;
			U8(o, (byte)i);
			F32(o, q.lastDeathPostion.X); F32(o, q.lastDeathPostion.Y);
			U8(o, (byte)((q.showLastDeath ? 1 : 0) | (q.ShouldNotDraw ? 2 : 0)));
		}
		SetI32(o, at0, n0);
		at0 = o.Count; n0 = 0;
		I32(o, 0);
		for (int i = 0; i < Main.maxNPCs; i++)
		{
			NPC n = Main.npc[i];
			if (!n.active) continue;
			n0++;
			U8(o, (byte)i);
			MapNpc(o, n);
		}
		SetI32(o, at0, n0);
		I32(o, Main.PylonSystem.Pylons.Count);
		foreach (TeleportPylonInfo info in Main.PylonSystem.Pylons)
		{
			I16(o, info.PositionInTiles.X); I16(o, info.PositionInTiles.Y); U8(o, (byte)info.TypeOfPylon);
		}
		I32(o, NPC.RevengeManager._markers.Count);
		foreach (CoinLossRevengeSystem.RevengeMarker m in NPC.RevengeManager._markers)
		{
			F32(o, m._location.X); F32(o, m._location.Y); I32(o, m._coinsValue);
		}
		return o;
	}

	private static void MountInternals(Player p, PlayerSnap r)
	{
		r.MountPetting = (byte)((p.petting.isPetting && p.petting.mount) ? 1 : 0);
		if (!p.mount.Active) return;
		Mount m = p.mount;
		r.MountSuperCart = (byte)(m._shouldSuperCart ? 1 : 0);
		r.MountBroomWind = (byte)(Terraria.WorldGen.InAPlaceWithWind((int)(p.Center.X / 16f), (int)(p.Center.Y / 16f), 1, 1) ? 1 : 0);
		r.MountFrameExtra = m._frameExtra;
		r.MountIdleTime = m._idleTime;
		r.MountIdleTimeNext = m._idleTimeNext;
		r.MountAbilityCharge = m._abilityCharge;
		r.MountFishronCounter = p.MountFishronSpecialCounter;
		for (int k = 0; k < 16; k++) r.MountDrillBeams[k] = -1;
		if (m._mountSpecificData is Mount.ExtraFrameMountData)
		{
			Mount.ExtraFrameMountData extra = (Mount.ExtraFrameMountData)m._mountSpecificData;
			r.MountExtraFrame = extra.frame;
			r.MountExtraFrameCounter = extra.frameCounter;
		}
		if (m._mountSpecificData is Mount.DrillMountData)
		{
			Mount.DrillMountData drill = (Mount.DrillMountData)m._mountSpecificData;
			r.MountDiodeRotation = drill.diodeRotation;
			r.MountOuterRingRotation = drill.outerRingRotation;
			for (int k = 0; k < drill.beams.Length && k < 8; k++)
			{
				r.MountDrillBeams[2 * k] = drill.beams[k].curTileTarget.X;
				r.MountDrillBeams[2 * k + 1] = drill.beams[k].curTileTarget.Y;
			}
		}
	}

	private class EntitySnap
	{
		public byte Kind;
		public int Index;
		public int Type;
		public float PrevX;
		public float PrevY;
		public float X;
		public float Y;
		public float VelocityX;
		public float VelocityY;
		public int Width;
		public int Height;
		public sbyte Direction;
		public sbyte SpriteDirection;
		public float Rotation;
		public int Frame;
		public float[] Ai = new float[4];
		public int Alpha;
		public float Scale;
		public int Life;
		public int FrameX;
		public int FrameWidth;
		public int FrameHeight;
		public double FrameCounter;
		public float[] LocalAi = new float[4];
		public float GfxOffY;
		public byte Hide;
		public byte[] Tint = new byte[4];
		public int AiAction;
		public int AiStyle;
		public uint Status;
		public int HeldType;
		public int LifeMax;
		public float[] EmotePre = new float[4];
		public float[] LocalAiPre = new float[4];
		public int TownVariant;
		public int AltTexture;
		public short Owner;
		public short GlowMask;
		public short VisualIndex;
		public byte ExtraUpdates;
		public int Damage;
		public byte DontTakeDamageFromHostiles;
		public byte ShowLife;
		public float NameOver;
		public float NetOffsetX;
		public float NetOffsetY;
		public int RealLife;
		public float ShimmerTransparency;
		public byte Homeless;
		public byte ShowIndicator;
		public byte GivenNameLen;
		public ushort[] GivenName = new ushort[32];
		public int Rarity;
		public int NpcDamage;
		public byte NpcFlags;

		public void Write(List<byte> b)
		{
			U8(b, Kind);
			I32(b, Index);
			I32(b, Type);
			F32(b, PrevX);
			F32(b, PrevY);
			F32(b, X);
			F32(b, Y);
			F32(b, VelocityX);
			F32(b, VelocityY);
			I32(b, Width);
			I32(b, Height);
			I8(b, Direction);
			I8(b, SpriteDirection);
			F32(b, Rotation);
			I32(b, Frame);
			Floats(b, Ai);
			I32(b, Alpha);
			F32(b, Scale);
			I32(b, Life);
			I32(b, FrameX);
			I32(b, FrameWidth);
			I32(b, FrameHeight);
			F64(b, FrameCounter);
			Floats(b, LocalAi);
			F32(b, GfxOffY);
			U8(b, Hide);
			for (int k = 0; k < 4; k++) U8(b, Tint[k]);
			I32(b, AiAction);
			I32(b, AiStyle);
			U32(b, Status);
			I32(b, HeldType);
			I32(b, LifeMax);
			Floats(b, EmotePre);
			Floats(b, LocalAiPre);
			I32(b, TownVariant);
			I32(b, AltTexture);
			I16(b, Owner);
			I16(b, GlowMask);
			I16(b, VisualIndex);
			U8(b, ExtraUpdates);
			I32(b, Damage);
			U8(b, DontTakeDamageFromHostiles);
			U8(b, ShowLife);
			F32(b, NameOver);
			F32(b, NetOffsetX);
			F32(b, NetOffsetY);
			I32(b, RealLife);
			F32(b, ShimmerTransparency);
			U8(b, Homeless);
			U8(b, ShowIndicator);
			U8(b, GivenNameLen);
			Letters(b, GivenName);
			I32(b, Rarity);
			I32(b, NpcDamage);
			U8(b, NpcFlags);
		}
	}

	private class PlayerSnap
	{
		public int Index;
		public float MountedCenterX;
		public float MountedCenterY;
		public float GfxOffY;
		public float GravDir;
		public float FullRotation;
		public int MountType;
		public int MountPlayerOffset;
		public float ArmX;
		public float ArmY;
		public float SleepOffsetX;
		public float SleepOffsetY;
		public float SitOffsetX;
		public float SitOffsetY;
		public float SitSeat;
		public int ItemAnimation;
		public int ItemAnimationMax;
		public int HeldHoldStyle;
		public int HeldUseStyle;
		public int HeldUseAnimation;
		public short BodyFrameWidth;
		public short BodyFrameHeight;
		public byte[] ShirtColor = new byte[4];
		public byte[] UnderShirtColor = new byte[4];
		public int Head;
		public int Body;
		public int StringColor;
		public float Stealth;
		public float GhostFade;
		public float MeleeSpeed;
		public float WhipRangeMultiplier;
		public int MaxMinions;
		public int PettingProj;
		public short[] OwnedCounts = new short[4];
		public int CPet;
		public uint Flags;
		public byte NameId;
		public int MiscCounter;
		public int SkinVariant;
		public int Hair;
		public int HairDye;
		public int SkinDyePacked;
		public int Legs;
		public int Handon;
		public int Handoff;
		public int Face;
		public int FaceHead;
		public int Front;
		public int Coat;
		public int VisualType;
		public int VisualUseStyle;
		public int VisualHoldStyle;
		public int VisualFishingPole;
		public int HoldType;
		public int HoldFishingPole;
		public int HeldProj;
		public int SittingIndex;
		public int SleepingIndex;
		public float MountHeightOffset;
		public float MountXOffset;
		public float SeatOffsetX;
		public float SeatOffsetY;
		public float BedOffsetX;
		public float BedOffsetY;
		public float PosX;
		public float PosY;
		public float CenterX;
		public float CenterY;
		public float ItemLocX;
		public float ItemLocY;
		public int Width;
		public int Height;
		public short BodyFrameX;
		public byte FrontArmEnabled;
		public int FrontArmStretch;
		public float FrontArmRotation;
		public byte BackArmEnabled;
		public int BackArmStretch;
		public float BackArmRotation;
		public int[] Copied = new int[29];
		public int[] Armor = new int[20];
		public int[] Dye = new int[10];
		public int[] MiscEquips = new int[5];
		public int[] MiscDyes = new int[5];
		public byte[] HairColor = new byte[4];
		public byte[] EyeColor = new byte[4];
		public byte[] SkinColor = new byte[4];
		public byte[] PantsColor = new byte[4];
		public byte[] ShoeColor = new byte[4];
		public int ImmuneAlpha;
		public float ShimmerTransparency;
		public uint DrawFlags;
		public short[] LegFrame = new short[4];
		public float BodyPositionX;
		public float BodyPositionY;
		public float LegPositionX;
		public float LegPositionY;
		public float BodyRotation;
		public float LegRotation;
		public byte Invis;
		public byte HasFloatingTube;
		public byte Dead;
		public byte DrawingFootball;
		public int Shoe;
		public int BalloonFront;
		public float HeadPositionX;
		public float HeadPositionY;
		public float HeadRotation;
		public int EyeFrame;
		public byte YoraizDarkness;
		public int EffHeadType0;
		public int EffHeadType10;
		public int EffHeadStack0;
		public int EffHeadStack10;
		public byte BabyBird;
		public int RabbitOrderFrame;
		public int MountFrame;
		public byte DisplayDoll;
		public int StatLife;
		public int StatLifeMax;
		public int TownNpcs;
		public byte Wet;
		public byte ZoneCorrupt;
		public byte ZoneCrimson;
		public byte ZoneGraveyard;
		public byte AnyDanger;
		public byte LanternUp;
		public byte PartyUp;
		public float[] ItemFlamePos = new float[14];
		public int FaceMask;
		public int FaceFlower;
		public int Neck;
		public byte HasUnicornHorn;
		public byte HasAngelHalo;
		public int AdvShadowCount;
		public float[] AdvShadowPos = new float[62];
		public int CHead;
		public int CFace;
		public int CFaceHead;
		public int CFaceMask;
		public int CFaceFlower;
		public int CNeck;
		public int CUnicornHorn;
		public int CAngelHalo;
		public int Wings;
		public int WingFrame;
		public int Balloon;
		public int Backpack;
		public int Tail;
		public int Grappling0;
		public byte WingsAlwaysAnimated;
		public int Owned902;
		public byte MountActive;
		public byte TurtleArmor;
		public int Back;
		public int Shield;
		public byte ShieldRaised;
		public int ShieldParryTimeLeft;
		public int SolarShields;
		public float SolarShieldPos0X;
		public float SolarShieldPos0Y;
		public byte MountCart;
		public int Waist;
		public byte Frozen;
		public byte Pulley;
		public float ItemRotation;
		public byte HeldNoUseGraphic;
		public byte HeldNoWet;
		public byte HeldClaw;
		public float HeldScale;
		public int HeldAlpha;
		public byte ItemColorR;
		public byte ItemColorG;
		public byte ItemColorB;
		public byte ItemColorA;
		public int HeldDrawType;
		public int HeldGlowMask;
		public byte HeldColorR;
		public byte HeldColorG;
		public byte HeldColorB;
		public byte HeldColorA;
		public int HeldShoot;
		public uint HeldBits;
		public float HeldEssScale;
		public int HeldDiscoR;
		public int HeldDiscoG;
		public int HeldDiscoB;
		public byte HeldGFade;
		public int CarpetFrame;
		public int StoolDye;
		public byte StoolInUse;
		public byte PulleyDir;
		public int PulleyFrame;
		public byte Webbed;
		public byte Shimmering;
		public int MountFrameExtra;
		public int MountIdleTime;
		public int MountIdleTimeNext;
		public int MountAbilityCharge;
		public float MountFishronCounter;
		public int MountExtraFrame;
		public float MountExtraFrameCounter;
		public float MountDiodeRotation;
		public float MountOuterRingRotation;
		public int[] MountDrillBeams = new int[16];
		public byte MountSuperCart;
		public byte MountBroomWind;
		public byte MountPetting;
		public byte Electrified;
		public byte IceBarrier;
		public byte IceBarrierFrame;
		public byte OwnedLargeGems;
		public byte SetForbidden;
		public byte SetForbiddenCooldownLocked;
		public byte EyebrellaCloud;
		public byte BeetleOffense;
		public byte BeetleDefense;
		public int BeetleOrbs;
		public int BeetleFrame;
		public float[] BeetlePos = new float[6];
		public float[] BeetleVel = new float[6];
		public int HeldProjDrawLayer;
		public byte LeinforsHair;
		public int CLight;
		public int CMinion;
		public int CGrapple;
		public int CMount;
		public int CMinecart;
		public int StatMana;
		public int StatManaMax2;
		public float VelX;
		public float VelY;
		public byte[] HairDyeColor = new byte[4];
		public byte ZoneShimmer;
		public int WaterStyle;
		public byte[] HairColorRaw = new byte[4];
		public float HeldItemScale;
		public int MinionAttackTargetNpc;
		public int Team;
		public byte NameLen;
		public ushort[] Name = new ushort[20];
		public int StatLifeMaxBase;
		public byte Ghost;
		public int[] BuffType = new int[44];
		public int[] BuffTime = new int[44];
		public int Breath;
		public int BreathMax;
		public int LavaTime;
		public int LavaMax;
		public byte LavaWet;
		public byte HoneyWet;
		public int MountBuff;
		public int SelectedItem;
		public byte HbLocked;
		public byte[] HideInfo = new byte[13];
		public byte[] BuilderAccStatus = new byte[12];
		public int AccWatch;
		public double AccWatchTime;
		public int AccDepthMeter;
		public int AccCompass;
		public byte AccCalendar;
		public byte AccWeatherRadio;
		public byte AccStopwatch;
		public byte AccOreFinder;
		public byte AccFishFinder;
		public byte AccJarOfSouls;
		public byte AccDreamCatcher;
		public byte AccCritterGuide;
		public byte AccCritterGuideNumber;
		public byte AccCritterGuideCounter;
		public byte AccThirdEye;
		public byte AccThirdEyeNumber;
		public byte AccThirdEyeCounter;
		public int Spectating;
		public byte CanDeathSpectate;
		public int Sign;
		public int Chest;
		public int LastCreatureHit;
		public int LastCreatureKillCount;
		public int FishBaitType;
		public int FishFinalLevel;
		public byte InfoAccMechShowWires;
		public byte AutoPaint;
		public byte AutoActuator;
		public byte UnlockedBiomeTorches;
		public byte ExtraAccessory;
		public int SelectedHotbar;
		public byte SelectedOverridden;
		public int PotionDelay;
		public int PotionDelayTime;
		public int ManaPotionDelay;
		public int CurrentLoadoutIndex;
		public byte AnyToSpectate;
		public int[] HotbarCount = new int[10];
		public byte[] HideVisibleAccessory = new byte[10];
		public byte Channel;
		public byte HideMisc;
		public byte SuperCart;

		public void Write(List<byte> b)
		{
			I32(b, Index);
			F32(b, MountedCenterX);
			F32(b, MountedCenterY);
			F32(b, GfxOffY);
			F32(b, GravDir);
			F32(b, FullRotation);
			I32(b, MountType);
			I32(b, MountPlayerOffset);
			F32(b, ArmX);
			F32(b, ArmY);
			F32(b, SleepOffsetX);
			F32(b, SleepOffsetY);
			F32(b, SitOffsetX);
			F32(b, SitOffsetY);
			F32(b, SitSeat);
			I32(b, ItemAnimation);
			I32(b, ItemAnimationMax);
			I32(b, HeldHoldStyle);
			I32(b, HeldUseStyle);
			I32(b, HeldUseAnimation);
			I16(b, BodyFrameWidth);
			I16(b, BodyFrameHeight);
			for (int k = 0; k < 4; k++) U8(b, ShirtColor[k]);
			for (int k = 0; k < 4; k++) U8(b, UnderShirtColor[k]);
			I32(b, Head);
			I32(b, Body);
			I32(b, StringColor);
			F32(b, Stealth);
			F32(b, GhostFade);
			F32(b, MeleeSpeed);
			F32(b, WhipRangeMultiplier);
			I32(b, MaxMinions);
			I32(b, PettingProj);
			for (int k = 0; k < 4; k++) I16(b, OwnedCounts[k]);
			I32(b, CPet);
			U32(b, Flags);
			U8(b, NameId);
			I32(b, MiscCounter);
			I32(b, SkinVariant);
			I32(b, Hair);
			I32(b, HairDye);
			I32(b, SkinDyePacked);
			I32(b, Legs);
			I32(b, Handon);
			I32(b, Handoff);
			I32(b, Face);
			I32(b, FaceHead);
			I32(b, Front);
			I32(b, Coat);
			I32(b, VisualType);
			I32(b, VisualUseStyle);
			I32(b, VisualHoldStyle);
			I32(b, VisualFishingPole);
			I32(b, HoldType);
			I32(b, HoldFishingPole);
			I32(b, HeldProj);
			I32(b, SittingIndex);
			I32(b, SleepingIndex);
			F32(b, MountHeightOffset);
			F32(b, MountXOffset);
			F32(b, SeatOffsetX);
			F32(b, SeatOffsetY);
			F32(b, BedOffsetX);
			F32(b, BedOffsetY);
			F32(b, PosX);
			F32(b, PosY);
			F32(b, CenterX);
			F32(b, CenterY);
			F32(b, ItemLocX);
			F32(b, ItemLocY);
			I32(b, Width);
			I32(b, Height);
			I16(b, BodyFrameX);
			U8(b, FrontArmEnabled);
			I32(b, FrontArmStretch);
			F32(b, FrontArmRotation);
			U8(b, BackArmEnabled);
			I32(b, BackArmStretch);
			F32(b, BackArmRotation);
			for (int k = 0; k < 29; k++) I32(b, Copied[k]);
			for (int k = 0; k < 20; k++) I32(b, Armor[k]);
			for (int k = 0; k < 10; k++) I32(b, Dye[k]);
			for (int k = 0; k < 5; k++) I32(b, MiscEquips[k]);
			for (int k = 0; k < 5; k++) I32(b, MiscDyes[k]);
			for (int k = 0; k < 4; k++) U8(b, HairColor[k]);
			for (int k = 0; k < 4; k++) U8(b, EyeColor[k]);
			for (int k = 0; k < 4; k++) U8(b, SkinColor[k]);
			for (int k = 0; k < 4; k++) U8(b, PantsColor[k]);
			for (int k = 0; k < 4; k++) U8(b, ShoeColor[k]);
			I32(b, ImmuneAlpha);
			F32(b, ShimmerTransparency);
			U32(b, DrawFlags);
			for (int k = 0; k < 4; k++) I16(b, LegFrame[k]);
			F32(b, BodyPositionX);
			F32(b, BodyPositionY);
			F32(b, LegPositionX);
			F32(b, LegPositionY);
			F32(b, BodyRotation);
			F32(b, LegRotation);
			U8(b, Invis);
			U8(b, HasFloatingTube);
			U8(b, Dead);
			U8(b, DrawingFootball);
			I32(b, Shoe);
			I32(b, BalloonFront);
			F32(b, HeadPositionX);
			F32(b, HeadPositionY);
			F32(b, HeadRotation);
			I32(b, EyeFrame);
			U8(b, YoraizDarkness);
			I32(b, EffHeadType0);
			I32(b, EffHeadType10);
			I32(b, EffHeadStack0);
			I32(b, EffHeadStack10);
			U8(b, BabyBird);
			I32(b, RabbitOrderFrame);
			I32(b, MountFrame);
			U8(b, DisplayDoll);
			I32(b, StatLife);
			I32(b, StatLifeMax);
			I32(b, TownNpcs);
			U8(b, Wet);
			U8(b, ZoneCorrupt);
			U8(b, ZoneCrimson);
			U8(b, ZoneGraveyard);
			U8(b, AnyDanger);
			U8(b, LanternUp);
			U8(b, PartyUp);
			for (int k = 0; k < 14; k++) F32(b, ItemFlamePos[k]);
			I32(b, FaceMask);
			I32(b, FaceFlower);
			I32(b, Neck);
			U8(b, HasUnicornHorn);
			U8(b, HasAngelHalo);
			I32(b, AdvShadowCount);
			for (int k = 0; k < 62; k++) F32(b, AdvShadowPos[k]);
			I32(b, CHead);
			I32(b, CFace);
			I32(b, CFaceHead);
			I32(b, CFaceMask);
			I32(b, CFaceFlower);
			I32(b, CNeck);
			I32(b, CUnicornHorn);
			I32(b, CAngelHalo);
			I32(b, Wings);
			I32(b, WingFrame);
			I32(b, Balloon);
			I32(b, Backpack);
			I32(b, Tail);
			I32(b, Grappling0);
			U8(b, WingsAlwaysAnimated);
			I32(b, Owned902);
			U8(b, MountActive);
			U8(b, TurtleArmor);
			I32(b, Back);
			I32(b, Shield);
			U8(b, ShieldRaised);
			I32(b, ShieldParryTimeLeft);
			I32(b, SolarShields);
			F32(b, SolarShieldPos0X);
			F32(b, SolarShieldPos0Y);
			U8(b, MountCart);
			I32(b, Waist);
			U8(b, Frozen);
			U8(b, Pulley);
			F32(b, ItemRotation);
			U8(b, HeldNoUseGraphic);
			U8(b, HeldNoWet);
			U8(b, HeldClaw);
			F32(b, HeldScale);
			I32(b, HeldAlpha);
			U8(b, ItemColorR);
			U8(b, ItemColorG);
			U8(b, ItemColorB);
			U8(b, ItemColorA);
			I32(b, HeldDrawType);
			I32(b, HeldGlowMask);
			U8(b, HeldColorR);
			U8(b, HeldColorG);
			U8(b, HeldColorB);
			U8(b, HeldColorA);
			I32(b, HeldShoot);
			U32(b, HeldBits);
			F32(b, HeldEssScale);
			I32(b, HeldDiscoR);
			I32(b, HeldDiscoG);
			I32(b, HeldDiscoB);
			U8(b, HeldGFade);
			I32(b, CarpetFrame);
			I32(b, StoolDye);
			U8(b, StoolInUse);
			U8(b, PulleyDir);
			I32(b, PulleyFrame);
			U8(b, Webbed);
			U8(b, Shimmering);
			I32(b, MountFrameExtra);
			I32(b, MountIdleTime);
			I32(b, MountIdleTimeNext);
			I32(b, MountAbilityCharge);
			F32(b, MountFishronCounter);
			I32(b, MountExtraFrame);
			F32(b, MountExtraFrameCounter);
			F32(b, MountDiodeRotation);
			F32(b, MountOuterRingRotation);
			for (int k = 0; k < 16; k++) I32(b, MountDrillBeams[k]);
			U8(b, MountSuperCart);
			U8(b, MountBroomWind);
			U8(b, MountPetting);
			U8(b, Electrified);
			U8(b, IceBarrier);
			U8(b, IceBarrierFrame);
			U8(b, OwnedLargeGems);
			U8(b, SetForbidden);
			U8(b, SetForbiddenCooldownLocked);
			U8(b, EyebrellaCloud);
			U8(b, BeetleOffense);
			U8(b, BeetleDefense);
			I32(b, BeetleOrbs);
			I32(b, BeetleFrame);
			for (int k = 0; k < 6; k++) F32(b, BeetlePos[k]);
			for (int k = 0; k < 6; k++) F32(b, BeetleVel[k]);
			I32(b, HeldProjDrawLayer);
			U8(b, LeinforsHair);
			I32(b, CLight);
			I32(b, CMinion);
			I32(b, CGrapple);
			I32(b, CMount);
			I32(b, CMinecart);
			I32(b, StatMana);
			I32(b, StatManaMax2);
			F32(b, VelX);
			F32(b, VelY);
			for (int k = 0; k < 4; k++) U8(b, HairDyeColor[k]);
			U8(b, ZoneShimmer);
			I32(b, WaterStyle);
			for (int k = 0; k < 4; k++) U8(b, HairColorRaw[k]);
			F32(b, HeldItemScale);
			I32(b, MinionAttackTargetNpc);
			I32(b, Team);
			U8(b, NameLen);
			for (int k = 0; k < 20; k++) U16(b, Name[k]);
			I32(b, StatLifeMaxBase);
			U8(b, Ghost);
			for (int k = 0; k < 44; k++) I32(b, BuffType[k]);
			for (int k = 0; k < 44; k++) I32(b, BuffTime[k]);
			I32(b, Breath);
			I32(b, BreathMax);
			I32(b, LavaTime);
			I32(b, LavaMax);
			U8(b, LavaWet);
			U8(b, HoneyWet);
			I32(b, MountBuff);
			I32(b, SelectedItem);
			U8(b, HbLocked);
			for (int k = 0; k < 13; k++) U8(b, HideInfo[k]);
			for (int k = 0; k < 12; k++) U8(b, BuilderAccStatus[k]);
			I32(b, AccWatch);
			F64(b, AccWatchTime);
			I32(b, AccDepthMeter);
			I32(b, AccCompass);
			U8(b, AccCalendar);
			U8(b, AccWeatherRadio);
			U8(b, AccStopwatch);
			U8(b, AccOreFinder);
			U8(b, AccFishFinder);
			U8(b, AccJarOfSouls);
			U8(b, AccDreamCatcher);
			U8(b, AccCritterGuide);
			U8(b, AccCritterGuideNumber);
			U8(b, AccCritterGuideCounter);
			U8(b, AccThirdEye);
			U8(b, AccThirdEyeNumber);
			U8(b, AccThirdEyeCounter);
			I32(b, Spectating);
			U8(b, CanDeathSpectate);
			I32(b, Sign);
			I32(b, Chest);
			I32(b, LastCreatureHit);
			I32(b, LastCreatureKillCount);
			I32(b, FishBaitType);
			I32(b, FishFinalLevel);
			U8(b, InfoAccMechShowWires);
			U8(b, AutoPaint);
			U8(b, AutoActuator);
			U8(b, UnlockedBiomeTorches);
			U8(b, ExtraAccessory);
			I32(b, SelectedHotbar);
			U8(b, SelectedOverridden);
			I32(b, PotionDelay);
			I32(b, PotionDelayTime);
			I32(b, ManaPotionDelay);
			I32(b, CurrentLoadoutIndex);
			U8(b, AnyToSpectate);
			for (int k = 0; k < 10; k++) I32(b, HotbarCount[k]);
			for (int k = 0; k < 10; k++) U8(b, HideVisibleAccessory[k]);
			U8(b, Channel);
			U8(b, HideMisc);
			U8(b, SuperCart);
		}
	}

	private class ContainerScalars
	{
		public int ChestX;
		public int ChestY;
		public byte NameLen;
		public ushort[] Name = new ushort[20];
		public int DisableVoidBag;
		public byte VoidVault;
		public ulong ChestStack;

		public void Write(List<byte> b)
		{
			I32(b, ChestX);
			I32(b, ChestY);
			U8(b, NameLen);
			for (int k = 0; k < 20; k++) U16(b, Name[k]);
			I32(b, DisableVoidBag);
			U8(b, VoidVault);
			U64(b, ChestStack);
		}
	}

	private class WorldSnap
	{
		public uint Tick;
		public double Time;
		public byte DayTime;
		public int MoonPhase;
		public float WindSpeed;
		public byte Raining;
		public double TimeForVisualEffects;
		public float GlobalTimeWrappedHourly;
		public ulong EventFlags;
		public float CloudBGActive;
		public float CloudAlpha;
		public int DayRate;
		public byte MouseTextColor;
		public ushort ShieldStrengthTowerSolar;
		public ushort ShieldStrengthTowerVortex;
		public ushort ShieldStrengthTowerNebula;
		public ushort ShieldStrengthTowerStardust;
		public byte SmartCursorShowing;
		public int SmartCursorX;
		public int SmartCursorY;
		public byte LockedDirectionSet;
		public sbyte LockedDirectionX;
		public sbyte LockedDirectionY;
		public byte VampireSeed;
		public double WorldSurface;
		public double RockLayer;
		public float MaxRaining;
		public int NumClouds;
		public byte Sandstorm;
		public byte Storm;
		public int BestOreType;
		public int BestOreX;
		public int BestOreY;

		public void Write(List<byte> b)
		{
			U32(b, Tick);
			F64(b, Time);
			U8(b, DayTime);
			I32(b, MoonPhase);
			F32(b, WindSpeed);
			U8(b, Raining);
			F64(b, TimeForVisualEffects);
			F32(b, GlobalTimeWrappedHourly);
			U64(b, EventFlags);
			F32(b, CloudBGActive);
			F32(b, CloudAlpha);
			I32(b, DayRate);
			U8(b, MouseTextColor);
			U16(b, ShieldStrengthTowerSolar);
			U16(b, ShieldStrengthTowerVortex);
			U16(b, ShieldStrengthTowerNebula);
			U16(b, ShieldStrengthTowerStardust);
			U8(b, SmartCursorShowing);
			I32(b, SmartCursorX);
			I32(b, SmartCursorY);
			U8(b, LockedDirectionSet);
			I8(b, LockedDirectionX);
			I8(b, LockedDirectionY);
			U8(b, VampireSeed);
			F64(b, WorldSurface);
			F64(b, RockLayer);
			F32(b, MaxRaining);
			I32(b, NumClouds);
			U8(b, Sandstorm);
			U8(b, Storm);
			I32(b, BestOreType);
			I32(b, BestOreX);
			I32(b, BestOreY);
		}
	}

	private class ItemRecord
	{
		public int width;
		public int height;
		public byte questItem;
		public byte flame;
		public byte mech;
		public int tileWand;
		public byte wornArmor;
		public int tooltipContext;
		public int tooltipSlot;
		public byte dye;
		public int fishingPole;
		public int bait;
		public short makeNPC;
		public byte expertOnly;
		public byte expert;
		public byte isAShopItem;
		public short hairDye;
		public byte paint;
		public byte paintCoating;
		public int type;
		public byte favorited;
		public int holdStyle;
		public int useStyle;
		public byte channel;
		public byte accessory;
		public int useAnimation;
		public int useTime;
		public int stack;
		public int maxStack;
		public int pick;
		public int axe;
		public int hammer;
		public int tileBoost;
		public int createTile;
		public int createWall;
		public int placeStyle;
		public int damage;
		public float knockBack;
		public int healLife;
		public int healMana;
		public byte potion;
		public byte consumable;
		public byte autoReuse;
		public byte useTurn;
		public int alpha;
		public short glowMask;
		public float scale;
		public float useSoundPitch;
		public int defense;
		public int headSlot;
		public int bodySlot;
		public int legSlot;
		public sbyte handOnSlot;
		public sbyte handOffSlot;
		public sbyte backSlot;
		public sbyte frontSlot;
		public sbyte shoeSlot;
		public sbyte waistSlot;
		public sbyte wingSlot;
		public sbyte shieldSlot;
		public sbyte neckSlot;
		public sbyte faceSlot;
		public sbyte balloonSlot;
		public sbyte beardSlot;
		public sbyte voiceSlot;
		public int stringColor;
		public int rare;
		public int shoot;
		public float shootSpeed;
		public int ammo;
		public byte notAmmo;
		public int useAmmo;
		public int lifeRegen;
		public int manaIncrease;
		public byte buyOnce;
		public int mana;
		public byte noUseGraphic;
		public byte noMelee;
		public int value;
		public byte buy;
		public byte social;
		public byte vanity;
		public byte material;
		public byte noWet;
		public int buffType;
		public int buffTime;
		public int mountType;
		public byte cartTrack;
		public byte uniqueStack;
		public int shopSpecialCurrency;
		public byte shootsEveryUse;
		public byte chlorophyteExtractinatorConsumable;
		public byte DD2Summon;
		public int crit;
		public int armorPenetration;
		public int bonusTagDamage;
		public byte prefix;
		public byte melee;
		public byte magic;
		public byte ranged;
		public byte summon;
		public byte sentry;
		public int reuseDelay;
		public byte newAndShiny;
		public byte hasVanityEffects;
		public uint ext;

		public void Write(List<byte> b)
		{
			I32(b, width);
			I32(b, height);
			U8(b, questItem);
			U8(b, flame);
			U8(b, mech);
			I32(b, tileWand);
			U8(b, wornArmor);
			I32(b, tooltipContext);
			I32(b, tooltipSlot);
			U8(b, dye);
			I32(b, fishingPole);
			I32(b, bait);
			I16(b, makeNPC);
			U8(b, expertOnly);
			U8(b, expert);
			U8(b, isAShopItem);
			I16(b, hairDye);
			U8(b, paint);
			U8(b, paintCoating);
			I32(b, type);
			U8(b, favorited);
			I32(b, holdStyle);
			I32(b, useStyle);
			U8(b, channel);
			U8(b, accessory);
			I32(b, useAnimation);
			I32(b, useTime);
			I32(b, stack);
			I32(b, maxStack);
			I32(b, pick);
			I32(b, axe);
			I32(b, hammer);
			I32(b, tileBoost);
			I32(b, createTile);
			I32(b, createWall);
			I32(b, placeStyle);
			I32(b, damage);
			F32(b, knockBack);
			I32(b, healLife);
			I32(b, healMana);
			U8(b, potion);
			U8(b, consumable);
			U8(b, autoReuse);
			U8(b, useTurn);
			I32(b, alpha);
			I16(b, glowMask);
			F32(b, scale);
			F32(b, useSoundPitch);
			I32(b, defense);
			I32(b, headSlot);
			I32(b, bodySlot);
			I32(b, legSlot);
			I8(b, handOnSlot);
			I8(b, handOffSlot);
			I8(b, backSlot);
			I8(b, frontSlot);
			I8(b, shoeSlot);
			I8(b, waistSlot);
			I8(b, wingSlot);
			I8(b, shieldSlot);
			I8(b, neckSlot);
			I8(b, faceSlot);
			I8(b, balloonSlot);
			I8(b, beardSlot);
			I8(b, voiceSlot);
			I32(b, stringColor);
			I32(b, rare);
			I32(b, shoot);
			F32(b, shootSpeed);
			I32(b, ammo);
			U8(b, notAmmo);
			I32(b, useAmmo);
			I32(b, lifeRegen);
			I32(b, manaIncrease);
			U8(b, buyOnce);
			I32(b, mana);
			U8(b, noUseGraphic);
			U8(b, noMelee);
			I32(b, value);
			U8(b, buy);
			U8(b, social);
			U8(b, vanity);
			U8(b, material);
			U8(b, noWet);
			I32(b, buffType);
			I32(b, buffTime);
			I32(b, mountType);
			U8(b, cartTrack);
			U8(b, uniqueStack);
			I32(b, shopSpecialCurrency);
			U8(b, shootsEveryUse);
			U8(b, chlorophyteExtractinatorConsumable);
			U8(b, DD2Summon);
			I32(b, crit);
			I32(b, armorPenetration);
			I32(b, bonusTagDamage);
			U8(b, prefix);
			U8(b, melee);
			U8(b, magic);
			U8(b, ranged);
			U8(b, summon);
			U8(b, sentry);
			I32(b, reuseDelay);
			U8(b, newAndShiny);
			U8(b, hasVanityEffects);
			U32(b, ext);
		}
	}

	private static PlayerSnap PlayerSnapOf(int i)
	{
		Player p = Main.player[i];
		Item held = p.inventory[p.selectedItem];
		var r = new PlayerSnap
		{
			Index = i,
			MountedCenterX = p.MountedCenter.X, MountedCenterY = p.MountedCenter.Y,
			GfxOffY = p.gfxOffY, GravDir = p.gravDir, FullRotation = p.fullRotation,
			MountType = p.mount.Active ? p.mount.Type : -1,
			MountPlayerOffset = p.mount.PlayerOffset,
			ItemAnimation = p.itemAnimation, ItemAnimationMax = p.itemAnimationMax,
			HeldHoldStyle = held.holdStyle, HeldUseStyle = held.useStyle,
			HeldUseAnimation = Terraria.ID.ContentSamples.ItemsByType.TryGetValue(held.type, out Item sample) ? sample.useAnimation : 0,
			BodyFrameWidth = (short)p.bodyFrame.Width, BodyFrameHeight = (short)p.bodyFrame.Height,
			Head = p.head, Body = p.body, StringColor = p.stringColor,
			Stealth = p.stealth, GhostFade = p.ghostFade, MeleeSpeed = p.meleeSpeed, WhipRangeMultiplier = p.whipRangeMultiplier,
			MaxMinions = p.maxMinions, PettingProj = p.petting.proj, CPet = p.cPet,
			NameId = DevName(p.name),
			MiscCounter = p.miscCounter,
			HeldItemScale = p.inventory[p.selectedItem].scale,
			MinionAttackTargetNpc = p.MinionAttackTargetNPC,
			Team = p.team,
		};
		PackUtf16(p.name, 20, out r.NameLen, r.Name);

		r.StatLifeMaxBase = p.statLifeMax;
		r.Ghost = (byte)(p.ghost ? 1 : 0);
		for (int k = 0; k < Player.maxBuffs; k++) { r.BuffType[k] = p.buffType[k]; r.BuffTime[k] = p.buffTime[k]; }
		r.Breath = p.breath; r.BreathMax = p.breathMax;
		r.LavaTime = p.lavaTime; r.LavaMax = p.lavaMax;
		r.LavaWet = (byte)(p.lavaWet ? 1 : 0);
		r.HoneyWet = (byte)(p.honeyWet ? 1 : 0);
		r.MountBuff = p.mount.Active ? p.mount.BuffType : -1;

		r.SelectedItem = p.selectedItem;
		r.HbLocked = (byte)(p.hbLocked ? 1 : 0);
		for (int k = 0; k < 13; k++) r.HideInfo[k] = (byte)(p.hideInfo[k] ? 1 : 0);
		for (int k = 0; k < 12; k++) r.BuilderAccStatus[k] = (byte)p.builderAccStatus[k];
		r.AccWatch = p.accWatch; r.AccWatchTime = p.accWatchTime;
		r.AccDepthMeter = p.accDepthMeter; r.AccCompass = p.accCompass;
		r.AccCalendar = (byte)(p.accCalendar ? 1 : 0); r.AccWeatherRadio = (byte)(p.accWeatherRadio ? 1 : 0);
		r.AccStopwatch = (byte)(p.accStopwatch ? 1 : 0); r.AccOreFinder = (byte)(p.accOreFinder ? 1 : 0);
		r.AccFishFinder = (byte)(p.accFishFinder ? 1 : 0); r.AccJarOfSouls = (byte)(p.accJarOfSouls ? 1 : 0);
		r.AccDreamCatcher = (byte)(p.accDreamCatcher ? 1 : 0); r.AccCritterGuide = (byte)(p.accCritterGuide ? 1 : 0);
		r.AccCritterGuideNumber = p.accCritterGuideNumber; r.AccCritterGuideCounter = p.accCritterGuideCounter;
		r.AccThirdEye = (byte)(p.accThirdEye ? 1 : 0); r.AccThirdEyeNumber = p.accThirdEyeNumber; r.AccThirdEyeCounter = p.accThirdEyeCounter;
		r.Spectating = p.spectating;
		r.CanDeathSpectate = (byte)(p.CanDeathSpectate ? 1 : 0);
		r.Sign = p.sign; r.Chest = p.chest;

		r.LastCreatureHit = p.lastCreatureHit;
		r.LastCreatureKillCount = p.lastCreatureHit > 0 ? Terraria.GameContent.BannerSystem.GetKillCount(p.lastCreatureHit) : 0;
		PlayerFishingConditions fishing = p.GetFishingConditions();
		r.FishBaitType = fishing.BaitItemType; r.FishFinalLevel = fishing.FinalFishingLevel;
		r.InfoAccMechShowWires = (byte)(p.InfoAccMechShowWires ? 1 : 0);
		r.AutoPaint = (byte)(p.autoPaint ? 1 : 0); r.AutoActuator = (byte)(p.autoActuator ? 1 : 0);
		r.UnlockedBiomeTorches = (byte)(p.unlockedBiomeTorches ? 1 : 0);
		r.ExtraAccessory = (byte)(p.extraAccessory ? 1 : 0);
		Vector2 arm = p.GetArmPosition();
		r.ArmX = arm.X; r.ArmY = arm.Y;
		p.sleeping.GetSleepingOffsetInfo(p, out Vector2 sleep);
		r.SleepOffsetX = sleep.X; r.SleepOffsetY = sleep.Y;
		p.sitting.GetSittingOffsetInfo(p, out Vector2 sit, out float seat);
		r.SitOffsetX = sit.X; r.SitOffsetY = sit.Y; r.SitSeat = seat;
		r.ShirtColor[0] = p.shirtColor.R; r.ShirtColor[1] = p.shirtColor.G; r.ShirtColor[2] = p.shirtColor.B; r.ShirtColor[3] = p.shirtColor.A;
		r.UnderShirtColor[0] = p.underShirtColor.R; r.UnderShirtColor[1] = p.underShirtColor.G; r.UnderShirtColor[2] = p.underShirtColor.B; r.UnderShirtColor[3] = p.underShirtColor.A;
		r.OwnedCounts[0] = (short)p.ownedProjectileCounts[722];
		r.OwnedCounts[1] = (short)p.ownedProjectileCounts[970];
		uint f = 0;
		if (p.sleeping.isSleeping) f |= 1u << 0;
		if (p.sitting.isSitting) f |= 1u << 1;
		if (held.ranged) f |= 1u << 2;
		if (held.fishingPole != 0) f |= 1u << 3;
		if (held.type > 0 && Terraria.ID.ItemID.Sets.Yoyo[held.type]) f |= 1u << 4;
		if (held.type > 0 && Terraria.ID.ItemID.Sets.IsAKite[held.type]) f |= 1u << 5;
		if (p.shroomiteStealth) f |= 1u << 6;
		if (p.setVortex) f |= 1u << 7;
		if (p.wet) f |= 1u << 8;
		if (p.slowMagicUse) f |= 1u << 9;
		if (p.isDisplayDollOrInanimate) f |= 1u << 10;
		if (p.petting.isPetting) f |= 1u << 11;
		r.Flags = f;

		r.Electrified = (byte)(p.electrified ? 1 : 0);
		r.IceBarrier = (byte)(p.iceBarrier ? 1 : 0);
		r.IceBarrierFrame = p.iceBarrierFrame;
		r.OwnedLargeGems = (byte)p.ownedLargeGems;
		r.SetForbidden = (byte)(p.setForbidden ? 1 : 0);
		r.SetForbiddenCooldownLocked = (byte)(p.setForbiddenCooldownLocked ? 1 : 0);
		r.EyebrellaCloud = (byte)(p.eyebrellaCloud ? 1 : 0);
		r.BeetleOffense = (byte)(p.beetleOffense ? 1 : 0);
		r.BeetleDefense = (byte)(p.beetleDefense ? 1 : 0);
		r.BeetleOrbs = p.beetleOrbs;
		r.BeetleFrame = p.beetleFrame;
		for (int k = 0; k < 3; k++)
		{
			r.BeetlePos[2 * k] = p.beetlePos[k].X; r.BeetlePos[2 * k + 1] = p.beetlePos[k].Y;
			r.BeetleVel[2 * k] = p.beetleVel[k].X; r.BeetleVel[2 * k + 1] = p.beetleVel[k].Y;
		}
		r.HeldProjDrawLayer = p.heldProj != -1 ? Main.projectile[p.heldProj].drawLayer : -1;
		r.LeinforsHair = (byte)(p.leinforsHair ? 1 : 0);

		r.CLight = p.cLight; r.CMinion = p.cMinion; r.CGrapple = p.cGrapple; r.CMount = p.cMount; r.CMinecart = p.cMinecart;
		r.StatMana = p.statMana; r.StatManaMax2 = p.statManaMax2; r.VelX = p.velocity.X; r.VelY = p.velocity.Y;
		WriteRgba(r.HairDyeColor, p.hairDyeColor);
		r.ZoneShimmer = (byte)(p.ZoneShimmer ? 1 : 0); r.WaterStyle = Main.waterStyle;
		WriteRgba(r.HairColorRaw, p.hairColor);

		r.SkinVariant = p.skinVariant; r.Hair = p.hair; r.HairDye = p.hairDye; r.SkinDyePacked = p.skinDyePacked;
		r.Legs = p.legs; r.Handon = p.handon; r.Handoff = p.handoff; r.Face = p.face; r.FaceHead = p.faceHead;
		r.Front = p.front; r.Coat = p.coat;
		Item vis = p.lastVisualizedSelectedItem;
		r.VisualType = vis.type; r.VisualUseStyle = vis.useStyle; r.VisualHoldStyle = vis.holdStyle; r.VisualFishingPole = vis.fishingPole;
		r.HoldType = held.type; r.HoldFishingPole = held.fishingPole;
		r.HeldProj = p.heldProj;
		r.SittingIndex = p.sitting.sittingIndex; r.SleepingIndex = p.sleeping.sleepingIndex;
		r.MountHeightOffset = p.HeightOffsetVisual; r.MountXOffset = p.MountXOffset;
		r.SeatOffsetX = p.sitting.offsetForSeat.X; r.SeatOffsetY = p.sitting.offsetForSeat.Y;
		r.BedOffsetX = p.sleeping.visualOffsetOfBedBase.X; r.BedOffsetY = p.sleeping.visualOffsetOfBedBase.Y;
		r.PosX = p.position.X; r.PosY = p.position.Y; r.CenterX = p.Center.X; r.CenterY = p.Center.Y;
		r.ItemLocX = p.itemLocation.X; r.ItemLocY = p.itemLocation.Y;
		r.Width = p.width; r.Height = p.height;
		r.BodyFrameX = (short)p.bodyFrame.X;
		r.FrontArmEnabled = (byte)(p.compositeFrontArm.enabled ? 1 : 0); r.FrontArmStretch = (int)p.compositeFrontArm.stretch; r.FrontArmRotation = p.compositeFrontArm.rotation;
		r.BackArmEnabled = (byte)(p.compositeBackArm.enabled ? 1 : 0); r.BackArmStretch = (int)p.compositeBackArm.stretch; r.BackArmRotation = p.compositeBackArm.rotation;
		int[] copied = { p.cHead, p.cBody, p.cLegs, p.cHandOn, p.cHandOff, p.cBack, p.cFront, p.cShoe, p.cWaist, p.cShield, p.cNeck, p.cFace, p.cBalloon, p.cWings, p.cCarpet, p.cBackpack, p.cTail, p.cBeard, p.cCoat, p.cFaceHead, p.cFaceFlower, p.cFaceMask, p.cBalloonFront, p.cLeinShampoo, p.cFlameWaker, p.cPortableStool, p.cFloatingTube, p.cUnicornHorn, p.cAngelHalo };
		for (int k = 0; k < copied.Length; k++) r.Copied[k] = copied[k];
		for (int k = 0; k < 20; k++) r.Armor[k] = p.armor[k].type;
		for (int k = 0; k < 10; k++) r.Dye[k] = p.dye[k].type;
		for (int k = 0; k < 5; k++) { r.MiscEquips[k] = p.miscEquips[k].type; r.MiscDyes[k] = p.miscDyes[k].type; }
		WriteRgba(r.HairColor, GetHairColorUnlit(p));
		WriteRgba(r.EyeColor, p.eyeColor); WriteRgba(r.SkinColor, p.skinColor);
		WriteRgba(r.PantsColor, p.pantsColor); WriteRgba(r.ShoeColor, p.shoeColor);
		r.ImmuneAlpha = p.immuneAlpha; r.ShimmerTransparency = p.shimmerTransparency;
		uint df = 0;
		if (p.wearsRobe) df |= 1u << 0;
		if (p.Male) df |= 1u << 1;
		if (Terraria.GameContent.Golf.GolfHelper.IsPlayerHoldingClub(p)) df |= 1u << 2;
		if (p.immune) df |= 1u << 3;
		if (p.isFullbright) df |= 1u << 4;
		if (p.isHatRackDoll) df |= 1u << 5;
		if (p.ShouldNotDraw) df |= 1u << 6;
		r.DrawFlags = df;

		r.LegFrame[0] = (short)p.legFrame.X; r.LegFrame[1] = (short)p.legFrame.Y; r.LegFrame[2] = (short)p.legFrame.Width; r.LegFrame[3] = (short)p.legFrame.Height;
		r.BodyPositionX = p.bodyPosition.X; r.BodyPositionY = p.bodyPosition.Y;
		r.LegPositionX = p.legPosition.X; r.LegPositionY = p.legPosition.Y;
		r.BodyRotation = p.bodyRotation; r.LegRotation = p.legRotation;
		r.Invis = (byte)(p.invis ? 1 : 0); r.HasFloatingTube = (byte)(p.hasFloatingTube ? 1 : 0); r.Dead = (byte)(p.dead ? 1 : 0);
		r.DrawingFootball = (byte)(p.drawingFootball ? 1 : 0); r.Shoe = p.shoe; r.BalloonFront = p.balloonFront;

		r.HeadPositionX = p.headPosition.X; r.HeadPositionY = p.headPosition.Y; r.HeadRotation = p.headRotation;
		r.EyeFrame = p.eyeHelper.EyeFrameToShow; r.YoraizDarkness = (byte)(p.yoraiz0rDarkness ? 1 : 0);

		Item e0 = p.GetEffectiveArmor(0); Item e10 = p.GetEffectiveArmor(10);
		r.EffHeadType0 = e0 != null ? e0.type : 0; r.EffHeadStack0 = e0 != null ? e0.stack : 0;
		r.EffHeadType10 = e10 != null ? e10.type : 0; r.EffHeadStack10 = e10 != null ? e10.stack : 0;
		r.BabyBird = (byte)(p.babyBird ? 1 : 0); r.RabbitOrderFrame = p.rabbitOrderFrame.DisplayFrame;
		r.MountFrame = p.mount.Active ? p.mount.Frame : 0; r.DisplayDoll = (byte)(p.isDisplayDollOrInanimate ? 1 : 0);

		r.StatLife = p.statLife; r.StatLifeMax = p.statLifeMax2; r.TownNpcs = p.townNPCs;
		r.Wet = (byte)(p.wet ? 1 : 0); r.ZoneCorrupt = (byte)(p.ZoneCorrupt ? 1 : 0); r.ZoneCrimson = (byte)(p.ZoneCrimson ? 1 : 0); r.ZoneGraveyard = (byte)(p.ZoneGraveyard ? 1 : 0);
		r.AnyDanger = (byte)(Terraria.NPC.AnyDanger() ? 1 : 0);
		r.LanternUp = (byte)(Terraria.GameContent.Events.LanternNight.LanternsUp ? 1 : 0); r.PartyUp = (byte)(Terraria.GameContent.Events.BirthdayParty.PartyIsUp ? 1 : 0);
		for (int fi = 0; fi < 7; fi++) { r.ItemFlamePos[2 * fi] = p.itemFlamePos[fi].X; r.ItemFlamePos[2 * fi + 1] = p.itemFlamePos[fi].Y; }

		r.FaceMask = p.faceMask; r.FaceFlower = p.faceFlower; r.Neck = p.neck;
		r.HasUnicornHorn = (byte)(p.hasUnicornHorn ? 1 : 0); r.HasAngelHalo = (byte)(p.hasAngelHalo ? 1 : 0);

		r.AdvShadowCount = p.availableAdvancedShadowsCount;
		for (int k = 0; k < 31 && k < p.availableAdvancedShadowsCount; k++) { var sh = p.GetAdvancedShadow(k); r.AdvShadowPos[2 * k] = sh.Position.X; r.AdvShadowPos[2 * k + 1] = sh.Position.Y; }
		r.CHead = p.cHead; r.CFace = p.cFace; r.CFaceHead = p.cFaceHead; r.CFaceMask = p.cFaceMask; r.CFaceFlower = p.cFaceFlower;
		r.CNeck = p.cNeck; r.CUnicornHorn = p.cUnicornHorn; r.CAngelHalo = p.cAngelHalo;
		r.Wings = p.wings; r.WingFrame = p.wingFrame; r.Balloon = p.balloon; r.Backpack = p.backpack; r.Tail = p.tail;
		r.Grappling0 = p.grappling[0]; r.WingsAlwaysAnimated = (byte)(p.ShouldDrawWingsThatAreAlwaysAnimated() ? 1 : 0);
		r.Owned902 = p.ownedProjectileCounts[902]; r.MountActive = (byte)(p.mount.Active ? 1 : 0); r.TurtleArmor = (byte)(p.turtleArmor ? 1 : 0); r.Back = p.back; r.Shield = p.shield; r.ShieldRaised = (byte)(p.shieldRaised ? 1 : 0); r.ShieldParryTimeLeft = p.shieldParryTimeLeft; r.SolarShields = p.solarShields; r.SolarShieldPos0X = p.solarShieldPos[0].X; r.SolarShieldPos0Y = p.solarShieldPos[0].Y; r.MountCart = (byte)(p.mount.Cart ? 1 : 0); r.Waist = p.waist; r.Frozen = (byte)(p.frozen ? 1 : 0); r.Pulley = (byte)(p.pulley ? 1 : 0); r.ItemRotation = p.itemRotation; var hi = vis; /* version 26: the visual item (PlayerDrawSet.heldItem), not inventory[selectedItem] */ r.HeldNoUseGraphic = (byte)(vis.noUseGraphic ? 1 : 0); r.HeldNoWet = (byte)(vis.noWet ? 1 : 0); r.HeldClaw = (byte)(vis.type == 1827 ? 1 : 0); /* Item.claw: only 1827 (Main.cs 6940) */ r.HeldScale = p.GetAdjustedItemScale(vis); r.HeldAlpha = vis.alpha;
		r.ItemColorR = 255; r.ItemColorG = 255; r.ItemColorB = 255; r.ItemColorA = 255;

		{
			int hdt = vis.type;
			if (p.UsingBiomeTorches)
			{
				if (hdt == 8) hdt = p.BiomeTorchHoldStyle(hdt);
				else if (hdt == 966) hdt = p.BiomeCampfireHoldStyle(hdt);
			}
			r.HeldDrawType = hdt;
			r.HeldGlowMask = vis.glowMask;
			r.HeldColorR = vis.color.R; r.HeldColorG = vis.color.G; r.HeldColorB = vis.color.B; r.HeldColorA = vis.color.A;
			r.HeldShoot = vis.shoot;
			uint hb = 0;
			if (p.JustDroppedAnItem || !p.IsAllowedToHoldItems) hb |= 1u << 0;
			if (p.CanVisuallyHoldItem(vis)) hb |= 1u << 1;
			if (p.happyFunTorchTime && p.inventory[p.selectedItem].createTile == 4 && p.itemAnimation == 0) hb |= 1u << 2;
			if (vis.flame) hb |= 1u << 3;
			if (vis.ranged) hb |= 1u << 4;
			if (p.shroomiteStealth) hb |= 1u << 5;
			if (p.setVortex) hb |= 1u << 6;
			r.HeldBits = hb;
			r.HeldEssScale = Main.essScale; r.HeldDiscoR = Main.DiscoR; r.HeldDiscoG = Main.DiscoG; r.HeldDiscoB = Main.DiscoB; r.HeldGFade = Main.gFade;
			r.CarpetFrame = p.carpetFrame; r.StoolDye = p.cPortableStool; r.StoolInUse = (byte)(p.portableStoolInfo.IsInUse ? 1 : 0);
			r.PulleyDir = p.pulleyDir; r.PulleyFrame = p.pulleyFrame; r.Webbed = (byte)(p.webbed ? 1 : 0); r.Shimmering = (byte)(p.shimmering ? 1 : 0);

			MountInternals(p, r);
		}

		r.SelectedHotbar = p.selectedItemState.Hotbar;
		r.SelectedOverridden = (byte)(p.selectedItemState.HasActiveOverride ? 1 : 0);
		r.PotionDelay = p.potionDelay; r.PotionDelayTime = p.potionDelayTime; r.ManaPotionDelay = p.manaPotionDelay;
		r.CurrentLoadoutIndex = p.CurrentLoadoutIndex;
		r.OwnedCounts[2] = (short)p.ownedProjectileCounts[1098]; r.OwnedCounts[3] = (short)p.ownedProjectileCounts[1123];
		for (int k = 0; k < 10; k++) r.HideVisibleAccessory[k] = (byte)(p.hideVisibleAccessory[k] ? 1 : 0);

		r.Channel = (byte)(p.channel ? 1 : 0);

		for (int k = 0; k < 5; k++) if (p.hideMisc[k]) r.HideMisc |= (byte)(1 << k);

		r.SuperCart = (byte)((p.unlockedSuperCart ? 1 : 0) | (p.enabledSuperCart ? 2 : 0));
		bool owner = ItemOwnerSlot() == i;
		r.AnyToSpectate = (byte)(owner && p.AnyoneToSpectate() ? 1 : 0);
		for (int k = 0; k < 10; k++) r.HotbarCount[k] = owner ? HotbarCountOf(p, p.inventory, k) : 0;
		return r;
	}

	private static ulong EventFlags()
	{
		ulong b = 0;
		if (Main.expertMode) b |= 1UL << 0;
		if (Main.bloodMoon) b |= 1UL << 1;
		if (Main.eclipse) b |= 1UL << 2;
		if (Main.hardMode) b |= 1UL << 3;
		if (Main.pumpkinMoon) b |= 1UL << 4;
		if (Main.snowMoon) b |= 1UL << 5;
		if (WorldGen.crimson) b |= 1UL << 6;
		if (WorldGen.spawnMeteor) b |= 1UL << 7;
		if (BirthdayParty.PartyIsUp) b |= 1UL << 8;
		if (DD2Event.Ongoing) b |= 1UL << 9;
		if (DD2Event.DownedInvasionAnyDifficulty) b |= 1UL << 10;
		if (NPC.downedBoss1) b |= 1UL << 11;
		if (NPC.downedBoss2) b |= 1UL << 12;
		if (NPC.downedBoss3) b |= 1UL << 13;
		if (NPC.downedQueenBee) b |= 1UL << 14;
		if (NPC.downedMechBossAny) b |= 1UL << 15;
		if (NPC.downedMechBoss1) b |= 1UL << 16;
		if (NPC.downedMechBoss2) b |= 1UL << 17;
		if (NPC.downedMechBoss3) b |= 1UL << 18;
		if (NPC.downedPlantBoss) b |= 1UL << 19;
		if (NPC.downedGolemBoss) b |= 1UL << 20;
		if (NPC.downedAncientCultist) b |= 1UL << 21;
		if (NPC.downedMoonlord) b |= 1UL << 22;
		if (NPC.downedGoblins) b |= 1UL << 23;
		if (NPC.downedFrost) b |= 1UL << 24;
		if (NPC.downedPirates) b |= 1UL << 25;
		if (NPC.downedMartians) b |= 1UL << 26;
		if (NPC.downedHalloweenKing) b |= 1UL << 27;
		if (NPC.downedHalloweenTree) b |= 1UL << 28;
		if (NPC.downedChristmasIceQueen) b |= 1UL << 29;
		if (NPC.downedChristmasSantank) b |= 1UL << 30;
		if (NPC.downedChristmasTree) b |= 1UL << 31;
		if (NPC.downedEmpressOfLight) b |= 1UL << 32;
		if (NPC.downedQueenSlime) b |= 1UL << 33;
		if (NPC.downedDeerclops) b |= 1UL << 34;

		if (Main.getGoodWorld) b |= 1UL << 35;
		if (NPC.IsMechQueenUp) b |= 1UL << 36;

		if (Main.masterMode) b |= 1UL << 37;
		return b;
	}

	private static EntitySnap PlayerRow(int i)
	{
		Player p = Main.player[i];
		var r = Base(SnapPlayer, p, 0);
		r.SpriteDirection = (sbyte)p.direction;
		r.Rotation = p.fullRotation;
		r.Frame = p.bodyFrame.Y;
		r.Scale = 1f;
		r.Life = p.statLife;
		r.Status = PlayerStatus(p);
		r.HeldType = p.inventory[p.selectedItem].type;
		r.LifeMax = p.statLifeMax2;
		return r;
	}

	private static EntitySnap NpcRow(int i, bool before, float[] emote, float[] frame)
	{
		NPC n = Main.npc[i];
		int like = ModHooks.NpcLikeKind(n.netID);
		var r = Base(SnapNpc, n, like);
		// A mod's NPC goes as the one it is like, with its own number here.
		r.VisualIndex = (short)(like == n.netID ? 0 : n.netID);
		r.SpriteDirection = (sbyte)n.spriteDirection;
		r.Rotation = n.rotation;
		r.Frame = n.frame.Y;
		for (int k = 0; k < 4; k++) r.Ai[k] = n.ai[k];
		r.Alpha = n.alpha;
		r.Scale = n.scale;
		r.Life = n.life;
		r.FrameX = n.frame.X;
		r.FrameWidth = n.frame.Width;
		r.FrameHeight = n.frame.Height;
		r.FrameCounter = n.frameCounter;
		for (int k = 0; k < 4; k++) r.LocalAi[k] = n.localAI[k];
		r.GfxOffY = n.gfxOffY;
		r.Hide = (byte)(n.hide ? 1 : 0);
		r.Tint[0] = n.color.R; r.Tint[1] = n.color.G; r.Tint[2] = n.color.B; r.Tint[3] = n.color.A;
		r.AiAction = n.aiAction;
		r.AiStyle = n.aiStyle;
		r.Status = NpcStatus(n) | (before ? 1u << 12 : 0u);
		for (int k = 0; k < 4; k++) r.EmotePre[k] = emote[k];
		for (int k = 0; k < 4; k++) r.LocalAiPre[k] = frame[k];
		r.LifeMax = n.lifeMax;
		r.TownVariant = n.townNpcVariationIndex;
		r.AltTexture = n.altTexture;
		r.DontTakeDamageFromHostiles = DontTakeDamageFromHostilesOf(n);

		r.ShowLife = (byte)(n.ShowLife ? 1 : 0);
		r.NameOver = n.nameOver;
		r.NetOffsetX = n.netOffset.X; r.NetOffsetY = n.netOffset.Y;
		r.RealLife = n.realLife;
		r.ShimmerTransparency = n.shimmerTransparency;
		r.Homeless = (byte)(n.homeless ? 1 : 0);
		r.ShowIndicator = (byte)(n.nextDialogue != null && n.nextDialogue.ShowIndicator ? 1 : 0);
		PackUtf16(n.GivenName, 32, out r.GivenNameLen, r.GivenName);

		r.Rarity = n.rarity;
		r.NpcDamage = n.damage;
		r.NpcFlags = (byte)((n.friendly ? SnapNpcFlagFriendly : 0) | (n.dontCountMe ? SnapNpcFlagDontCountMe : 0));
		return r;
	}

	private static EntitySnap ProjectileRow(int i)
	{
		Projectile j = Main.projectile[i];
		var r = Base(SnapProjectile, j, j.type);
		r.SpriteDirection = (sbyte)j.spriteDirection;
		r.Rotation = j.rotation;
		r.Frame = j.frame;
		for (int k = 0; k < 3; k++) r.Ai[k] = j.ai[k];
		r.Alpha = j.alpha;
		r.Scale = j.scale;
		r.Life = j.timeLeft;
		r.FrameCounter = j.frameCounter;
		for (int k = 0; k < 3; k++) r.LocalAi[k] = j.localAI[k];
		r.GfxOffY = j.gfxOffY;
		r.Hide = (byte)(j.hide ? 1 : 0);

		r.AiStyle = j.aiStyle;
		uint b = 0;
		if (j.bobber) b |= 1u << 16;
		if (j.ownerHitCheck) b |= 1u << 17;
		if (j.usesOwnerLight) b |= 1u << 18;
		if (j.isAPreviewDummy) b |= 1u << 19;
		if (j.isAPreviewDisplayDoll) b |= 1u << 20;
		r.Status = b;
		r.Owner = (short)j.owner;
		r.GlowMask = j.glowMask;
		r.VisualIndex = (short)j.IndexForVisuals;
		r.ExtraUpdates = (byte)j.extraUpdates;
		r.Damage = j.damage;
		return r;
	}

	private static EntitySnap ItemRow(int i)
	{
		WorldItem it = Main.item[i];
		var r = Base(SnapItem, it, it.type);
		r.Scale = 1f;
		r.Life = it.stack;
		r.Tint[0] = it.color.R; r.Tint[1] = it.color.G; r.Tint[2] = it.color.B; r.Tint[3] = it.color.A;
		return r;
	}

	private static EntitySnap Base(byte kind, Entity e, int type)
	{
		return new EntitySnap
		{
			Kind = kind, Index = e.whoAmI, Type = type,
			PrevX = e.oldPosition.X, PrevY = e.oldPosition.Y, X = e.position.X, Y = e.position.Y,
			VelocityX = e.velocity.X, VelocityY = e.velocity.Y, Width = e.width, Height = e.height,
			Direction = (sbyte)e.direction,
		};
	}

	private static uint PlayerStatus(Player p)
	{
		uint b = 0;
		if (p.ZoneSnow) b |= 1u << 0;
		if (p.ZoneHallow) b |= 1u << 1;
		if (p.ZoneCorrupt) b |= 1u << 2;
		if (p.ZoneCrimson) b |= 1u << 3;
		if (p.ZoneJungle) b |= 1u << 4;
		if (p.ZoneDesert) b |= 1u << 5;
		if (p.onFire) b |= 1u << 6;
		if (p.onFire2) b |= 1u << 7;
		if (p.poisoned) b |= 1u << 8;
		if (p.dead) b |= 1u << 10;
		return b;
	}

	private static uint NpcStatus(NPC n)
	{
		uint b = 0;
		if (n.onFire) b |= 1u << 6;
		if (n.onFire2) b |= 1u << 7;
		if (n.poisoned) b |= 1u << 8;
		if (n.boss) b |= 1u << 9;
		if (n.noGravity) b |= 1u << 13;
		if (n.wet) b |= 1u << 11;
		return b;
	}

	private static int HotbarCountOf(Player player, Item[] inv, int slot)
	{
		Item item = inv[slot];
		int num22 = -1;
		if (item.DD2Summon)
		{
			for (int i = 0; i < 58; i++) if (inv[i].type == 3822) num22 += inv[i].stack;
			if (num22 >= 0) num22++;
		}
		if (item.useAmmo > 0)
		{
			int useAmmo = item.useAmmo;
			num22 = 0;
			for (int j = 0; j < 58; j++) if (inv[j].ammo == useAmmo) num22 += inv[j].stack;
		}
		if (item.fishingPole > 0)
		{
			num22 = 0;
			for (int k = 0; k < 58; k++) if (inv[k].bait > 0) num22 += inv[k].stack;
		}
		if (item.tileWand > 0)
		{
			int tileWand = item.tileWand;
			num22 = 0;
			for (int l = 0; l < 58; l++) if (inv[l].type == tileWand) num22 += inv[l].stack;
		}
		if (player.TryGetFlexibleWandAvailableUsageCount(item, out var amount)) num22 = amount;
		else if (item.GetFlexibleTileWand() != null && item.GetFlexibleTileWand().ShowsHoverAmmoIcon) num22 = 0;
		int type = item.type;
		if ((uint)(type - 1071) <= 1u || (uint)(type - 1543) <= 1u)
		{
			Item item2 = player.FindPaintOrCoating();
			if (item2 != null) num22 = item2.stack;
		}
		if (item.type == 509 || item.type == 851 || item.type == 850 || item.type == 3612 || item.type == 3625 || item.type == 3611)
		{
			num22 = 0;
			for (int m = 0; m < 58; m++) if (inv[m].type == 530) num22 += inv[m].stack;
		}
		return num22;
	}


	private static ContainerScalars ContainerScalarsOf(Player p, Chest c)
	{
		ContainerScalars sc = new ContainerScalars();
		sc.ChestX = p.chestX;
		sc.ChestY = p.chestY;
		sc.DisableVoidBag = p.disableVoidBag;
		sc.VoidVault = (byte)(p.voidVaultInfo[0] ? 1 : 0);
		for (int k = 0; k < 59; k++) if (p.inventoryChestStack[k]) sc.ChestStack |= 1UL << k;
		if (c != null)
		{
			string nm = c.name ?? string.Empty;
			int len = Math.Min(nm.Length, 20);
			sc.NameLen = (byte)len;
			for (int k = 0; k < len; k++) sc.Name[k] = nm[k];
		}
		return sc;
	}




	private static Vector2 BossHeadCentre(NPC n)
	{
		if (ModHooks.NpcLikeKind(n.type) != 134) return n.Center + new Vector2(0f, n.gfxOffY) + n.netOffset;
		Vector2 center = n.Center;
		int count = 1;
		int next = (int)n.ai[0];
		while (count < 15 && next >= 0 && next < Main.maxNPCs && Main.npc[next].active && Main.npc[next].type >= 134 && Main.npc[next].type <= 136)
		{
			count++;
			center += Main.npc[next].Center;
			next = (int)Main.npc[next].ai[0];
		}
		return center / (float)count;
	}

	/// `HairShaderDataSet.GetColor` in full light: the dyes of `DyeInitializer.LoadLegacyHairdyes`, in the order they are bound.
	private static Color GetHairColorUnlit(Player p)
	{
		switch ((int)p.hairDye)
		{
			case 1: return HairDye1977(p, p.hairColor);
			case 2: return HairDye1978(p, p.hairColor);
			case 3: return HairDye1979(p, p.hairColor);
			case 4: return HairDye1980(p, p.hairColor);
			case 5: return HairDye1981(p, p.hairColor);
			case 6: return HairDye1982(p, p.hairColor);
			case 7: return HairDye1983(p, p.hairColor);
			case 8: return HairDye1984(p, p.hairColor);
			case 9: return HairDye1985(p, p.hairColor);
			case 10: return HairDye1986(p, p.hairColor);
			case 11: return HairDye2863(p, p.hairColor);
			default: return p.hairColor;
		}
	}

	private static Color HairDye1977(Player player, Color newColor)
	{
		newColor.R = (byte)((float)player.statLife / (float)player.statLifeMax2 * 235f + 20f);
		newColor.B = 20;
		newColor.G = 20;
		return newColor;
	}

	private static Color HairDye1978(Player player, Color newColor)
	{
		newColor.R = (byte)((1f - (float)player.statMana / (float)player.statManaMax2) * 200f + 50f);
		newColor.B = byte.MaxValue;
		newColor.G = (byte)((1f - (float)player.statMana / (float)player.statManaMax2) * 180f + 75f);
		return newColor;
	}

	private static Color HairDye1979(Player player, Color newColor)
	{
		float num = (float)(Main.worldSurface * 0.45) * 16f;
		float num2 = (float)(Main.worldSurface + Main.rockLayer) * 8f;
		float num3 = (float)(Main.rockLayer + (double)Main.maxTilesY) * 8f;
		float num4 = (float)(Main.maxTilesY - 150) * 16f;
		Vector2 center = player.Center;
		if (center.Y < num)
		{
			float num5 = center.Y / num;
			float num6 = 1f - num5;
			newColor.R = (byte)(116f * num6 + 28f * num5);
			newColor.G = (byte)(160f * num6 + 216f * num5);
			newColor.B = (byte)(249f * num6 + 94f * num5);
		}
		else if (center.Y < num2)
		{
			float num7 = num;
			float num8 = (center.Y - num7) / (num2 - num7);
			float num9 = 1f - num8;
			newColor.R = (byte)(28f * num9 + 151f * num8);
			newColor.G = (byte)(216f * num9 + 107f * num8);
			newColor.B = (byte)(94f * num9 + 75f * num8);
		}
		else if (center.Y < num3)
		{
			float num10 = num2;
			float num11 = (center.Y - num10) / (num3 - num10);
			float num12 = 1f - num11;
			newColor.R = (byte)(151f * num12 + 128f * num11);
			newColor.G = (byte)(107f * num12 + 128f * num11);
			newColor.B = (byte)(75f * num12 + 128f * num11);
		}
		else if (center.Y < num4)
		{
			float num13 = num3;
			float num14 = (center.Y - num13) / (num4 - num13);
			float num15 = 1f - num14;
			newColor.R = (byte)(128f * num15 + 255f * num14);
			newColor.G = (byte)(128f * num15 + 50f * num14);
			newColor.B = (byte)(128f * num15 + 15f * num14);
		}
		else
		{
			newColor.R = byte.MaxValue;
			newColor.G = 50;
			newColor.B = 10;
		}
		return newColor;
	}

	private static Color HairDye1980(Player player, Color newColor)
	{
		long num = 0L;
		for (int i = 0; i < 54; i++)
		{
			if (player.inventory[i].type == 71)
			{
				num += player.inventory[i].stack;
			}
			if (player.inventory[i].type == 72)
			{
				num += (long)player.inventory[i].stack * 100L;
			}
			if (player.inventory[i].type == 73)
			{
				num += (long)player.inventory[i].stack * 10000L;
			}
			if (player.inventory[i].type == 74)
			{
				num += (long)player.inventory[i].stack * 1000000L;
			}
			if (num < 0 || num > 9999999999L)
			{
				num = 9999999999L;
				break;
			}
		}
		if (num < 0 || num > 9999999999L)
		{
			num = 9999999999L;
		}
		float num2 = 50000f;
		float num3 = 500000f;
		float num4 = 2000000f;
		Color color = new Color(226, 118, 76);
		Color color2 = new Color(174, 194, 196);
		Color color3 = new Color(204, 181, 72);
		Color color4 = new Color(161, 172, 173);
		if ((float)num < num2)
		{
			float num5 = (float)num / num2;
			float num6 = 1f - num5;
			newColor.R = (byte)((float)(int)color.R * num6 + (float)(int)color2.R * num5);
			newColor.G = (byte)((float)(int)color.G * num6 + (float)(int)color2.G * num5);
			newColor.B = (byte)((float)(int)color.B * num6 + (float)(int)color2.B * num5);
		}
		else if ((float)num < num3)
		{
			float num7 = num2;
			float num8 = ((float)num - num7) / (num3 - num7);
			float num9 = 1f - num8;
			newColor.R = (byte)((float)(int)color2.R * num9 + (float)(int)color3.R * num8);
			newColor.G = (byte)((float)(int)color2.G * num9 + (float)(int)color3.G * num8);
			newColor.B = (byte)((float)(int)color2.B * num9 + (float)(int)color3.B * num8);
		}
		else if ((float)num < num4)
		{
			float num10 = num3;
			float num11 = ((float)num - num10) / (num4 - num10);
			float num12 = 1f - num11;
			newColor.R = (byte)((float)(int)color3.R * num12 + (float)(int)color4.R * num11);
			newColor.G = (byte)((float)(int)color3.G * num12 + (float)(int)color4.G * num11);
			newColor.B = (byte)((float)(int)color3.B * num12 + (float)(int)color4.B * num11);
		}
		else
		{
			newColor = color4;
		}
		return newColor;
	}

	private static Color HairDye1981(Player player, Color newColor)
	{
		Color color = new Color(1, 142, 255);
		Color color2 = new Color(255, 255, 0);
		Color color3 = new Color(211, 45, 127);
		Color color4 = new Color(67, 44, 118);
		if (Main.dayTime)
		{
			if (Main.time < 27000.0)
			{
				float num = (float)(Main.time / 27000.0);
				float num2 = 1f - num;
				newColor.R = (byte)((float)(int)color.R * num2 + (float)(int)color2.R * num);
				newColor.G = (byte)((float)(int)color.G * num2 + (float)(int)color2.G * num);
				newColor.B = (byte)((float)(int)color.B * num2 + (float)(int)color2.B * num);
			}
			else
			{
				float num3 = 27000f;
				float num4 = (float)((Main.time - (double)num3) / (54000.0 - (double)num3));
				float num5 = 1f - num4;
				newColor.R = (byte)((float)(int)color2.R * num5 + (float)(int)color3.R * num4);
				newColor.G = (byte)((float)(int)color2.G * num5 + (float)(int)color3.G * num4);
				newColor.B = (byte)((float)(int)color2.B * num5 + (float)(int)color3.B * num4);
			}
		}
		else if (Main.time < 16200.0)
		{
			float num6 = (float)(Main.time / 16200.0);
			float num7 = 1f - num6;
			newColor.R = (byte)((float)(int)color3.R * num7 + (float)(int)color4.R * num6);
			newColor.G = (byte)((float)(int)color3.G * num7 + (float)(int)color4.G * num6);
			newColor.B = (byte)((float)(int)color3.B * num7 + (float)(int)color4.B * num6);
		}
		else
		{
			float num8 = 16200f;
			float num9 = (float)((Main.time - (double)num8) / (32400.0 - (double)num8));
			float num10 = 1f - num9;
			newColor.R = (byte)((float)(int)color4.R * num10 + (float)(int)color.R * num9);
			newColor.G = (byte)((float)(int)color4.G * num10 + (float)(int)color.G * num9);
			newColor.B = (byte)((float)(int)color4.B * num10 + (float)(int)color.B * num9);
		}
		return newColor;
	}

	private static Color HairDye1982(Player player, Color newColor)
	{
		int num = ((Main.netMode != 0) ? player.team : 0);
		if (num >= 0 && num < Main.teamColor.Length)
		{
			newColor = Main.teamColor[num];
		}
		return newColor;
	}

	private static Color HairDye1983(Player player, Color newColor)
	{
		Color color = default;
		if (!player.ZoneShimmer)
		{
			color = ((Main.waterStyle == 2) ? new Color(124, 118, 242) : ((Main.waterStyle == 3) ? new Color(143, 215, 29) : ((Main.waterStyle == 4) ? new Color(78, 193, 227) : ((Main.waterStyle == 5) ? new Color(189, 231, 255) : ((Main.waterStyle == 6) ? new Color(230, 219, 100) : ((Main.waterStyle == 7) ? new Color(151, 107, 75) : ((Main.waterStyle == 8) ? new Color(128, 128, 128) : ((Main.waterStyle == 9) ? new Color(200, 0, 0) : ((Main.waterStyle == 10) ? new Color(208, 80, 80) : ((Main.waterStyle == 12) ? new Color(230, 219, 100) : ((Main.waterStyle != 13) ? new Color(28, 216, 94) : new Color(28, 216, 94))))))))))));
		}
		else
		{
			TorchID.TorchColor(23, out var R, out var G, out var B);
			color = new Color(R, G, B);
		}
		Color color2 = player.hairDyeColor;
		if (color2.A == 0)
		{
			color2 = color;
		}
		if (color2.R > color.R)
		{
			color2.R--;
		}
		if (color2.R < color.R)
		{
			color2.R++;
		}
		if (color2.G > color.G)
		{
			color2.G--;
		}
		if (color2.G < color.G)
		{
			color2.G++;
		}
		if (color2.B > color.B)
		{
			color2.B--;
		}
		if (color2.B < color.B)
		{
			color2.B++;
		}
		newColor = color2;
		return newColor;
	}

	private static Color HairDye1984(Player player, Color newColor)
	{
		newColor = new Color(244, 22, 175);
		return newColor;
	}

	private static Color HairDye1985(Player player, Color newColor)
	{
		newColor = new Color(Main.DiscoR, Main.DiscoG, Main.DiscoB);
		return newColor;
	}

	private static Color HairDye1986(Player player, Color newColor)
	{
		float num = Math.Abs(player.velocity.X) + Math.Abs(player.velocity.Y);
		float num2 = 10f;
		if (num > num2)
		{
			num = num2;
		}
		float num3 = num / num2;
		float num4 = 1f - num3;
		newColor.R = (byte)(75f * num3 + (float)(int)player.hairColor.R * num4);
		newColor.G = (byte)(255f * num3 + (float)(int)player.hairColor.G * num4);
		newColor.B = (byte)(200f * num3 + (float)(int)player.hairColor.B * num4);
		return newColor;
	}

	private static Color HairDye2863(Player player, Color newColor)
	{
		int x = (int)((double)player.position.X + (double)player.width * 0.5) / 16;
		int y = (int)(((double)player.position.Y + (double)player.height * 0.25) / 16.0);
		Color color = new Color(0, 0, 0);
		newColor.R = (byte)(color.R + newColor.R >> 1);
		newColor.G = (byte)(color.G + newColor.G >> 1);
		newColor.B = (byte)(color.B + newColor.B >> 1);
		return newColor;
	}


	private static void WriteRgba(byte* dst, Color c)
	{
		dst[0] = c.R; dst[1] = c.G; dst[2] = c.B; dst[3] = c.A;
	}

	private static byte DontTakeDamageFromHostilesOf(NPC n)
	{
		return (byte)(n.dontTakeDamageFromHostiles ? 1 : 0);
	}


	private static void Pack(Item item, ItemRecord r)
	{
		r.width = item.width;
		r.height = item.height;
		r.questItem = item.questItem ? (byte)1 : (byte)0;
		r.flame = item.flame ? (byte)1 : (byte)0;
		r.mech = item.mech ? (byte)1 : (byte)0;
		r.tileWand = item.tileWand;
		r.wornArmor = item.wornArmor ? (byte)1 : (byte)0;
		r.tooltipContext = item.tooltipContext;
		r.tooltipSlot = item.tooltipSlot;
		r.dye = item.dye;
		r.fishingPole = item.fishingPole;
		r.bait = item.bait;
		r.makeNPC = item.makeNPC;
		r.expertOnly = item.expertOnly ? (byte)1 : (byte)0;
		r.expert = item.expert ? (byte)1 : (byte)0;
		r.isAShopItem = item.isAShopItem ? (byte)1 : (byte)0;
		r.hairDye = item.hairDye;
		r.paint = item.paint;
		r.paintCoating = item.paintCoating;
		r.type = item.type;
		r.favorited = item.favorited ? (byte)1 : (byte)0;
		r.holdStyle = item.holdStyle;
		r.useStyle = item.useStyle;
		r.channel = item.channel ? (byte)1 : (byte)0;
		r.accessory = item.accessory ? (byte)1 : (byte)0;
		r.useAnimation = item.useAnimation;
		r.useTime = item.useTime;
		r.stack = item.stack;
		r.maxStack = item.maxStack;
		r.pick = item.pick;
		r.axe = item.axe;
		r.hammer = item.hammer;
		r.tileBoost = item.tileBoost;
		r.createTile = item.createTile;
		r.createWall = item.createWall;
		r.placeStyle = item.placeStyle;
		r.damage = item.damage;
		r.knockBack = item.knockBack;
		r.healLife = item.healLife;
		r.healMana = item.healMana;
		r.potion = item.potion ? (byte)1 : (byte)0;
		r.consumable = item.consumable ? (byte)1 : (byte)0;
		r.autoReuse = item.autoReuse ? (byte)1 : (byte)0;
		r.useTurn = item.useTurn ? (byte)1 : (byte)0;
		r.alpha = item.alpha;
		r.glowMask = item.glowMask;
		r.scale = item.scale;
		r.useSoundPitch = item.useSoundPitch;
		r.defense = item.defense;
		r.headSlot = item.headSlot;
		r.bodySlot = item.bodySlot;
		r.legSlot = item.legSlot;
		r.handOnSlot = item.handOnSlot;
		r.handOffSlot = item.handOffSlot;
		r.backSlot = item.backSlot;
		r.frontSlot = item.frontSlot;
		r.shoeSlot = item.shoeSlot;
		r.waistSlot = item.waistSlot;
		r.wingSlot = item.wingSlot;
		r.shieldSlot = item.shieldSlot;
		r.neckSlot = item.neckSlot;
		r.faceSlot = item.faceSlot;
		r.balloonSlot = item.balloonSlot;
		r.beardSlot = item.beardSlot;
		r.voiceSlot = item.voiceSlot;
		r.stringColor = item.stringColor;
		r.rare = item.rare;
		r.shoot = item.shoot;
		r.shootSpeed = item.shootSpeed;
		r.ammo = item.ammo;
		r.notAmmo = item.notAmmo ? (byte)1 : (byte)0;
		r.useAmmo = item.useAmmo;
		r.lifeRegen = item.lifeRegen;
		r.manaIncrease = item.manaIncrease;
		r.buyOnce = item.buyOnce ? (byte)1 : (byte)0;
		r.mana = item.mana;
		r.noUseGraphic = item.noUseGraphic ? (byte)1 : (byte)0;
		r.noMelee = item.noMelee ? (byte)1 : (byte)0;
		r.value = item.value;
		r.buy = item.buy ? (byte)1 : (byte)0;
		r.social = item.social ? (byte)1 : (byte)0;
		r.vanity = item.vanity ? (byte)1 : (byte)0;
		r.material = item.material ? (byte)1 : (byte)0;
		r.noWet = item.noWet ? (byte)1 : (byte)0;
		r.buffType = item.buffType;
		r.buffTime = item.buffTime;
		r.mountType = item.mountType;
		r.cartTrack = item.cartTrack ? (byte)1 : (byte)0;
		r.uniqueStack = item.uniqueStack ? (byte)1 : (byte)0;
		r.shopSpecialCurrency = item.shopSpecialCurrency;
		r.shootsEveryUse = item.shootsEveryUse ? (byte)1 : (byte)0;
		r.chlorophyteExtractinatorConsumable = item.chlorophyteExtractinatorConsumable ? (byte)1 : (byte)0;
		r.DD2Summon = item.DD2Summon ? (byte)1 : (byte)0;
		r.crit = item.crit;
		r.armorPenetration = item.armorPenetration;
		r.bonusTagDamage = item.bonusTagDamage;
		r.prefix = item.prefix;
		r.melee = item.melee ? (byte)1 : (byte)0;
		r.magic = item.magic ? (byte)1 : (byte)0;
		r.ranged = item.ranged ? (byte)1 : (byte)0;
		r.summon = item.summon ? (byte)1 : (byte)0;
		r.sentry = item.sentry ? (byte)1 : (byte)0;
		r.reuseDelay = item.reuseDelay;
		r.newAndShiny = item.newAndShiny ? (byte)1 : (byte)0;
		r.hasVanityEffects = item.hasVanityEffects ? (byte)1 : (byte)0;
	}
}

/// What a capture script asks of the host (tools/capture): only `TRS_LINKED_*` runs it.
public static class HostScene
{
	public static int Ax, Floor, TrackRow;

	public static Tile At(int x, int y)
	{
		Tile t = Main.tile[x, y];
		return t;
	}

	public static void Solid(int x, int y, ushort type = 38, byte slope = 0, bool half = false)
	{
		Tile t = At(x, y);
		t.ClearEverything();
		t.type = type;
		t.active(active: true);
		if (slope != 0) t.slope(slope);
		if (half) t.halfBrick(halfBrick: true);
	}

	public static void Fill(int x, int y, int liquidType)
	{
		Tile t = At(x, y);
		t.ClearEverything();
		t.liquid = byte.MaxValue;
		t.liquidType(liquidType);
	}

	public static void Build()
	{
		int width = 152;
		int x0 = Main.spawnTileX + 70;
		if (x0 + width + 50 >= Main.maxTilesX) x0 = Main.spawnTileX - 70 - width;
		Ax = x0;
		Floor = Main.spawnTileY - 40;
		int top = Floor - 60, bottom = Floor + 12;
		if (Ax < 50 || top < 50 || bottom >= Main.maxTilesY - 50) return;
		for (int x = Ax - 2; x <= Ax + width; x++)
			for (int y = top; y <= bottom; y++)
				At(x, y).ClearEverything();
		// Floor (two rows) and end walls.
		for (int x = Ax - 1; x <= Ax + width - 1; x++) { Solid(x, Floor); Solid(x, Floor + 1); }
		for (int y = Floor - 50; y < Floor; y++) { Solid(Ax - 1, y); Solid(Ax + width - 1, y); }
		// Hook ceiling over the start area (x 2..28, row floor-14).
		for (int x = Ax + 2; x <= Ax + 28; x++) Solid(x, Floor - 14);
		// Ramp: up with slopes (x 32..37, heights 1..6), plateau, down with slopes (x 43..48), half bricks on the edges.
		for (int k = 0; k < 6; k++)
		{
			int h = k + 1;
			for (int y = 1; y <= h; y++) Solid(Ax + 32 + k, Floor - y, TileID.GrayBrick, y == h ? (byte)2 : (byte)0);
		}
		for (int x = Ax + 38; x <= Ax + 42; x++) for (int y = 1; y <= 6; y++) Solid(x, Floor - y);
		for (int k = 0; k < 6; k++)
		{
			int h = 6 - k;
			for (int y = 1; y <= h; y++) Solid(Ax + 43 + k, Floor - y, TileID.GrayBrick, y == h ? (byte)1 : (byte)0);
		}
		Solid(Ax + 31, Floor - 1, TileID.GrayBrick, 0, half: true);
		Solid(Ax + 49, Floor - 1, TileID.GrayBrick, 0, half: true);
		// Plain stairs (one-tile steps, no slopes): up x 51..55, down x 56..60.
		for (int k = 0; k < 5; k++) for (int y = 1; y <= k + 1; y++) Solid(Ax + 51 + k, Floor - y);
		for (int k = 0; k < 5; k++) for (int y = 1; y <= 5 - k; y++) Solid(Ax + 56 + k, Floor - y);
		// ABI 33: a wood wall patch for the hammer phase (x 12..13, rows floor-3..floor-1).
		for (int x = Ax + 12; x <= Ax + 13; x++) for (int y = Floor - 3; y <= Floor - 1; y++) { At(x, y).wall = WallID.Wood; }
		for (int x = Ax + 11; x <= Ax + 14; x++) for (int y = Floor - 4; y <= Floor; y++) WorldGen.SquareWallFrame(x, y, true);
		// Rope column hanging from the ceiling (x 5, rows floor-13..floor-3) and a spike patch on the floor (x 61..63).
		for (int y = Floor - 13; y <= Floor - 3; y++) Solid(Ax + 5, y, TileID.Rope);
		for (int x = Ax + 61; x <= Ax + 63; x++) Solid(x, Floor - 1, TileID.Spikes);
		// Platform row (x 64..76, row floor-8).
		for (int x = Ax + 64; x <= Ax + 76; x++) Solid(x, Floor - 8, TileID.Platforms);
		// Pools: interior x px..px+11, rows floor..floor+5, bottom floor+6, side walls px-1 / px+12.
		int[] pools = { Ax + 84, Ax + 100, Ax + 116, Ax + 132 };
		for (int k = 0; k < pools.Length; k++)
		{
			int px = pools[k];
			for (int y = Floor; y <= Floor + 6; y++) { Solid(px - 1, y); Solid(px + 12, y); }
			for (int x = px - 1; x <= px + 12; x++) Solid(x, Floor + 6);
			for (int x = px; x <= px + 11; x++) for (int y = Floor; y <= Floor + 5; y++) Fill(x, y, k); // 0 water, 1 lava, 2 honey, 3 shimmer
		}
		// ABI 42 unit 47: a minecart track in the air (x 100..140, row floor-30) with a one-row rise at x 118..122, framed
		// by pristine FrameTrack, then a right booster (x 105), a pressure plate (x 112) and a left booster (x 130).
		TrackRow = Floor - 30;
		// Vanilla placement frames what it places (WorldGen.PlaceTile -> SquareTileFrame); the direct writes above do not, so frame the
		// whole rectangle once: blocks get their seams and variants, platforms and rope their sprites.
		for (int x = Ax - 2; x <= Ax + width + 2; x++) for (int y = Floor - 22; y <= Floor + 8; y++) if (WorldGen.InWorld(x, y, 2) && Main.tile[x, y] != null && Main.tile[x, y].active()) WorldGen.TileFrame(x, y, true, true);
		var track = new List<Point>();
		for (int x = Ax + 100; x <= Ax + 140; x++)
		{
			int y = x >= Ax + 118 && x <= Ax + 122 ? TrackRow - 1 : TrackRow;
			Tile t = At(x, y);
			t.ClearEverything();
			t.type = TileID.MinecartTrack;
			t.active(active: true);
			t.frameX = 0;
			t.frameY = -1;
			track.Add(new Point(x, y));
		}
		for (int k = 0; k < 2; k++) foreach (Point q in track) Minecart.FrameTrack(q.X, q.Y, pound: false);
		At(Ax + 105, TrackRow).frameX = 30;
		At(Ax + 112, TrackRow).frameX = 21;
		At(Ax + 130, TrackRow).frameX = 31;
	}

	private static List<int> Targets = new List<int>();
	private static int _hook = -1;

	/// The events of a capture script (reference/capture/CensusEvents.cs), by number; what a script prints is not here.
	public static void Run(Player p, int kind, int[] a)
	{
		switch (kind)
		{
			case 0: Build(); break;
			case 1:
			{
				int px = a[0], py = a[1];
				for (int x = px - 4; x <= px + 12; x++) for (int y = py - 4; y <= py + 8; y++)
				{
					Tile t = At(x, y); t.ClearEverything();
					bool inside = x >= px && x < px + 9 && y >= py && y < py + 5;
					if (!inside) { t.type = 1; t.active(active: true); }
				}
				for (int x = px - 5; x <= px + 13; x++) for (int y = py - 5; y <= py + 9; y++) if (WorldGen.InWorld(x, y, 2) && Main.tile[x, y].active()) WorldGen.TileFrame(x, y, true, true);
				break;
			}
			case 2:
			{
				int x = a[0], y = a[1];
				WorldGen.PlaceTile(x, y, a[2], mute: true, forced: true, -1, a[3]);
				for (int i = x - 2; i <= x + 3; i++) for (int j = y - 3; j <= y + 2; j++) if (WorldGen.InWorld(i, j, 2) && Main.tile[i, j].active()) WorldGen.TileFrame(i, j, false, true);
				break;
			}
			case 3:
				for (int x = a[0]; x <= a[1]; x++)
				{
					Tile t = Main.tile[x, a[2]];
					if (a[3] == 1) t.wire(wire: true); else if (a[3] == 2) t.wire2(wire2: true); else if (a[3] == 3) t.wire3(wire3: true); else t.wire4(wire4: true);
				}
				break;
			case 4:
			{
				int w = Item.NewItem(new EntitySource_DebugCommand(), (int)p.Center.X + a[0], (int)p.Center.Y + a[1], 0, 0, a[2], a[3]);
				Main.item[w].velocity = Vector2.Zero;
				break;
			}
			case 5: WorldGen.KillTile(a[0], a[1]); break;
			case 6: Main.chest[Chest.FindChest(a[0], a[1])].item[a[2]].SetDefaults(a[3]); Main.chest[Chest.FindChest(a[0], a[1])].item[a[2]].stack = a[4]; break;
			case 7:
			{
				int n = NPC.NewNPC(new EntitySource_DebugCommand(), a[0] * 16, a[1] * 16, 17); Main.npc[n].homeless = false; Main.npc[n].homeTileX = a[0]; Main.npc[n].homeTileY = a[1];
				WorldGen.SpawnTravelNPC();
				Main.npc[n].active = false; break;
			}
			case 8:
			{
				int hx = a[0], fy = a[1];
				for (int x = hx; x < hx + 12; x++) for (int y = fy - 7; y <= fy; y++)
				{
					bool side = x == hx || x == hx + 11;
					if (y == fy - 7 || side && !(x == hx && y > fy - 3)) WorldGen.PlaceTile(x, y, 30, mute: true, forced: true);
					else if (!side) WorldGen.PlaceWall(x, y, 4, true);
				}
				WorldGen.PlaceTile(hx, fy, 10, mute: true, forced: true); WorldGen.PlaceTile(hx + 4, fy, 14, mute: true, forced: true); WorldGen.PlaceTile(hx + 7, fy, 15, mute: true, forced: true); WorldGen.PlaceTile(hx + 5, fy - 4, 4, mute: true, forced: true);
				WorldGen.RangeFrame(hx - 1, fy - 8, hx + 12, fy + 1);
				break;
			}
			case 9: { int n = NPC.NewNPC(new EntitySource_WorldGen(), (int)p.position.X + a[1] * 16, (int)p.position.Y, a[0]); Main.npc[n].homeless = true; break; }
			case 10:
				WorldGen.PlaceObject(a[0], a[1], 597, false, 8);
				GameContent.Tile_Entities.TETeleportationPylon.Place(a[0] - 1, a[1] - 3); Main.PylonSystem.RequestImmediateUpdate();
				break;
			case 11: WorldGen.PlaceObject(a[0], a[1], a[2], false, a[3], 0, -1, a[4]); break;
			case 12: Main.time = a[0]; Main.dayTime = a[1] == 1; if (a[2] != 0) Main.checkForSpawns = a[2]; break;
			case 13:
				p.position = new Vector2(a[0], a[1]);
				p.velocity = Vector2.Zero; p.fallStart = (int)(p.position.Y / 16f); p.fallStart2 = p.fallStart;
				p.statLife = p.statLifeMax2 > 0 ? p.statLifeMax2 : p.statLifeMax; p.immune = false; p.immuneTime = 0;
				break;
			case 14: p.armor[a[0]] = new Item(); if (a[1] > 0) p.armor[a[0]].SetDefaults(a[1]); break;
			case 15:
				for (int i = 0; i < p.buffType.Length; i++) p.DelBuff(0);
				for (int i = 0; i + 1 < a.Length; i += 2) if (a[i] > 0) p.AddBuff(a[i], a[i + 1]);
				break;
			case 16: p.KillMe(PlayerDeathReason.ByOther(0), 9999.0, 0); break;
			case 17: p.respawnTimer = a[0]; break;
			case 18:
				p.inventory[a[0]] = new Item();
				if (a[1] > 0) { p.inventory[a[0]].SetDefaults(a[1]); p.inventory[a[0]].stack = a[2]; }
				if (a[0] == 0 && a[1] > 0) p.selectedItemState.Select(0);
				break;
			case 19: p.statLife = a[0]; p.statLifeMax = a[1]; p.statMana = a[2]; p.statManaMax = a[3]; break;
			case 20:
			{
				int n = NPC.NewNPC(new EntitySource_DebugCommand(), a[0] * 16 + 8, a[1] * 16, 1);
				if (n < 0 || n >= Main.maxNPCs) break;
				Main.npc[n].lifeMax = 5000; Main.npc[n].life = 5000; Main.npc[n].knockBackResist = 0f;
				Targets.Add(n);
				break;
			}
			case 21:
			{
				int n = NPC.NewNPC(new EntitySource_DebugCommand(), (int)p.Center.X + a[1], (int)p.Center.Y + a[2], a[0]);
				if (n < 0 || n >= Main.maxNPCs) break;
				Main.npc[n].lifeMax = 5000; Main.npc[n].life = 5000;
				if (a[3] > 0) { Main.npc[n].buffImmune[a[3]] = false; Main.npc[n].AddBuff(a[3], 100000); }
				Targets.Add(n);
				break;
			}
			case 22:
				p.channel = false; p.itemAnimation = 0; p.itemAnimationMax = 0; p.itemTime = 0; p.itemTimeMax = 0;
				for (int j = 0; j < Main.maxProjectiles; j++) if (Main.projectile[j].active && Main.projectile[j].owner == p.whoAmI) Main.projectile[j].Kill();
				foreach (int n in Targets) Main.npc[n].active = false;
				Targets.Clear();
				break;
			case 23: if (a[0] >= 0) p.mount.SetMount(a[0], p); else if (p.mount.Active) p.mount.Dismount(p); break;
			case 24:
			{
				int h = Projectile.NewProjectile(new EntitySource_DebugCommand(), a[0] * 16 + 8, a[1] * 16 + 8, 0f, 0f, a[2], 0, 0f, p.whoAmI);
				if (h >= 0 && h < Main.maxProjectiles) { Main.projectile[h].ai[0] = 2f; _hook = h; }
				break;
			}
			case 25:
				if (_hook >= 0 && _hook < Main.maxProjectiles && Main.projectile[_hook].active && Main.projectile[_hook].aiStyle == 7) Main.projectile[_hook].Kill();
				_hook = -1;
				break;
			case 26: GameContent.Achievements.AchievementsHelper.NotifyProgressionEvent(8); break;
		}
	}

	/// `TRS_LINKED_STRIKE`: the nearest enemy (of this type) stands beside the player and is hit.
	public static bool Strike(Player p, int type, bool pull, bool make, bool crit)
	{
		if (make && type > 0) NPC.NewNPC(new EntitySource_DebugCommand(), (int)p.Center.X + 60, (int)(p.position.Y + p.height), type);
		int best = -1; float bd = 1e9f;
		for (int i = 0; i < Main.maxNPCs; i++)
		{
			NPC n = Main.npc[i];
			if (!n.active || type > 0 && n.type != type || n.friendly || n.townNPC || n.lifeMax <= 5 && n.damage == 0) continue;
			float d = Vector2.Distance(n.Center, p.Center);
			if (d < bd) { bd = d; best = i; }
		}
		if (best < 0) return false;
		NPC b = Main.npc[best];
		if (pull) { b.position = new Vector2(p.Center.X + 60f - b.width / 2f, p.position.Y + p.height - b.height); b.velocity = Vector2.Zero; }
		b.StrikeNPC(9, 4f, b.Center.X >= p.Center.X ? 1 : -1, crit, false, p.whoAmI);
		return true;
	}
}
