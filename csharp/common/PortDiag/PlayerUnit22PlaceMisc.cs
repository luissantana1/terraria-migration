using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.GameContent;
using Terraria.GameInput;
using Terraria.ID;

namespace Terraria.PortDiag;

// ABI 33 unit 22 `place_misc` (plans/58, plans/player-itemcheck-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u22_place_misc.rs. Presentation and service ids 222000..=222999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
//
// Services (the WorldGen ones are tile-grid code reached from the host until the tile-grid module ports them, plan 58
// decision 1):
//   222100 tile-type facts: i1..i7 tile types (-1 unused) -> Ints[k] bits of type i(k+1): 1 valid (0 <= t < TileID.Count;
//          otherwise 0), 2 tileRope, 4 tileTable, 8 tileMoss, 16 tileAlch, 32 tileCut, 64 IsBeam, 128 BreakableWhenPlacing,
//          256 IsADripTile, 512 IsVine, 1024 Torches, 2048 IsAContainer, 4096 IsATreeTrunk
//   222101 WorldGen.PlaceWall(i1, i2, i3)
//   222102 WorldGen.NearFriendlyWall(i1, i2) && WorldGen.ReplaceWall(i1, i2, (ushort)i3) -> BoolValue
//   222103 WorldGen.SlopeTile(i1, i2)
//   222104 WorldGen.IsAlchemyPlantHarvestable(i1, i2) -> BoolValue
//   222105 WorldGen.IsHarvestableHerbWithSeed(i1, i2, i3) -> BoolValue
//   222106 WorldGen.BunnyCannonCanFire() -> BoolValue
//   222107 WorldGen.ShootFromCannon(i1, i2, i3, i4, i5, f0, i6, i7 != 0)
//   222110..222113 WorldGen.paintTile / paintCoatTile / paintWall / paintCoatWall(i1, i2, (byte)i3, broadcast: true) -> BoolValue
//   222120 WorldGen.checkXmasTreeDrop(i1, i2, i3) -> IntValue
//   222121 WorldGen.dropXmasTree(i1, i2, i3)
//   222122 WorldGen.setXmasTree(i1, i2, i3, i4)
//   222130 Chest.Lock(i1, i2) -> BoolValue
//   222140 Item.RequestNewItem(WorldGen.GetItemSource_FromTileBreak(i1, i2), new Point(i1, i2).ToWorldCoordinates(), i3, 1, 0,
//          ReserveForLocalPlayer) (long moss drop)
//   222150 ItemTrader.ChlorophyteExtractinator.TryGetTradeOption(inventory[selectedItem]) -> BoolValue; Ints[0] TakingItemStack,
//          Ints[1] GivingItemType, Ints[2] GivingItemStack
//   222151 DropItemFromExtractinator(i1, i2) (private: reflection)
//   222152 ExtractinatorUse(i1, i2) (private: reflection)
//   222160 inventory[selectedItem].GetFlexibleTileWand()?.TryGetPlacementOption(p, FlexibleWandRandomSeed, FlexibleWandCycleOffset, ..)
//          -> IntValue -1 (no wand) / 0 / 1
//   222161 IntValue bits: 1 PlayerInput.UsingGamepad, 2 Main.SmartCursorIsUsed, 4 Main.SmartCursorShowing
internal static unsafe partial class PlayerBridge
{
	private const int U22TileFacts = 222100, U22PlaceWall = 222101, U22ReplaceWall = 222102, U22SlopeTile = 222103;
	private const int U22AlchHarvestable = 222104, U22HerbWithSeed = 222105, U22BunnyCannonCanFire = 222106, U22ShootFromCannon = 222107;
	private const int U22PaintTile = 222110, U22PaintCoatTile = 222111, U22PaintWall = 222112, U22PaintCoatWall = 222113;
	private const int U22XmasCheckDrop = 222120, U22XmasDrop = 222121, U22XmasSet = 222122, U22ChestLock = 222130, U22LongMossDrop = 222140;
	private const int U22ExtractinatorTrade = 222150, U22ExtractinatorDrop = 222151, U22ExtractinatorUse = 222152;
	private const int U22FlexibleWand = 222160, U22InputFacts = 222161;
	private static MethodInfo _u22DropFromExtractinator, _u22ExtractinatorUse;

	static partial void PresentationUnit22(Player p, ref NativeNpcCommand c, ref bool handled)
	{
	}

	private static int U22TileFactBits(int t)
	{
		if (t < 0 || t >= TileID.Count) return 0;
		int b = 1;
		if (Main.tileRope[t]) b |= 2;
		if (Main.tileTable[t]) b |= 4;
		if (Main.tileMoss[t]) b |= 8;
		if (Main.tileAlch[t]) b |= 16;
		if (Main.tileCut[t]) b |= 32;
		if (TileID.Sets.IsBeam[t]) b |= 64;
		if (TileID.Sets.BreakableWhenPlacing[t]) b |= 128;
		if (TileID.Sets.IsADripTile[t]) b |= 256;
		if (TileID.Sets.IsVine[t]) b |= 512;
		if (TileID.Sets.Torches[t]) b |= 1024;
		if (TileID.Sets.IsAContainer[t]) b |= 2048;
		if (TileID.Sets.IsATreeTrunk[t]) b |= 4096;
		return b;
	}

