namespace Terraria.PortDiag;

// NPC AI style 32 (Skeletron Prime's head, NPC.cs 27818): the host half of rust/crates/terraria_rs/src/npc/ai_032.rs
// (ids 3200..). Bodies are the pristine statements, with `this` as `npc`.
internal static unsafe partial class NpcBridge
{
	private const int Style32ServiceMech = 3200, Style32ServiceSpawnArms = 3201, Style32ServiceMechDespawn = 3202;

	static partial void PresentationStyle32(NPC npc, ref NativeNpcCommand c, ref bool handled) { }

	static partial void ServiceStyle32(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style32ServiceMech:
				if (c.Ints[1] != 0)
				{
					NPC.mechQueen = npc.whoAmI;
				}
				result.BoolValue = B(NPC.IsMechQueenUp);
				result.IntValue = NPC.npcsFoundForCheckActive[135] ? 1 : 0;
				break;
			case Style32ServiceSpawnArms:
			{
				int whoAmI = npc.whoAmI;
				int num508 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)(npc.position.X + (float)(npc.width / 2)), (int)npc.position.Y + npc.height / 2, 128, whoAmI);
				Main.npc[num508].ai[0] = -1f;
				Main.npc[num508].ai[1] = whoAmI;
				Main.npc[num508].target = npc.target;
				Main.npc[num508].netUpdate = true;
				num508 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)(npc.position.X + (float)(npc.width / 2)), (int)npc.position.Y + npc.height / 2, 129, whoAmI);
				Main.npc[num508].ai[0] = 1f;
				Main.npc[num508].ai[1] = whoAmI;
				Main.npc[num508].target = npc.target;
				Main.npc[num508].netUpdate = true;
				num508 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)(npc.position.X + (float)(npc.width / 2)), (int)npc.position.Y + npc.height / 2, 130, whoAmI);
				Main.npc[num508].ai[0] = -1f;
				Main.npc[num508].ai[1] = whoAmI;
				Main.npc[num508].target = npc.target;
				Main.npc[num508].ai[3] = 150f;
				Main.npc[num508].netUpdate = true;
				num508 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), (int)(npc.position.X + (float)(npc.width / 2)), (int)npc.position.Y + npc.height / 2, 131, whoAmI);
				Main.npc[num508].ai[0] = 1f;
				Main.npc[num508].ai[1] = whoAmI;
				Main.npc[num508].target = npc.target;
				Main.npc[num508].netUpdate = true;
				Main.npc[num508].ai[3] = 150f;
				InvalidateContext();
				break;
			}
			case Style32ServiceMechDespawn:
			{
				int num527 = NPC.FindFirstNPC(125);
				if (num527 >= 0)
				{
					Main.npc[num527].EncourageDespawn(5);
				}
				num527 = NPC.FindFirstNPC(126);
				if (num527 >= 0)
				{
					Main.npc[num527].EncourageDespawn(5);
				}
				if (!NPC.AnyNPCs(125) && !NPC.AnyNPCs(126))
				{
					num527 = NPC.FindFirstNPC(134);
					if (num527 >= 0)
					{
						Main.npc[num527].Transform(136);
					}
					npc.EncourageDespawn(5);
				}
				InvalidateContext();
				break;
			}
			default:
				return;
		}
		handled = true;
	}
}
