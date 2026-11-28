namespace Terraria.PortDiag;

// ABI 31 spawn unit 14 `select_d` (plans/npc-spawn-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u14_select_d.rs. Ids 164000..=164999 (npc_unit_id(14, n)) only. `spawner` is the managed
// NPC.Spawner of the pump (its fields were applied from the native spawner before this command; they are repacked
// after it).
internal static unsafe partial class NpcBridge
{
	private const int Unit14ServiceAnyDanger = 164000, Unit14ServiceFairyItems = 164001, Unit14ServiceSpawnOnPlayer = 164002,
		Unit14ServiceCavernMonsterType = 164003;

	static partial void PresentationUnit14(NPC.Spawner spawner, ref NativeNpcCommand c, ref bool handled)
	{
	}

	static partial void ServiceUnit14(NPC.Spawner spawner, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit14ServiceAnyDanger:
			{
				// SpawnAnNPC surface (pristine NPC.cs 4178): `if (flag17 && AnyDanger()) flag17 = false;`.
				bool danger = NPC.AnyDanger();
				result.IntValue = danger ? 1 : 0;
				result.BoolValue = (byte)(danger ? 1 : 0);
				handled = true;
				break;
			}
			case Unit14ServiceFairyItems:
			{
				// Pristine 4344: Main.player[target].HasItem(5663) / HasItem(5664).
				int t = c.Ints[1];
				if (t < 0 || t >= Main.player.Length || Main.player[t] == null) return;
				Player p = Main.player[t];
				result.IntValue = (p.HasItem(5663) ? 1 : 0) | (p.HasItem(5664) ? 2 : 0);
				handled = true;
				break;
			}
			case Unit14ServiceSpawnOnPlayer:
				// Pristine 4340: SpawnOnPlayer(target, 50) (unit 10's entry, through its wrapper).
				if (c.Ints[1] < 0 || c.Ints[1] >= Main.player.Length) return;
				NPC.SpawnOnPlayer(c.Ints[1], c.Ints[2]);
				InvalidateContext();
				handled = true;
				break;
			case Unit14ServiceCavernMonsterType:
			{
				// Pristine 5114: cavernMonsterType[Main.rand.Next(2), Main.rand.Next(3)] (the draws are native).
				int i = c.Ints[1], j = c.Ints[2];
				if (i < 0 || i >= NPC.cavernMonsterType.GetLength(0) || j < 0 || j >= NPC.cavernMonsterType.GetLength(1)) return;
				result.IntValue = NPC.cavernMonsterType[i, j];
				handled = true;
				break;
			}
		}
	}
}
