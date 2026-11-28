using System;
using Terraria.DataStructures;
using Terraria.Enums;
using Terraria.GameContent;
using Terraria.GameContent.Achievements;
using Terraria.GameContent.Tile_Entities;
using Terraria.GameInput;
using Terraria.ID;
using Terraria.ObjectData;

namespace Terraria.PortDiag;

// ABI 33 unit 21 `place_tiles` (plans/58, plans/player-itemcheck-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u21_place_tiles.rs. Presentation and service ids 221000..=221999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
// The id table (arguments and answers) is in the Rust module comment. Tile-grid operations (PlaceTile, ReplaceTile,
// SlopeTile, PlaceActuator, the frameX writes, IsTileReplaceable, WouldTileReplacementWork, PokeLogicGate) are services
// here until the tile-grid module has them natively (plan 58 decision 1).
internal static unsafe partial class PlayerBridge
{
	private const int U21PresReplaceFail = 221000, U21PresPlantedAcorn = 221001;
	private const int U21Misc = 221100, U21TileFacts = 221101, U21LiquidPlacement = 221102, U21CustomPlace = 221103, U21CanPlace = 221104,
		U21ObjectPlace = 221105, U21PostPlacementHook = 221106, U21SendObjectPlacement = 221107, U21PlaceTile = 221108, U21CanCutTile = 221109,
		U21FlexibleWand = 221110, U21CritterAnchorStyle = 221111, U21PreviewReset = 221112, U21HitReplaceObject = 221113,
		U21HitReplaceAddDamage = 221114, U21IsTileReplaceable = 221115, U21ReplaceTile = 221116, U21WaterPlacement = 221117,
		U21DropItem = 221118, U21WouldReplacementWork = 221119, U21SlopeTile = 221120, U21PokeLogicGate = 221121, U21FlowerStyle = 221122,
		U21SetFrameX = 221123, U21PlaceActuator = 221124, U21BlockMouse = 221125, U21TorchGodCandidate = 221126;

