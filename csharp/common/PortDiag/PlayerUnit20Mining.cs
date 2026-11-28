using System.Reflection;
using System.Runtime.InteropServices;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.Tile_Entities;
using Terraria.ID;

namespace Terraria.PortDiag;

// ABI 33 unit 20 `mining` (plans/58, plans/player-itemcheck-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u20_mining.rs. Presentation and service ids 220000..=220999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
//
//   220000 service       facts: i1..i7 tile types (-1 none) -> Ints[k] = tile-type bits of i(k+1) (TF_* in u20_mining.rs),
//                        IntValue = world bits (WF_*); installs the grid's solid/platform/no-attach and wallHouse rules
//   220001 service       hitTile.HitObject(i1, i2, i3) -> IntValue
//   220002 service       hitTile.AddDamage(i1, i2, i3 updateAmount) -> IntValue
//   220003 service       hitTile.Prune()
//   220004 service       hitTile.Clear(i1)
//   220005 service       hitTile.UpdatePosition(i1, i2, i3)
//   220006 service       ClearMiningCacheAt's body at (i1, i2): hitReplace / hitTile.TryClearingAndPruning(x, y, 1)
//   220007 service       WorldGen.CanKillTile(i1, i2) -> bool
//   220008 service       WorldGen.KillWall(i1, i2, fail i3)
//   220009 service       WorldGen.PoundTile(i1, i2)
//   220010 service       WorldGen.SlopeTile(i1, i2, i3)
//   220011 service       WorldGen.CanPoundTile(i1, i2) -> bool
//   220012 service       Minecart.FrameTrack(i1, i2, pound: true) -> bool
//   220013 service       TEDisplayDoll.TryChangePose(i1, i2)
//   220014 service       Main.tile[i1, i2].frameX = (short)i3
//   220015 service       Main.tile[i1, i2].slope((byte)i3)
//   220016 service       WorldGen.PlaceTile(i1, i2, i3, mute i4, forced i5, plr i6, style i7) -> bool
//   220017 service       TryReplantingTree() (private; reflection)
//   220018 service       IntentionGuesser.Track(p, i1, i2, (GuessedPlayerIntention)i3)
//   220019 service       IntentionGuesser.AllowTracking()
//   220020 service       Projectile.Kill() of every Main.projectile with owner == whoAmI and type == i1
//   220021 service       NPC.npcsFoundForCheckActive[i1] || [i2] || [i3] (-1 none) -> bool
//   220500 presentation  LucyAxeMessage: i1 = 0 Create(i2, (f0, f1), (f2, f3)), 1 TryCreatingMessageWithCooldown(.., i3)
//   220501 presentation  Main.ItemIconCacheUpdate(i1)
//   220502 presentation  AchievementsHelper.CurrentlyMining = i1 != 0
//   220503 presentation  AchievementsHelper.HandleMining()
//   220504 presentation  Main.blockMouse = true
internal static unsafe partial class PlayerBridge
{
	private const int U20Facts = 220000, U20HitObject = 220001, U20AddDamage = 220002, U20Prune = 220003, U20Clear = 220004, U20UpdatePosition = 220005;
	private const int U20ClearMiningCache = 220006, U20CanKillTile = 220007, U20KillWall = 220008, U20PoundTile = 220009, U20SlopeTile = 220010;
	private const int U20CanPoundTile = 220011, U20FrameTrack = 220012, U20DollChangePose = 220013, U20SetFrameX = 220014, U20SetSlope = 220015;
	private const int U20PlaceTile = 220016, U20ReplantTree = 220017, U20IntentionTrack = 220018, U20IntentionAllow = 220019;
	private const int U20KillOwnedProjectiles = 220020, U20NpcsFound = 220021;
	private const int U20LucyAxe = 220500, U20ItemIconCache = 220501, U20CurrentlyMining = 220502, U20HandleMining = 220503, U20BlockMouse = 220504;

	[DllImport("terraria_rs", CallingConvention = CallingConvention.Cdecl, EntryPoint = "trs_tile_grid_set_wall_house_rules")]
	private static extern int U20SetWallHouseRules(byte* rules, int len);

	private static bool _u20WallRulesReady;
	private static MethodInfo _u20ReplantTree;

	/// The grid rules native unit-20 code reads: SolidCollisionBridge's tables and Main.wallHouse.
	private static void U20EnsureRules()
	{
		SolidCollisionBridge.EnsureRules();
		if (_u20WallRulesReady) return;
		byte* packed = stackalloc byte[Main.wallHouse.Length];
		for (int i = 0; i < Main.wallHouse.Length; i++) packed[i] = Main.wallHouse[i] ? (byte)1 : (byte)0;
		if (U20SetWallHouseRules(packed, Main.wallHouse.Length) == 0) _u20WallRulesReady = true;
	}

	private static int U20TileFacts(int t)
	{
		if (t < 0 || t >= TileID.Count) return 0;
		int f = 0;
		if (Main.tileHammer[t]) f |= 1 << 0;
		if (Main.tileAxe[t]) f |= 1 << 1;
		if (Main.tileNoFail[t]) f |= 1 << 2;
		if (Main.tileDungeon[t]) f |= 1 << 3;
		if (TileID.Sets.Clouds[t]) f |= 1 << 4;
		if (Main.tileRope[t]) f |= 1 << 5;
		if (Main.tileContainer[t]) f |= 1 << 6;
		if (Main.tileMoss[t]) f |= 1 << 7;
		if (TileID.Sets.tileMossBrick[t]) f |= 1 << 8;
		if (TileID.Sets.IsATreeTrunk[t]) f |= 1 << 9;
		if (TileID.Sets.CountsAsGemTree[t]) f |= 1 << 10;
		if (TileID.Sets.CanBeDugByShovel[t]) f |= 1 << 11;
		if (TileID.Sets.Conversion.Grass[t]) f |= 1 << 12;
		if (TileID.Sets.Conversion.JungleGrass[t]) f |= 1 << 13;
		if (TileID.Sets.IsLivingFire[t]) f |= 1 << 14;
		if (Main.tileSolid[t]) f |= 1 << 15;
		if (Main.tileSolidTop[t]) f |= 1 << 16;
		if (TileID.Sets.Platforms[t]) f |= 1 << 17;
		if (Main.tileNoAttach[t]) f |= 1 << 18;
		if (TileID.Sets.IsBeam[t]) f |= 1 << 19;
		if (WorldGen.IsTreeType(t)) f |= 1 << 20;
		return f;
	}

