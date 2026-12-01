// ABI 34 unit 31/32/33 special CALLs 590..599 (plans/player-abi34-brief.md). Each executes one managed statement that the
// native armor code cannot perform itself, on the real Player object, with the same arguments the pristine source uses.
// Dispatched from PlayerCalls.cs ExecuteCall ahead of the reflected range (512..), which would otherwise claim these ids.
using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.Audio;
using Terraria.GameContent.Items;
using Terraria.DataStructures;
using Terraria.ID;

namespace Terraria.PortDiag;

internal static unsafe partial class PlayerBridge
{
	internal const int ArmorCallDoBootsFlowers = 590, ArmorCallDoBootsFlames = 591, ArmorCallSetStoolStats = 592,
		ArmorCallLightAlongMount = 593, ArmorCallSetItemReference = 594, ArmorCallSpawnHallucination = 595,
		ArmorCallAddLight = 596, ArmorCallPlaySound = 597, ArmorCallAmmoCyclingMode = 598, ArmorCallAddBuffLocalPlayer = 599,
		ArmorCallGetCurMusic = 600, ArmorCallGetMaxMusic = 601;

	private static readonly MethodInfo _spawnHallucination = typeof(Player).GetMethod("SpawnHallucinationCSharp", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public); // the managed body (no re-entry into the native wrapper)

	/// Item-reference fields written by the armor segments (pristine Player.cs 14566-15698). Index = the call's a1.
	private static Item ItemReferenceField(Player p, int field, int index, Item value)
	{
		switch (field)
		{
			case 0: p.starCloakItem = value; break;
			case 1: p.starCloakItem_manaCloakOverrideItem = value; break;
			case 2: p.starCloakItem_starVeilOverrideItem = value; break;
			case 3: p.starCloakItem_beeCloakOverrideItem = value; break;
			case 4: p.starCloakItem_snakeCloakOverrideItem = value; break;
			case 5: p.honeyCombItem = value; break;
			case 6: p.boneGloveItem = value; break;
			case 7: p.brainOfConfusionItem = value; break;
			default: throw new ArgumentOutOfRangeException(nameof(field), field, "unknown item-reference field");
		}
		return value;
	}

	private static bool ExecuteArmorSpecialCall(Player p, int id, ref NativeNpcCommand c, NativePlayerHostResult* result)
	{
		int depth = _depth - 1;
		int a1 = c.Ints[1], a2 = c.Ints[2];
		switch (id)
		{
			case ArmorCallDoBootsFlowers:
				p.DoBootsEffect(p.DoBootsEffect_PlaceFlowersOnTile);
				InvalidateContext();
				return true;
			case ArmorCallDoBootsFlames:
				p.DoBootsEffect(p.DoBootsEffect_PlaceFlamesOnTile);
				InvalidateContext();
				return true;
			case ArmorCallSetStoolStats:
				p.portableStoolInfo.SetStats(26, 26, 26);
				InvalidateContext();
				return true;
			case ArmorCallLightAlongMount:
				// pristine 14664-14667 (case 5107): the flag is a native record write and is not repeated here.
				p.MountedCenter.ToTileCoordinates();
				DelegateMethods.v3_1 = new Vector3(0.9f, 0.8f, 0.5f);
				Utils.PlotTileLine(p.Center, p.Center + p.velocity * 6f, 20f, DelegateMethods.CastLightOpen);
				Utils.PlotTileLine(p.Left, p.Right, 20f, DelegateMethods.CastLightOpen);
				InvalidateContext();
				return true;
			case ArmorCallSetItemReference:
			{
				// a1 = field (see ItemReferenceField), a2 = item row, or -1 for null (the pristine `= null` resets).
				Item value = a2 < 0 ? null : ItemAtRow(p, a2, depth);
				if (a2 >= 0 && value == null) return false;
				ItemReferenceField(p, a1, a2, value);
				InvalidateContext();
				return true;
			}
			case ArmorCallSpawnHallucination:
			{
				Item item = ItemAtRow(p, a1, depth);
				if (item == null || _spawnHallucination == null) return false;
				_spawnHallucination.Invoke(p, new object[] { item });
				InvalidateContext();
				return true;
			}
			case ArmorCallAddLight:
				// Lighting.AddLight(int i, int j, float r, float g, float b): a1 = tile x, a2 = tile y, floats = r, g, b.
				Lighting.AddLight(a1, a2, c.Floats[0], c.Floats[1], c.Floats[2]);
				return true;
			case ArmorCallPlaySound:
				// SoundEngine.PlaySound(SoundID.X, position): a1 = the sound id this unit uses (166, 60); floats = x, y.
				// Any other id declines, so a new sound is added here on purpose, not by accident.
			{
				var at = new Vector2(c.Floats[0], c.Floats[1]);
				if (a1 == 166) SoundEngine.PlaySound(SoundID.Item166, at);
				else if (a1 == 60) SoundEngine.PlaySound(SoundID.Item60, at);
				else return false;
				return true;
			}
			case ArmorCallGetCurMusic:
				// Main.curMusic (getter, no write): the result is ints[0], as for GetWingStats.
				result->Ints[0] = Main.curMusic;
				return true;
			case ArmorCallGetMaxMusic:
				// Main.maxMusic (getter, no write).
				result->Ints[0] = Main.maxMusic;
				return true;
			case ArmorCallAddBuffLocalPlayer:
				// Main.player[Main.myPlayer].AddBuff(a1, a2): pristine 15377-15390 (paladin shield). The local player, not this player.
				Main.player[Main.myPlayer].AddBuff(a1, a2);
				InvalidateContext();
				return true;
			case ArmorCallAmmoCyclingMode:
				// ammoCyclingMode = (PlayerAmmoCyclingMode)a1: 0 None, 1 AmmoSlots, 2 FullInventory, 3 Random (pristine GameContent/Items).
				// Written only, never read by native code in the ported range, so it stays out of the record.
				if (a1 < 0 || a1 > 3) return false;
				p.ammoCyclingMode = (PlayerAmmoCyclingMode)a1;
				return true;
			default:
				return false;
		}
	}
}