	static partial void PresentationUnit21(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case U21PresReplaceFail:
			{
				// PlaceThing_TryReplacingTiles (40263-40269): the hit did not break the tile.
				int x = c.Ints[1], y = c.Ints[2];
				Tile tile = Main.tile[x, y];
				int num3 = WorldGen.KillTile_GetTileDustAmount(fail: true, tile);
				for (int i = 0; i < num3; i++) WorldGen.KillTile_MakeTileDust(x, y, tile);
				WorldGen.KillTile_PlaySounds(x, y, fail: true, tile);
				handled = true;
				return;
			}
			case U21PresPlantedAcorn:
				AchievementsHelper.PlantedAcorn();
				handled = true;
				return;
		}
	}

	private static TileObject U21Data(ref NativeNpcCommand c) => new TileObject
	{
		xCoord = c.Ints[1], yCoord = c.Ints[2], type = c.Ints[3], style = c.Ints[4], alternate = c.Ints[5], random = c.Ints[6]
	};

	private static int U21Facts(int t)
	{
		if (t < 0) return 0;
		int bits = 0;
		if (Main.tileCut[t]) bits |= 1 << 0;
		if (TileID.Sets.BreakableWhenPlacing[t]) bits |= 1 << 1;
		if (Main.tileMoss[t]) bits |= 1 << 2;
		if (Main.tileSolid[t]) bits |= 1 << 3;
		if (TileID.Sets.Platforms[t]) bits |= 1 << 4;
		if (TileID.Sets.DoesntPlaceWithTileReplacement[t]) bits |= 1 << 5;
		if (TileID.Sets.DoesntGetReplacedWithTileReplacement[t]) bits |= 1 << 6;
		if (Main.tileFrameImportant[t]) bits |= 1 << 7;
		if (TileID.Sets.Torches[t]) bits |= 1 << 8;
		if (TileID.Sets.Campfires[t]) bits |= 1 << 9;
		if (TileID.Sets.BasicChest[t]) bits |= 1 << 10;
		if (TileID.Sets.BasicDresser[t]) bits |= 1 << 11;
		if (TileID.Sets.BasicChestFake[t]) bits |= 1 << 12;
		if (Main.tileRope[t]) bits |= 1 << 13;
		if (TileID.Sets.IgnoresTileReplacementDropCheckWhenBeingPlaced[t]) bits |= 1 << 14;
		if (TileID.Sets.Falling[t]) bits |= 1 << 15;
		if (TileID.Sets.IsADripTile[t]) bits |= 1 << 16;
		if (TileID.Sets.NotReallySolid[t]) bits |= 1 << 17;
		if (TileID.Sets.IsAContainer[t]) bits |= 1 << 18;
		if (Main.tileContainer[t]) bits |= 1 << 19;
		return bits;
	}

	static partial void ServiceUnit21(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		int a1 = c.Ints[1], a2 = c.Ints[2], a3 = c.Ints[3], a4 = c.Ints[4], a5 = c.Ints[5];
		switch (c.Ints[0])
		{
			case U21Misc:
			{
				int bits = 0;
				if (p.ZoneShimmer) bits |= 1 << 0;
				if (p.ZoneDungeon) bits |= 1 << 1;
				if (p.ZoneLihzhardTemple) bits |= 1 << 2;
				if (p.ZoneGlowshroom) bits |= 1 << 3;
				if (p.ZoneHallow) bits |= 1 << 4;
				if (p.ZoneCorrupt) bits |= 1 << 5;
				if (p.ZoneCrimson) bits |= 1 << 6;
				if (p.ZoneSnow) bits |= 1 << 7;
				if (p.ZoneJungle) bits |= 1 << 8;
				if (p.ZoneDesert) bits |= 1 << 9;
				if (p.ZoneUndergroundDesert) bits |= 1 << 10;
				if (SmartCursorHelper.TileTargetDesired()) bits |= 1 << 11;
				if (Main.SmartCursorIsUsed) bits |= 1 << 12;
				if (PlayerInput.UsingGamepad) bits |= 1 << 13;
				result->IntValue = bits;
				handled = true;
				return;
			}
			case U21TileFacts:
				for (int k = 0; k < 7; k++)
				{
					int t = c.Ints[k + 1];
					if (t >= TileID.Count) return; // C# would throw: a native failure
					result->Ints[k] = U21Facts(t);
				}
				handled = true;
				return;
			case U21LiquidPlacement:
				SetBool(result, TileObjectData.CheckLiquidPlacement(a1, a2, Main.tile[Player.tileTargetX, Player.tileTargetY]));
				handled = true;
				return;
			case U21CustomPlace:
				SetBool(result, TileObjectData.CustomPlace(a1, a2));
				handled = true;
				return;
			case U21CanPlace:
			{
				int? forced = (c.Ints[6] & 2) != 0 ? c.Ints[7] : null;
				bool ok = TileObject.CanPlace(a1, a2, (ushort)a3, a4, a5, out TileObject data, onlyCheck: (c.Ints[6] & 1) != 0, forced);
				SetBool(result, ok);
				result->Ints[0] = data.xCoord; result->Ints[1] = data.yCoord; result->Ints[2] = data.type;
				result->Ints[3] = data.style; result->Ints[4] = data.alternate; result->Ints[5] = data.random;
				handled = true;
				return;
			}
			case U21ObjectPlace:
				SetBool(result, TileObject.Place(U21Data(ref c)));
				handled = true;
				return;
			case U21PostPlacementHook:
			{
				TileObject data = U21Data(ref c);
				TileObjectData.CallPostPlacementPlayerHook(Player.tileTargetX, Player.tileTargetY, (int)c.Floats[0], c.Ints[7], p.direction, data.alternate, data);
				handled = true;
				return;
			}
			case U21SendObjectPlacement:
				NetMessage.SendObjectPlacement(-1, Player.tileTargetX, Player.tileTargetY, a3, a4, a5, c.Ints[6], p.direction);
				handled = true;
				return;
			case U21PlaceTile:
				SetBool(result, WorldGen.PlaceTile(a1, a2, a3, mute: false, forced: false, a4, a5));
				handled = true;
				return;
			case U21CanCutTile:
				SetBool(result, WorldGen.CanCutTile(a1, a2, TileCuttingContext.TilePlacement));
				handled = true;
				return;
			case U21FlexibleWand:
			{
				Item item = ItemAtRow(p, a1, _depth - 1);
				FlexibleTileWand wand = item?.GetFlexibleTileWand();
				bool found = false;
				if (wand != null && (a4 == 0 || wand.ConsumesAmmoItem) && wand.TryGetPlacementOption(p, a2, a3, out var option, out var itemToConsume))
				{
					found = true;
					result->Ints[0] = option.TileIdToPlace;
					result->Ints[1] = option.TileStyleToPlace;
					result->Ints[2] = itemToConsume == null ? -1 : Array.IndexOf(p.inventory, itemToConsume);
				}
				SetBool(result, found);
				handled = true;
				return;
			}
			case U21CritterAnchorStyle:
				result->IntValue = TECritterAnchor.GetLeashedCritterPrototype(a1).anchorStyle;
				handled = true;
				return;
			case U21PreviewReset:
				TileObject.objectPreview.Reset();
				handled = true;
				return;
			case U21HitReplaceObject:
				result->IntValue = p.hitReplace.HitObject(a1, a2, a3);
				handled = true;
				return;
			case U21HitReplaceAddDamage:
				result->IntValue = p.hitReplace.AddDamage(a1, a2);
				handled = true;
				return;
			case U21IsTileReplaceable:
				SetBool(result, WorldGen.IsTileReplaceable(a1, a2));
				handled = true;
				return;
			case U21ReplaceTile:
				SetBool(result, WorldGen.ReplaceTile(a1, a2, (ushort)a3, a4));
				handled = true;
				return;
			case U21WaterPlacement:
			{
				TileObjectData data = TileObjectData.GetTileData(a1, a2);
				result->IntValue = data == null ? 0 : data.WaterPlacement == LiquidPlacement.Allowed ? 1 : 2;
				handled = true;
				return;
			}
			case U21DropItem:
				WorldGen.KillTile_GetItemDrops(a1, a2, Main.tile[a1, a2], out int dropItem, out _, out _, out _, out _);
				result->IntValue = dropItem;
				handled = true;
				return;
			case U21WouldReplacementWork:
				SetBool(result, WorldGen.WouldTileReplacementWork((ushort)a1, a2, a3));
				handled = true;
				return;
			case U21SlopeTile:
				SetBool(result, WorldGen.SlopeTile(a1, a2, a3, a4 != 0, a5 != 0));
				handled = true;
				return;
			case U21PokeLogicGate:
				Wiring.PokeLogicGate(a1, a2);
				InvalidateContext(); NpcBridge.InvalidateContext();
				handled = true;
				return;
			case U21FlowerStyle:
			{
				FlowerPacketInfo info = ItemID.Sets.flowerPacketInfo[a1];
				if (info == null) return;
				result->IntValue = info.stylesOnPurity.Count;
				if (a2 >= 0)
				{
					if (a2 >= info.stylesOnPurity.Count) return;
					result->Ints[0] = info.stylesOnPurity[a2];
				}
				handled = true;
				return;
			}
			case U21SetFrameX:
				if (a3 == 0) Main.tile[a1, a2].frameX = (short)a4;
				else Main.tile[a1, a2].frameX += (short)a4;
				handled = true;
				return;
			case U21PlaceActuator:
				SetBool(result, WorldGen.PlaceActuator(a1, a2));
				handled = true;
				return;
			case U21BlockMouse:
				Main.blockMouse = true;
				handled = true;
				return;
			case U21TorchGodCandidate:
				SetBool(result, !(p.ZoneDungeon ^ Main.wallDungeon[a1]) && TorchID.Sets.IsABiomeTorch[a2]);
				handled = true;
				return;
		}
	}
}
