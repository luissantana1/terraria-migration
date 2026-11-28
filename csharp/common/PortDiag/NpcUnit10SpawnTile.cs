using System;
using Terraria.Chat;
using Terraria.GameContent.Achievements;
using Terraria.Localization;

namespace Terraria.PortDiag;

// ABI 31 spawn unit 10 `spawn_tile` (plans/npc-spawn-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u10_spawn_tile.rs. Ids 160000..=160999 (npc_unit_id(10, n)) only. `spawner` is the managed
// NPC.Spawner of the pump (its fields were applied from the native spawner before this command; they are repacked
// after it).
internal static unsafe partial class NpcBridge
{
	private const int Unit10MechaClear = 160000, Unit10MechaStart = 160001, Unit10SetAi3 = 160002, Unit10TimeLeftX20 = 160003, Unit10Chat = 160004,
		Unit10SetTarget = 160005, Unit10FindBobber = 160006, Unit10NetUpdate = 160007, Unit10OceanDepths = 160008, Unit10DualDungeonZones = 160009;

	static partial void PresentationUnit10(NPC.Spawner spawner, ref NativeNpcCommand c, ref bool handled)
	{
	}

	// Main.npc[i] for 0..=200 (pristine writes the dummy slot 200 when NewNPC found no slot).
	private static NPC Unit10Npc(int i) => i >= 0 && i < Main.npc.Length ? Main.npc[i] : null;

	static partial void ServiceUnit10(NPC.Spawner spawner, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit10MechaClear:
				AchievementsHelper.MechaMayhem_Clear();
				handled = true;
				break;
			case Unit10MechaStart:
				AchievementsHelper.MechaMayhem_Start();
				handled = true;
				break;
			case Unit10SetAi3:
			{
				NPC n = Unit10Npc(c.Ints[1]);
				if (n == null) return;
				n.ai[3] = c.Floats[0];
				handled = true;
				break;
			}
			case Unit10TimeLeftX20:
			{
				NPC n = Unit10Npc(c.Ints[1]);
				if (n == null) return;
				n.timeLeft *= 20;
				handled = true;
				break;
			}
			case Unit10Chat:
			{
				NetworkText text;
				switch (c.Ints[1])
				{
					case 0:
					{
						NPC n = Unit10Npc(c.Ints[2]);
						if (n == null) return;
						text = NetworkText.FromKey("Announcement.HasAwoken", n.GetTypeNetName());
						break;
					}
					case 1: text = Lang.misc[107].ToNetworkText(); break;
					case 2: text = Lang.misc[48].ToNetworkText(); break;
					case 3: text = NetworkText.FromKey("Announcement.HasAwoken", NetworkText.FromKey("Enemies.MoonLord")); break;
					case 4: text = NetworkText.FromKey("Announcement.HasAwoken", Lang.GetNPCName(35).ToNetworkText()); break;
					default: return;
				}
				ChatHelper.BroadcastChatMessage(text, ChatColors.BossOrEvent);
				handled = true;
				break;
			}
			case Unit10SetTarget:
			{
				NPC n = Unit10Npc(c.Ints[1]);
				if (n == null) return;
				n.target = c.Ints[2];
				n.targetSetFrame = Main.EverLastingTicker;
				handled = true;
				break;
			}
			case Unit10FindBobber:
			{
				// SpawnOnPlayer case 370 (pristine NPC.cs 81529): the first active bobber of player i1.
				int plr = c.Ints[1];
				result.BoolValue = 0;
				for (int i = 0; i < 1000; i++)
				{
					Projectile projectile = Main.projectile[i];
					if (projectile.active && projectile.bobber && projectile.owner == plr)
					{
						result.BoolValue = 1;
						result.IntValue = (int)projectile.Center.X;
						result.FloatValue = projectile.Center.Y;
						break;
					}
				}
				handled = true;
				break;
			}
			case Unit10NetUpdate:
			{
				NPC n = Unit10Npc(c.Ints[1]);
				if (n == null) return;
				n.netUpdate = true;
				handled = true;
				break;
			}
			case Unit10OceanDepths:
				result.BoolValue = (byte)(WorldGen.oceanDepths(c.Ints[1], c.Ints[2]) ? 1 : 0);
				handled = true;
				break;
			case Unit10DualDungeonZones:
				// SetSpawnFlagsForChosenTile_ForDualDungeon (pristine NPC.cs 428-441, private): the zone scan on the Spawner.
				if (spawner == null) return;
				SpawnerDelegate<Action<NPC.Spawner, int, int>>("SetSpawnFlagsForChosenTile_ForDualDungeon", typeof(int), typeof(int))(spawner, c.Ints[1], c.Ints[2]);
				handled = true;
				break;
		}
	}
}
