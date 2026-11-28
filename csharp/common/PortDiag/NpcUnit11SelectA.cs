using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// ABI 31 spawn unit 11 `select_a` (plans/npc-spawn-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u11_select_a.rs. Ids 161000..=161999 (npc_unit_id(11, n)) only. `spawner` is the managed
// NPC.Spawner of the pump (its fields were applied from the native spawner before this command; they are repacked
// after it). No presentation ids.
internal static unsafe partial class NpcBridge
{
	private const int Unit11ServiceAnyDanger = 161000;
	private const int Unit11ServiceStatueMimicPlace = 161001;
	private const int Unit11ServiceCheckUnderground = 161002;
	private const int Unit11ServiceSharkScan = 161003;
	private const int Unit11ServiceTimeLeftX10 = 161004;

	static partial void PresentationUnit11(NPC.Spawner spawner, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit11(NPC.Spawner spawner, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit11ServiceAnyDanger:
				Unit11Bool(ref result, NPC.AnyDanger());
				handled = true;
				break;
			case Unit11ServiceStatueMimicPlace:
				Unit11Bool(ref result, NPC.IsThisAGoodPlaceForAStatueMimic(c.Ints[1], c.Ints[2]));
				handled = true;
				break;
			case Unit11ServiceCheckUnderground:
				Unit11Bool(ref result, WorldGen.checkUnderground(c.Ints[1], c.Ints[2]));
				handled = true;
				break;
			case Unit11ServiceSharkScan:
			{
				// SharkSpawnChance (pristine NPC.cs 5565-5583) after its tile walk: x, y are the walked-up tile.
				int x = c.Ints[1], y = c.Ints[2];
				int chance = 10;
				for (int i = 0; i < 1000; i++)
				{
					Projectile p = Main.projectile[i];
					if (p.active && p.type == 820 && Collision.CanHit(new Vector2(x * 16 + 8, y * 16), 1, 1, p.position, p.width, p.height))
					{
						chance = 2;
						break;
					}
				}
				result.IntValue = chance;
				handled = true;
				break;
			}
			case Unit11ServiceTimeLeftX10:
				// SpawnNPC(..., 624).timeLeft *= 10 (pristine NPC.cs 1641): Main.npc[200] when no slot was free.
				if (c.Ints[1] < 0 || c.Ints[1] >= Main.npc.Length) return;
				Main.npc[c.Ints[1]].timeLeft *= 10;
				handled = true;
				break;
		}
	}

	private static void Unit11Bool(ref NativeNpcHostResult result, bool value)
	{
		result.IntValue = value ? 1 : 0;
		result.BoolValue = (byte)(value ? 1 : 0);
	}
}