	private static void U22Bool(NativePlayerHostResult* result, bool value)
	{
		result->BoolValue = (byte)(value ? 1 : 0);
		result->IntValue = value ? 1 : 0;
	}

	static partial void ServiceUnit22(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		int a = c.Ints[1], b = c.Ints[2], d = c.Ints[3];
		switch (c.Ints[0])
		{
			case U22TileFacts:
				for (int k = 0; k < 7; k++) result->Ints[k] = c.Ints[1 + k] >= 0 ? U22TileFactBits(c.Ints[1 + k]) : 0;
				break;
			case U22PlaceWall: WorldGen.PlaceWall(a, b, d); break;
			case U22ReplaceWall: U22Bool(result, WorldGen.NearFriendlyWall(a, b) && WorldGen.ReplaceWall(a, b, (ushort)d)); break;
			case U22SlopeTile: WorldGen.SlopeTile(a, b); break;
			case U22AlchHarvestable: U22Bool(result, WorldGen.IsAlchemyPlantHarvestable(a, b)); break;
			case U22HerbWithSeed: U22Bool(result, WorldGen.IsHarvestableHerbWithSeed(a, b, d)); break;
			case U22BunnyCannonCanFire: U22Bool(result, WorldGen.BunnyCannonCanFire()); break;
			case U22ShootFromCannon:
				WorldGen.ShootFromCannon(a, b, d, c.Ints[4], c.Ints[5], c.Floats[0], c.Ints[6], c.Ints[7] != 0);
				InvalidateContext(); NpcBridge.InvalidateContext();
				break;
			case U22PaintTile: U22Bool(result, WorldGen.paintTile(a, b, (byte)d, broadCast: true)); break;
			case U22PaintCoatTile: U22Bool(result, WorldGen.paintCoatTile(a, b, (byte)d, broadcast: true)); break;
			case U22PaintWall: U22Bool(result, WorldGen.paintWall(a, b, (byte)d, broadCast: true)); break;
			case U22PaintCoatWall: U22Bool(result, WorldGen.paintCoatWall(a, b, (byte)d, broadcast: true)); break;
			case U22XmasCheckDrop: result->IntValue = WorldGen.checkXmasTreeDrop(a, b, d); break;
			case U22XmasDrop: WorldGen.dropXmasTree(a, b, d); break;
			case U22XmasSet: WorldGen.setXmasTree(a, b, d, c.Ints[4]); break;
			case U22ChestLock: U22Bool(result, Chest.Lock(a, b)); break;
			case U22LongMossDrop:
				Item.RequestNewItem(WorldGen.GetItemSource_FromTileBreak(a, b), new Point(a, b).ToWorldCoordinates(), d, 1, 0, NewItemOwnership.ReserveForLocalPlayer);
				break;
			case U22ExtractinatorTrade:
			{
				Item item = p.inventory[p.selectedItem];
				ItemTrader trader = a == 642 ? ItemTrader.ChlorophyteExtractinator : null;
				bool found = trader != null && trader.TryGetTradeOption(item, out ItemTrader.TradeOption option) && U22TradeOut(result, option);
				U22Bool(result, found);
				break;
			}
			case U22ExtractinatorDrop:
				_u22DropFromExtractinator ??= typeof(Player).GetMethod("DropItemFromExtractinator", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
				_u22DropFromExtractinator.Invoke(p, new object[] { a, b });
				break;
			case U22ExtractinatorUse:
				_u22ExtractinatorUse ??= typeof(Player).GetMethod("ExtractinatorUse", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
				_u22ExtractinatorUse.Invoke(p, new object[] { a, b });
				break;
			case U22FlexibleWand:
			{
				FlexibleTileWand wand = p.inventory[p.selectedItem].GetFlexibleTileWand();
				result->IntValue = wand == null ? -1 : wand.TryGetPlacementOption(p, Player.FlexibleWandRandomSeed, Player.FlexibleWandCycleOffset, out _, out _) ? 1 : 0;
				break;
			}
			case U22InputFacts:
				result->IntValue = (PlayerInput.UsingGamepad ? 1 : 0) | (Main.SmartCursorIsUsed ? 2 : 0) | (Main.SmartCursorShowing ? 4 : 0);
				break;
			default:
				return; // unhandled: a native failure
		}
		handled = true;
	}

	private static bool U22TradeOut(NativePlayerHostResult* result, ItemTrader.TradeOption option)
	{
		result->Ints[0] = option.TakingItemStack;
		result->Ints[1] = option.GivingItemType;
		result->Ints[2] = option.GivingItemStack;
		return true;
	}
}
