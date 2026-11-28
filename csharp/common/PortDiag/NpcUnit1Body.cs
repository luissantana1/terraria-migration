using System;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// ABI 30 update unit 1 `body` (plans/npc-update-brief.md), the host side of
// rust/crates/terraria_rs/src/npc/update/u1_body.rs. Ids 151000..=151999 (npc_unit_id(1, n)) only.
internal static unsafe partial class NpcBridge
{
	private const int Unit1PresentationExtraValueDust = 151000;
	private const int Unit1ServiceFakeNetOffset = 151000, Unit1ServiceSetTravelNpc = 151001, Unit1ServiceUnsyncedTiles = 151002,
		Unit1ServiceStrikeSelf = 151003, Unit1ServiceWetCollision = 151004, Unit1ServiceTypeFlags = 151005;

	static partial void PresentationUnit1(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit1PresentationExtraValueDust:
			{
				// UpdateNPC (pristine NPC.cs 91716): the native side already added netOffset to position and removes it after.
				int d = Dust.NewDust(npc.position, npc.width, npc.height, c.Ints[1], 0f, 0f, 254, default(Color), 0.25f);
				Main.dust[d].velocity *= 0.1f;
				handled = true;
				break;
			}
		}
	}

	static partial void ServiceUnit1(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit1ServiceFakeNetOffset:
			{
				Vector2 fake = Terraria.Testing.DebugOptions.FakeNetOffset;
				float y = fake.Y;
				result.FloatValue = fake.X;
				result.IntValue = *(int*)&y;
				handled = true;
				break;
			}
			case Unit1ServiceSetTravelNpc:
				NPC.travelNPC = true;
				handled = true;
				break;
			case Unit1ServiceUnsyncedTiles:
			{
				// UpdateNPC (pristine NPC.cs 91606): a client skips the NPC while its tiles are not synced.
				int x = c.Ints[1], y = c.Ints[2];
				bool flag = false;
				try
				{
					if (x >= 4 && x <= Main.maxTilesX - 4 && y >= 4 && y <= Main.maxTilesY - 4)
					{
						if (Main.tile[x, y] == null) flag = true;
						else if (Main.tile[x - 3, y] == null) flag = true;
						else if (Main.tile[x + 3, y] == null) flag = true;
						else if (Main.tile[x, y - 3] == null) flag = true;
						else if (Main.tile[x, y + 3] == null) flag = true;
					}
				}
				catch
				{
					flag = true;
				}
				SetBool(ref result, flag);
				handled = true;
				break;
			}
			case Unit1ServiceStrikeSelf:
				npc.StrikeNPCNoInteraction(9999, 0f, 0);
				InvalidateContext();
				handled = true;
				break;
			case Unit1ServiceWetCollision:
				SetBool(ref result, Collision.WetCollision(npc.position, npc.width, npc.height));
				handled = true;
				break;
			case Unit1ServiceTypeFlags:
			{
				int type = npc.type;
				uint flags = 0;
				if (SetAt(ID.NPCID.Sets.NoMultiplayerSmoothingByType, type)) flags |= 1;
				if (SetAt(ID.NPCID.Sets.NoMultiplayerSmoothingByAI, npc.aiStyle)) flags |= 2;
				if (SetAt(ID.NPCID.Sets.TakesDamageFromHostilesWithoutBeingFriendly, type)) flags |= 4;
				if (SetAt(ID.NPCID.Sets.CanBeHurtByBees, type)) flags |= 8;
				if (SetAt(Main.npcCatchable, type)) flags |= 16;
				if (SetAt(ID.NPCID.Sets.CritterThatCanTurnOnPlayers, type)) flags |= 32;
				if (SetAt(ID.NPCID.Sets.SkipUpdateInUnsyncedTiles, type)) flags |= 64;
				if (SetAt(ID.NPCID.Sets.HurtingBees, type)) flags |= 128;
				result.IntValue = (int)flags;
				handled = true;
				break;
			}
		}
	}
}
