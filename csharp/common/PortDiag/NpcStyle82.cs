using System;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.Testing;

namespace Terraria.PortDiag;

// NPC AI style 82 (Moon Leech Clot, NPC.cs 37018): the host half of rust/crates/terraria_rs/src/npc/ai_082.rs (ids
// 8200..). Bodies are the pristine statements, with `this` as `npc`.
internal static unsafe partial class NpcBridge
{
	private const int Style82PresentationHitEffect = 8200, Style82PresentationDust = 8201;
	private const int Style82ServiceHeal = 8200, Style82ServiceAnchor = 8201;

	static partial void PresentationStyle82(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style82PresentationHitEffect:
				npc.HitEffect();
				break;
			case Style82PresentationDust:
			{
				Vector2 spinningpoint9 = Vector2.UnitY * -npc.height / 2f;
				for (int num1232 = 0; num1232 < 6; num1232++)
				{
					int num1233 = Dust.NewDust(npc.Center - Vector2.One * 4f + spinningpoint9.RotatedBy((float)num1232 * (MathF.PI * 2f) / 6f), 0, 0, 229);
					Main.dust[num1233].velocity = -Vector2.UnitY;
					Main.dust[num1233].noGravity = true;
					Main.dust[num1233].scale = 0.7f;
					Main.dust[num1233].customData = npc;
				}
				spinningpoint9 = Vector2.UnitY * -npc.height / 6f;
				for (int num1234 = 0; num1234 < 3; num1234++)
				{
					int num1235 = Dust.NewDust(npc.Center - Vector2.One * 4f + spinningpoint9.RotatedBy((float)num1234 * (MathF.PI * 2f) / 6f), 0, 0, 229, 0f, -2f);
					Main.dust[num1235].noGravity = true;
					Main.dust[num1235].scale = 1.5f;
					Main.dust[num1235].customData = npc;
				}
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle82(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Style82ServiceHeal:
			{
				int num1213 = c.Ints[1];
				int num1214 = (int)Main.npc[num1213].ai[3];
				int num1215 = -1;
				int num1216 = -1;
				int num1217 = num1213;
				for (int num1218 = 0; num1218 < Main.maxNPCs; num1218++)
				{
					if (Main.npc[num1218].active && Main.npc[num1218].ai[3] == (float)num1214)
					{
						if (num1215 == -1 && Main.npc[num1218].type == 397 && Main.npc[num1218].ai[2] == 0f)
						{
							num1215 = num1218;
						}
						if (num1216 == -1 && Main.npc[num1218].type == 397 && Main.npc[num1218].ai[2] == 1f)
						{
							num1216 = num1218;
						}
						if (num1215 != -1 && num1216 != -1 && num1217 != -1)
						{
							break;
						}
					}
				}
				int num1219 = 1000;
				int num1220 = Main.npc[num1214].lifeMax - Main.npc[num1214].life;
				int num1221 = Main.npc[num1215].lifeMax - Main.npc[num1215].life;
				int num1222 = Main.npc[num1216].lifeMax - Main.npc[num1216].life;
				int num1223 = Main.npc[num1217].lifeMax - Main.npc[num1217].life;
				if (num1223 > 0 && num1219 > 0)
				{
					int num1224 = num1223 - num1219;
					if (num1224 > 0)
					{
						num1224 = 0;
					}
					int num1225 = num1219 + num1224;
					num1219 -= num1225;
					Main.npc[num1217].life += num1225;
					NPC.HealEffect(Utils.CenteredRectangle(Main.npc[num1217].Center, new Vector2(50f)), num1225);
				}
				if (num1220 > 0 && num1219 > 0)
				{
					int num1226 = num1220 - num1219;
					if (num1226 > 0)
					{
						num1226 = 0;
					}
					int num1227 = num1219 + num1226;
					num1219 -= num1227;
					Main.npc[num1214].life += num1227;
					NPC.HealEffect(Utils.CenteredRectangle(Main.npc[num1214].Center, new Vector2(50f)), num1227);
				}
				if (num1221 > 0 && num1219 > 0)
				{
					int num1228 = num1221 - num1219;
					if (num1228 > 0)
					{
						num1228 = 0;
					}
					int num1229 = num1219 + num1228;
					num1219 -= num1229;
					Main.npc[num1215].life += num1229;
					NPC.HealEffect(Utils.CenteredRectangle(Main.npc[num1215].Center, new Vector2(50f)), num1229);
				}
				if (num1222 > 0 && num1219 > 0)
				{
					int num1230 = num1222 - num1219;
					if (num1230 > 0)
					{
						num1230 = 0;
					}
					int num1231 = num1219 + num1230;
					num1219 -= num1231;
					Main.npc[num1216].life += num1231;
					NPC.HealEffect(Utils.CenteredRectangle(Main.npc[num1216].Center, new Vector2(50f)), num1231);
				}
				InvalidateContext();
				break;
			}
			case Style82ServiceAnchor:
			{
				ProjectileKey projectileKey = (ProjectileKey)npc.ai[1];
				if (projectileKey.TryGetActive(456, out var proj))
				{
					npc.Center = Vector2.Lerp(proj.Center, Main.npc[c.Ints[1]].Center + new Vector2(0f, 216f), npc.ai[2] / 90f);
				}
				else
				{
					Invariant.Assert(condition: false, "Moon Leech Clot leech anchor desync");
				}
				break;
			}
			default:
				return;
		}
		handled = true;
	}
}
