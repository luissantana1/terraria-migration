using System;
using System.Reflection;

namespace Terraria.PortDiag;

// ABI 30 update unit 5 `despawn` (plans/npc-update-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u5_despawn.rs. Ids 155000..=155999 (npc_unit_id(5, n)) only.
internal static unsafe partial class NpcBridge
{
	private const int Unit5PresentationTrailLight = 155000;
	private const int Unit5ServiceFacts = 155001, Unit5ServiceNearbyNpcs = 155002, Unit5ServiceLadyBugLuck = 155003, Unit5ServiceNoSpawnCycle = 155004,
		Unit5ServiceCacheEnemy = 155005, Unit5ServiceWormSegment = 155006;

	private static FieldInfo _unit5NoSpawnCycleField;
	private static System.Func<int> _unit5ActiveTimeRead;

	static partial void PresentationUnit5(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit5PresentationTrailLight:
				// UpdateNPC_UpdateTrails mode 4 (pristine NPC.cs 92131): one AddLight per shifted oldPos slot.
				for (int k = 0; k < c.Ints[1]; k++) Lighting.AddLight(c.Ints[2], c.Ints[3], 0.3f, 0f, 0.2f);
				handled = true;
				break;
		}
	}

	static partial void ServiceUnit5(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit5ServiceFacts:
			{
				// CheckActive (pristine NPC.cs 78849): NPC.activeTime (private static), Main.slimeRainNPCSlots, and the
				// bits npcsFoundForCheckActive[134], [548], Main.slimeRainNPC[type].
				result.IntValue = StaticInt(ref _unit5ActiveTimeRead, "activeTime", 750);
				result.FloatValue = Main.slimeRainNPCSlots;
				int bits = 0;
				if (SetAt(NPC.npcsFoundForCheckActive, 134)) bits |= 1;
				if (SetAt(NPC.npcsFoundForCheckActive, 548)) bits |= 2;
				if (SetAt(Main.slimeRainNPC, c.Ints[1])) bits |= 4;
				result.BoolValue = (byte)bits;
				handled = true;
				break;
			}
			case Unit5ServiceNearbyNpcs:
			{
				int i = c.Ints[1];
				if (i < 0 || i >= Main.player.Length || Main.player[i] == null) return;
				Main.player[i].nearbyActiveNPCs += c.Floats[0];
				handled = true;
				break;
			}
			case Unit5ServiceLadyBugLuck:
				if (npc == null) return;
				CallDelegate<Action<NPC, int, bool>>("LadyBugLuck", typeof(int), typeof(bool))(npc, c.Ints[1], c.Ints[2] != 0);
				handled = true;
				break;
			case Unit5ServiceNoSpawnCycle:
				if (_unit5NoSpawnCycleField == null) _unit5NoSpawnCycleField = typeof(NPC).GetField("noSpawnCycle", BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public);
				if (_unit5NoSpawnCycleField == null) return;
				_unit5NoSpawnCycleField.SetValue(null, true);
				handled = true;
				break;
			case Unit5ServiceCacheEnemy:
				if (npc == null) return;
				NPC.RevengeManager.CacheEnemy(npc);
				handled = true;
				break;
			case Unit5ServiceWormSegment:
			{
				// CheckActive_WormSegments (pristine NPC.cs 78963), one segment: another NPC's write, so the host does it.
				int num = c.Ints[1];
				if (num < 0 || num >= Main.maxNPCs || Main.npc[num] == null) return;
				NPC segment = Main.npc[num];
				if (segment.active && segment.aiStyle == 6)
				{
					segment.active = false;
					result.BoolValue = 1;
					result.IntValue = (int)segment.ai[0];
					InvalidateContext();
				}
				else result.BoolValue = 0;
				handled = true;
				break;
			}
		}
	}
}
