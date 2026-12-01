// ABI 34 gate I9 decisions 1 and 2 (unit 35 `luck` torch part, unit 26 TorchGodsFlavor): CALLs 694..703. The native
// logic is rust/crates/terraria_rs/src/player/torch.rs; these CALLs read the world tiles and the zone flags, and run the tile
// writes, the projectile, the netcode and the item request. Dispatched from PlayerCalls.cs.
using System;
using System.Collections.Generic;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.DataStructures;
using Terraria.Enums;
using Terraria.GameContent;
using Terraria.ID;
using Terraria.Net;

namespace Terraria.PortDiag;

internal static unsafe partial class PlayerBridge
{
	internal const int TorchCallZoneRead = 694, TorchCallRowScan = 695, TorchCallAttackScan = 696, TorchCallCandidate = 697,
		TorchCallAttackFire = 698, TorchCallRelight = 699, TorchCallHappySend = 700, TorchCallRequestItem = 701,
		TorchCallFlavorProbe = 702, TorchCallFlavorSpawn = 703;

	// pristine Player._torchAttackPosX / Y (static, int[400]): the candidates of the last scan.
	private static readonly int[] _torchPosX = new int[400];
	private static readonly int[] _torchPosY = new int[400];

	private static bool ExecuteTorchCall(Player p, int id, ref NativeNpcCommand c, NativePlayerHostResult* result)
	{
		int a1 = c.Ints[1], a2 = c.Ints[2], a3 = c.Ints[3];
		switch (id)
		{
			case TorchCallZoneRead:
			{
				// Bits: 0 ZoneDungeon, 1 ZoneLihzhardTemple, 2 ZoneSnow, 3 ZoneDesert, 4 ZoneJungle, 5 ZoneGlowshroom, 6 ZoneCorrupt,
				// 7 ZoneCrimson, 8 ZoneHallow, 9 WorldGen.oceanDepths(Center tile) (pristine 18026-18202 reads).
				int bits = 0;
				if (p.ZoneDungeon) bits |= 1 << 0;
				if (p.ZoneLihzhardTemple) bits |= 1 << 1;
				if (p.ZoneSnow) bits |= 1 << 2;
				if (p.ZoneDesert) bits |= 1 << 3;
				if (p.ZoneJungle) bits |= 1 << 4;
				if (p.ZoneGlowshroom) bits |= 1 << 5;
				if (p.ZoneCorrupt) bits |= 1 << 6;
				if (p.ZoneCrimson) bits |= 1 << 7;
				if (p.ZoneHallow) bits |= 1 << 8;
				if (WorldGen.oceanDepths((int)p.Center.X / 16, (int)p.Center.Y / 16)) bits |= 1 << 9;
				result->Ints[0] = bits;
				return true;
			}
			case TorchCallRowScan:
			{
				// TryRecalculatingTorchLuck's row (pristine 17874-17893): the torch tiles of row a1 between a2 and a3.
				int count = 0, mask = 0, dry = 0;
				bool isNull = false;
				for (int j = a2; j <= a3; j++)
				{
					Tile tile = Main.tile[j, a1];
					if (tile == null) { isNull = true; break; }
					if (!tile.active() || tile.type != 4 || tile.frameX < 0 || tile.frameY < 0) continue;
					if (tile.frameX < 66) count++;
					int num5 = tile.frameY / 22;
					if (num5 < TorchID.Count)
					{
						mask |= 1 << num5;
						if (num5 == 17 && (tile.liquid == 0 || tile.liquidType() != 0)) dry = 1;
					}
				}
				result->Ints[0] = 0;
				result->IntValue = count;
				result->Ints[1] = mask;
				result->Ints[2] = dry;
				SetBool(result, isNull);
				return true;
			}
			case TorchCallAttackScan:
			{
				// TorchAttack's candidate scan (pristine 17937-17960): at most 400 torches in the 201 x 201 box.
				int num = 0;
				int value = (int)p.Center.X / 16 - 100;
				int value2 = (int)p.Center.X / 16 + 100;
				int value3 = (int)p.Center.Y / 16 - 100;
				int value4 = (int)p.Center.Y / 16 + 100;
				int lo = 10, maxX = Main.maxTilesX - 10, maxY = Main.maxTilesY - 10;
				int x0 = Clamp(value, lo, maxX), x1 = Clamp(value2, lo, maxX), y0 = Clamp(value3, lo, maxY), y1 = Clamp(value4, lo, maxY);
				for (int i = x0; i <= x1; i++)
				{
					for (int j = y0; j <= y1; j++)
					{
						Tile tile = Main.tile[i, j];
						if (tile != null && (tile.active() & (tile.type == 4)) && tile.frameX < 66)
						{
							_torchPosX[num] = i;
							_torchPosY[num] = j;
							num++;
							if (num >= _torchPosX.Length) break;
						}
					}
					if (num >= _torchPosX.Length) break;
				}
				result->IntValue = num;
				return true;
			}
			case TorchCallCandidate:
			{
				// The candidate a1 of the last scan, if its tile is still an unlit torch (pristine 17966-17968); else -1.
				int x = _torchPosX[a1], y = _torchPosY[a1];
				Tile tile = Main.tile[x, y];
				result->IntValue = (tile.type == 4 && tile.frameX < 66) ? ((x << 16) | y) : -1;
				return true;
			}
			case TorchCallAttackFire:
			{
				// pristine 17974-18017: the damage and the dust from the frame, the frame + 66, the tile square, the projectile.
				int x = a1, y = a2;
				float num7 = 8f;
				int damage = (int)(40f * GameDifficultyData.HostileProjectileDamageMultiplier.Sample(Main.Difficulty));
				int num8 = (int)MathHelper.Clamp(Main.tile[x, y].frameY / 22, 0f, TorchID.Count - 1);
				num8 = TorchID.Dust[num8];
				Main.tile[x, y].frameX += 66;
				NetMessage.SendTileSquare(-1, x, y);
				Vector2 vector = new Vector2(x * 16 + 8, y * 16);
				Vector2 vector2 = p.Center - vector;
				float num9 = vector2.Length();
				vector2.Normalize();
				vector2 *= num7;
				int num10 = Projectile.NewProjectile(p.GetProjectileSource_Misc(10), vector, vector2, 949, damage, 1f, p.whoAmI, num8, num9);
				Main.projectile[num10].ai[0] = num8;
				Main.projectile[num10].ai[1] = num9;
				Main.projectile[num10].netUpdate = true;
				InvalidateContext();
				return true;
			}
			case TorchCallRelight:
			{
				// RelightTorches' body (pristine 17915-17921).
				Tile tile = Main.tile[a1, a2];
				if (tile != null && tile.active() && TileID.Sets.Torches[tile.type] && Main.tile[a1, a2].frameX >= 66)
				{
					Main.tile[a1, a2].frameX -= 66;
					NetMessage.SendTileSquare(-1, a1, a2);
				}
				return true;
			}
			case TorchCallHappySend:
				// NetMessage.SendData(4, -1, -1, null, whoAmI) (pristine 17922, 18024, 18195).
				NetMessage.SendData(4, -1, -1, null, p.whoAmI);
				return true;
			case TorchCallFlavorProbe:
			{
				// TorchGodsFlavor's tile test (pristine 40600-40612): a torch of the type, the dungeon wall match, and a biome torch
				// frame group other than the style. int_value = the frame group + 1, or 0.
				Tile tile = Main.tile[a1, a2];
				if (tile != null && tile.active() && tile.type == c.Ints[3] && !(p.ZoneDungeon ^ Main.wallDungeon[tile.wall]))
				{
					int num6 = tile.frameY / 22;
					if (TorchID.Sets.IsABiomeTorch[num6] && num6 != c.Ints[4])
						result->IntValue = num6 + 1;
				}
				return true;
			}
			case TorchCallFlavorSpawn:
				// Projectile.NewProjectile(GetProjectileSource_Misc(10), vector2, vector3, 1084, 0, 0f, whoAmI, style, num4, num5) (pristine 40624).
				Projectile.NewProjectile(p.GetProjectileSource_Misc(10), new Vector2(c.Floats[0], c.Floats[1]), new Vector2(c.Floats[2], c.Floats[3]), 1084, 0, 0f, p.whoAmI, c.Ints[1], c.Ints[2], c.Ints[3]);
				return true;
			case TorchCallRequestItem:
				// Item.RequestNewItem(TorchGod, Center, 5043, 1, 0, ReserveForLocalPlayer) (pristine 18000-18002).
				Item.RequestNewItem(new EntitySource_ByItemSourceId(p, ItemSourceID.TorchGod), p.Center, 5043, 1, 0, NewItemOwnership.ReserveForLocalPlayer);
				return true;
			default:
				return false;
		}
	}

	private static int Clamp(int v, int lo, int hi) => v < lo ? lo : (v > hi ? hi : v);
}
