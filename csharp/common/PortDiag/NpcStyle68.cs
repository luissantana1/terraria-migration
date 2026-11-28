using System;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

// NPC AI style 68 (ducks and water birds): the host half of rust/crates/terraria_rs/src/npc/ai_068.rs. Service ids
// 6800..6803; the bodies are the pristine `aiStyle == 68` code with `this` as `npc` (velocity is a property in this
// tree, so component writes go through a copy).
internal static unsafe partial class NpcBridge
{
	static partial void ServiceStyle68(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 6800 || id > 6899) return;
		switch (id)
		{
			case 6800: // bird poop
			{
				int num1062 = Player.FindClosest(npc.position, npc.width, npc.height);
				float x3 = npc.Center.X;
				if (x3 >= Main.player[num1062].Left.X && x3 <= Main.player[num1062].Right.X && Main.player[num1062].Top.Y > npc.Bottom.Y && Collision.CanHit(npc, Main.player[num1062]) && (Main.player[num1062].RollOnlyBadLuckExtreme(50) == 0 || Main.player[num1062].IsThisCenx()))
				{
					npc.localAI[3] = 1f;
					Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), Main.player[num1062].Center.X, npc.Center.Y, 0f, 0f, 1080, 0, 0f);
				}
				break;
			}
			case 6801: // the wet swim block
				Style68Swim(npc);
				break;
			case 6802:
				npc.Transform(c.Ints[1], 0f, c.Ints[2]);
				InvalidateContext();
				break;
			case 6803: // the ground / liquid probe below the bird
			{
				int num1070 = c.Ints[1];
				int num1071 = c.Ints[2];
				bool flag73 = true;
				int num1072 = 15;
				bool flag74 = false;
				for (int num1073 = num1071; num1073 < num1071 + num1072; num1073++)
				{
					if (!WorldGen.InWorld(num1070, num1073, 2)) continue;
					if (Main.tile[num1070, num1073] == null) Main.tile[num1070, num1073] = new Tile();
					if ((Main.tile[num1070, num1073].nactive() && Main.tileSolid[Main.tile[num1070, num1073].type]) || Main.tile[num1070, num1073].liquid > 0)
					{
						if (num1073 < num1071 + 5) flag74 = true;
						flag73 = false;
						break;
					}
				}
				result.IntValue = (flag73 ? 1 : 0) | (flag74 ? 2 : 0);
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	private static void Style68Swim(NPC npc)
	{
		int direction = npc.direction;
		int width = npc.width, height = npc.height;
		if (!WorldGen.InWorld((int)(npc.Center.X + (float)((width / 2 + 8) * direction)) / 16, (int)(npc.Center.Y / 16f), 5)) return;
		Vector2 velocity = npc.velocity;
		float num1065 = 2f;
		velocity.X = (velocity.X * 19f + num1065 * (float)npc.direction) / 20f;
		npc.velocity = velocity;
		int num1066 = (int)(npc.Center.X + (float)((width / 2 + 8) * npc.direction)) / 16;
		int num1067 = (int)(npc.Center.Y / 16f);
		int j4 = (int)(npc.position.Y / 16f);
		int num1068 = (int)((npc.position.Y + (float)height) / 16f);
		if (Main.tile[num1066, num1067] == null) Main.tile[num1066, num1067] = new Tile();
		if (Main.tile[num1066, num1068] == null) Main.tile[num1066, num1068] = new Tile();
		if (num1066 < 5 || num1066 > Main.maxTilesX - 5 || WorldGen.SolidTile(num1066, num1067) || WorldGen.SolidTile(num1066, j4) || WorldGen.SolidTile(num1066, num1068) || Main.tile[num1066, num1068].liquid == 0)
		{
			npc.direction *= -1;
		}
		npc.spriteDirection = npc.direction;
		velocity = npc.velocity;
		if (velocity.Y > 0f) velocity.Y *= 0.5f;
		npc.velocity = velocity;
		npc.noGravity = true;
		num1066 = (int)(npc.Center.X / 16f);
		num1067 = (int)(npc.Center.Y / 16f);
		float num1069 = npc.position.Y + (float)height;
		if (Main.tile[num1066, num1067 - 1] == null) Main.tile[num1066, num1067 - 1] = new Tile();
		if (Main.tile[num1066, num1067] == null) Main.tile[num1066, num1067] = new Tile();
		if (Main.tile[num1066, num1067 + 1] == null) Main.tile[num1066, num1067 + 1] = new Tile();
		if (Main.tile[num1066, num1067 - 1].liquid > 0)
		{
			num1069 = num1067 * 16;
			num1069 -= (float)(Main.tile[num1066, num1067 - 1].liquid / 16);
		}
		else if (Main.tile[num1066, num1067].liquid > 0)
		{
			num1069 = (num1067 + 1) * 16;
			num1069 -= (float)(Main.tile[num1066, num1067].liquid / 16);
		}
		else if (Main.tile[num1066, num1067 + 1].liquid > 0)
		{
			num1069 = (num1067 + 2) * 16;
			num1069 -= (float)(Main.tile[num1066, num1067 + 1].liquid / 16);
		}
		num1069 -= 6f;
		velocity = npc.velocity;
		if (npc.Center.Y > num1069)
		{
			velocity.Y -= 0.1f;
			if (velocity.Y < -8f) velocity.Y = -8f;
			if (npc.Center.Y + velocity.Y < num1069) velocity.Y = num1069 - npc.Center.Y;
		}
		else
		{
			velocity.Y = num1069 - npc.Center.Y;
		}
		npc.velocity = velocity;
	}
}