	private static int U20WorldFacts()
	{
		int w = 0;
		if (Main.infectedSeed) w |= 1 << 0;
		if (Main.tenthAnniversaryWorld) w |= 1 << 1;
		if (NPC.downedPlantBoss) w |= 1 << 2;
		if (Main.dedServ) w |= 1 << 3;
		if (Main.GamepadDisableCursorItemIcon) w |= 1 << 4;
		return w;
	}

	static partial void PresentationUnit20(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case U20LucyAxe:
			{
				var source = (LucyAxeMessage.MessageSource)c.Ints[2];
				Vector2 position = new Vector2(c.Floats[0], c.Floats[1]), velocity = new Vector2(c.Floats[2], c.Floats[3]);
				if (c.Ints[1] == 1) LucyAxeMessage.TryCreatingMessageWithCooldown(source, position, velocity, c.Ints[3]);
				else LucyAxeMessage.Create(source, position, velocity);
				handled = true;
				return;
			}
			case U20ItemIconCache: Main.ItemIconCacheUpdate(c.Ints[1]); handled = true; return;
			case U20CurrentlyMining: AchievementsHelper.CurrentlyMining = c.Ints[1] != 0; handled = true; return;
			case U20HandleMining: AchievementsHelper.HandleMining(); handled = true; return;
			case U20BlockMouse: Main.blockMouse = true; handled = true; return;
		}
	}

	static partial void ServiceUnit20(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		int a1 = c.Ints[1], a2 = c.Ints[2], a3 = c.Ints[3];
		switch (c.Ints[0])
		{
			case U20Facts:
				U20EnsureRules();
				for (int k = 0; k < 7; k++) result->Ints[k] = U20TileFacts(c.Ints[1 + k]);
				result->IntValue = U20WorldFacts();
				handled = true;
				return;
			case U20HitObject: result->IntValue = p.hitTile.HitObject(a1, a2, a3); handled = true; return;
			case U20AddDamage: result->IntValue = p.hitTile.AddDamage(a1, a2, a3 != 0); handled = true; return;
			case U20Prune: p.hitTile.Prune(); handled = true; return;
			case U20Clear: p.hitTile.Clear(a1); handled = true; return;
			case U20UpdatePosition: p.hitTile.UpdatePosition(a1, a2, a3); handled = true; return;
			case U20ClearMiningCache:
				p.hitReplace.TryClearingAndPruning(a1, a2, 1);
				p.hitTile.TryClearingAndPruning(a1, a2, 1);
				handled = true;
				return;
			case U20CanKillTile: SetBool(result, WorldGen.CanKillTile(a1, a2)); handled = true; return;
			case U20KillWall: WorldGen.KillWall(a1, a2, a3 != 0); handled = true; return;
			case U20PoundTile: WorldGen.PoundTile(a1, a2); handled = true; return;
			case U20SlopeTile: WorldGen.SlopeTile(a1, a2, a3); handled = true; return;
			case U20CanPoundTile: SetBool(result, WorldGen.CanPoundTile(a1, a2)); handled = true; return;
			case U20FrameTrack: SetBool(result, Minecart.FrameTrack(a1, a2, pound: true)); handled = true; return;
			case U20DollChangePose: TEDisplayDoll.TryChangePose(a1, a2); handled = true; return;
			case U20SetFrameX: Main.tile[a1, a2].frameX = (short)a3; handled = true; return;
			case U20SetSlope: Main.tile[a1, a2].slope((byte)a3); handled = true; return;
			case U20PlaceTile:
				SetBool(result, WorldGen.PlaceTile(a1, a2, a3, c.Ints[4] != 0, c.Ints[5] != 0, c.Ints[6], c.Ints[7]));
				handled = true;
				return;
			case U20ReplantTree:
				_u20ReplantTree ??= typeof(Player).GetMethod("TryReplantingTree", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public, null, System.Type.EmptyTypes, null);
				if (_u20ReplantTree == null) return;
				_u20ReplantTree.Invoke(p, null);
				handled = true;
				return;
			case U20IntentionTrack: p.IntentionGuesser.Track(p, a1, a2, (GuessedPlayerIntention)a3); handled = true; return;
			case U20IntentionAllow: p.IntentionGuesser.AllowTracking(); handled = true; return;
			case U20KillOwnedProjectiles:
				for (int i = 0; i < 1000; i++)
				{
					Projectile projectile = Main.projectile[i];
					if (projectile.owner == p.whoAmI && projectile.type == a1) projectile.Kill();
				}
				InvalidateContext();
				handled = true;
				return;
			case U20NpcsFound:
			{
				bool found = false;
				for (int k = 1; k <= 3 && !found; k++)
				{
					int t = c.Ints[k];
					if (t < 0) continue;
					if (t >= NPC.npcsFoundForCheckActive.Length) return; // C# would throw: a native failure
					found = NPC.npcsFoundForCheckActive[t];
				}
				SetBool(result, found);
				handled = true;
				return;
			}
		}
	}
}
