// ABI 34 unit 31/32/33 special CALLs 590..599 (plans/player-abi34-brief.md). Each executes one managed statement that the
// native armor code cannot perform itself, on the real Player object, with the same arguments the pristine source uses.
// Dispatched from PlayerCalls.cs ExecuteCall ahead of the reflected range (512..), which would otherwise claim these ids.
using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.DataStructures;

namespace Terraria.PortDiag;

internal static unsafe partial class PlayerBridge
{
	internal const int ArmorCallDoBootsFlowers = 590, ArmorCallDoBootsFlames = 591, ArmorCallSetStoolStats = 592,
		ArmorCallLightAlongMount = 593, ArmorCallSetItemReference = 594, ArmorCallSpawnHallucination = 595;

	private static readonly MethodInfo _spawnHallucination = typeof(Player).GetMethod("SpawnHallucination", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);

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
			default:
				return false;
		}
	}
}
