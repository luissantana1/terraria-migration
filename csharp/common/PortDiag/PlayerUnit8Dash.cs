using System;
using Microsoft.Xna.Framework;
using Terraria.Graphics.Shaders;

namespace Terraria.PortDiag;

// ABI 32 unit 8 `dash` (plans/58, plans/player-unit-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u8_dash.rs. Presentation and service ids 208000..=208999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
//
// Presentations: 208000 the running dash's dust (Ints[1] = dash 1, 3, 4, 5, 6), 208001 the dash start burst (Ints[1] =
// dash 1, 3, 5). Both are pristine Player.cs DashMovement verbatim, Main.rand draws included; the native side has already
// set the velocity and timers the dust reads.
// Services: 208100 NPC facts for the dash hit scans, 208101 npc.immune[whoAmI] = Ints[2], 208102 ConsumeSolarFlare,
// 208103 ApplyDamageToNPC with source projectile 608 (solar dash), 208104 Main.projectile[Ints[1]].Kill(),
// 208105 Settings.DashControl == AllowDoubleTap, 208106 doorHelper.AllowOpeningDoorsByVelocityAloneForATime(Ints[1]).
internal static unsafe partial class PlayerBridge
{
	private const int Unit8PresentationTrail = 208000, Unit8PresentationStart = 208001;
	private const int Unit8ServiceNpcFacts = 208100, Unit8ServiceSetNpcImmune = 208101, Unit8ServiceConsumeSolarFlare = 208102,
		Unit8ServiceApplyDamageSolar = 208103, Unit8ServiceKillProjectile = 208104, Unit8ServiceDashControl = 208105,
		Unit8ServiceDoorVelocityTime = 208106;

	static partial void PresentationUnit8(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit8PresentationTrail:
				handled = Unit8DashTrail(p, c.Ints[1]);
				break;
			case Unit8PresentationStart:
				handled = Unit8DashStart(p, c.Ints[1]);
				break;
		}
	}

	static partial void ServiceUnit8(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit8ServiceNpcFacts:
			{
				int i = c.Ints[1];
				if (i < 0 || i >= Main.maxNPCs || Main.npc[i] == null) return;
				NPC n = Main.npc[i];
				Rectangle victim = new Rectangle(c.Ints[2], c.Ints[3], c.Ints[4], c.Ints[5]);
				Rectangle npcRect = n.getRect();
				if (n.type == 668)
				{
					int specialHitSetter = 1;
					float damageMultiplier = 1f;
					NPC.GetMeleeCollisionData(victim, i, ref specialHitSetter, ref damageMultiplier, ref npcRect);
				}
				int bits = 0;
				if (n.active) bits |= 1;
				if (n.dontTakeDamage) bits |= 2;
				if (n.friendly) bits |= 4;
				if (n.noTileCollide) bits |= 8;
				if (p.CanNPCBeHitByPlayerOrPlayerProjectile(n)) bits |= 16;
				if (p.CanHit(n)) bits |= 32;
				result->IntValue = bits;
				result->Ints[0] = p.whoAmI >= 0 && p.whoAmI < n.immune.Length ? n.immune[p.whoAmI] : 0;
				result->Ints[1] = n.aiStyle;
				result->Ints[2] = npcRect.X; result->Ints[3] = npcRect.Y; result->Ints[4] = npcRect.Width; result->Ints[5] = npcRect.Height;
				result->Ints[6] = n.type;
				result->Floats[0] = n.ai[2];
				handled = true;
				break;
			}
			case Unit8ServiceSetNpcImmune:
			{
				int i = c.Ints[1];
				if (i < 0 || i >= Main.maxNPCs || Main.npc[i] == null) return;
				Main.npc[i].immune[p.whoAmI] = c.Ints[2];
				handled = true;
				break;
			}
			case Unit8ServiceConsumeSolarFlare:
				SetBool(result, p.ConsumeSolarFlare());
				handled = true;
				break;
			case Unit8ServiceApplyDamageSolar:
			{
				int i = c.Ints[1];
				if (i < 0 || i >= Main.maxNPCs || Main.npc[i] == null) return;
				p.ApplyDamageToNPC(Main.npc[i], c.Ints[2], c.Floats[0], c.Ints[3], c.Ints[4] != 0, null, 0, 608);
				InvalidateContext(); NpcBridge.InvalidateContext();
				handled = true;
				break;
			}
			case Unit8ServiceKillProjectile:
			{
				int i = c.Ints[1];
				if (i < 0 || i >= Main.projectile.Length || Main.projectile[i] == null) return;
				Main.projectile[i].Kill();
				InvalidateContext();
				handled = true;
				break;
			}
			case Unit8ServiceDashControl:
				SetBool(result, Player.Settings.DashControl == Player.Settings.DashPreference.AllowDoubleTap);
				handled = true;
				break;
			case Unit8ServiceDoorVelocityTime:
				p.doorHelper.AllowOpeningDoorsByVelocityAloneForATime(c.Ints[1]);
				handled = true;
				break;
		}
	}

	// DashMovement, dashDelay < 0 (pristine Player.cs 21451-21580): the dust of the running dash.
	private static bool Unit8DashTrail(Player p, int dash)
	{
		float num18 = p.height / 42;
		Mount.MountDelegatesData.AdjustDashDustMethod adjustDashDustMethod = (p.mount.Active ? p.mount.Delegations.DashDust : null);
		switch (dash)
		{
			case 1:
			{
				float num19 = 4f * num18;
				int num20 = (int)(16f * num18);
				for (int l = 0; l < 2; l++)
				{
					int num21 = ((p.velocity.Y != 0f) ? Dust.NewDust(new Vector2(p.position.X, p.position.Y + (float)(p.height / 2) - num19 * 2f), p.width, num20, 31, 0f, 0f, 100, default, 1.4f) : Dust.NewDust(new Vector2(p.position.X, p.position.Y + (float)p.height - num19), p.width, num20 / 2, 31, 0f, 0f, 100, default, 1.4f));
					Main.dust[num21].velocity *= 0.1f;
					Main.dust[num21].scale *= 1f + (float)Main.rand.Next(20) * 0.01f;
					adjustDashDustMethod?.Invoke(p, l, Main.dust[num21]);
				}
				return true;
			}
			case 3:
			{
				float num25 = 4f * num18;
				int num26 = (int)(8f * num18);
				for (int n = 0; n < 4; n++)
				{
					int num27 = Dust.NewDust(new Vector2(p.position.X, p.position.Y + num25), p.width, p.height - num26, 6, 0f, 0f, 100, default, 1.7f);
					Main.dust[num27].velocity *= 0.1f;
					Main.dust[num27].scale *= 1f + (float)Main.rand.Next(20) * 0.01f;
					Main.dust[num27].shader = GameShaders.Armor.GetSecondaryShader(p.ArmorSetDye(), p);
					Main.dust[num27].noGravity = true;
					if (Main.rand.Next(2) == 0)
					{
						Main.dust[num27].fadeIn = 0.5f;
					}
					adjustDashDustMethod?.Invoke(p, n, Main.dust[num27]);
				}
				return true;
			}
			case 4:
			{
				float num28 = 4f * num18;
				int num29 = (int)(8f * num18);
				for (int num30 = 0; num30 < 2; num30++)
				{
					int num31 = Dust.NewDust(new Vector2(p.position.X, p.position.Y + num28), p.width, p.height - num29, 229, 0f, 0f, 100, default, 1.2f);
					Main.dust[num31].velocity *= 0.1f;
					Main.dust[num31].scale *= 1f + (float)Main.rand.Next(20) * 0.01f;
					Main.dust[num31].noGravity = true;
					if (Main.rand.Next(2) == 0)
					{
						Main.dust[num31].fadeIn = 0.3f;
					}
					adjustDashDustMethod?.Invoke(p, num30, Main.dust[num31]);
				}
				return true;
			}
			case 5:
			{
				float num32 = 4f * num18;
				int num33 = (int)(16f * num18);
				for (int num34 = 0; num34 < 2; num34++)
				{
					int type = Main.rand.NextFromList(new short[3] { 68, 69, 70 });
					int num35 = ((p.velocity.Y != 0f) ? Dust.NewDust(new Vector2(p.position.X, p.position.Y + (float)(p.height / 2) - num32 * 2f), p.width, num33, type, 0f, 0f, 100) : Dust.NewDust(new Vector2(p.position.X, p.position.Y + (float)p.height - num32), p.width, num33 / 2, type, 0f, 0f, 100));
					Main.dust[num35].velocity *= 0.2f;
					Main.dust[num35].scale *= 1f + (float)Main.rand.Next(20) * 0.01f;
					Main.dust[num35].fadeIn = 0.5f + (float)Main.rand.Next(20) * 0.01f;
					Main.dust[num35].noGravity = true;
					Main.dust[num35].shader = GameShaders.Armor.GetSecondaryShader(p.ArmorSetDye(), p);
					adjustDashDustMethod?.Invoke(p, num34, Main.dust[num35]);
				}
				return true;
			}
			case 6:
			{
				Vector3 rgb = ((p.mount.Type == 63 || p.mount.Type == 65) ? new Vector3(0.6f, 0.3f, 0.1f) : new Vector3(0.5f, 0.1f, 0.6f));
				Lighting.AddLight(p.Center, rgb);
				for (int num36 = 0; num36 < 8; num36++)
				{
					int type2 = 306;
					int num37 = Dust.NewDust(new Vector2(p.position.X + (float)(p.direction * 80), p.position.Y + 12f), p.width, p.height - 20, type2, 0f, 0f, 100);
					Main.dust[num37].velocity *= 1.5f;
					Main.dust[num37].scale *= 1f + (float)Main.rand.Next(40) * 0.01f;
					Main.dust[num37].fadeIn = 0.5f + (float)Main.rand.Next(20) * 0.01f;
					Main.dust[num37].noGravity = true;
					Main.dust[num37].shader = GameShaders.Armor.GetSecondaryShader(p.cMount, p);
					Main.dust[num37].velocity.X += (float)p.direction * 1.5f;
					float num38 = Main.rand.NextFloat();
					Main.dust[num37].color = Color.Lerp(new Color(0.9f, 0.7f, 1f), Color.White, num38 * num38 * num38);
					if (p.mount.Type == 63 || p.mount.Type == 65)
					{
						Main.dust[num37].color = Color.Lerp(new Color(1f, 0.7f, 0.5f), Color.White, num38 * num38 * num38);
					}
					adjustDashDustMethod?.Invoke(p, num36, Main.dust[num37]);
				}
				return true;
			}
			default:
				return false;
		}
	}

	// DashMovement, dashDelay == 0, the dash just started (pristine Player.cs 21610-21626, 21667-21676, 21689-21701).
	private static bool Unit8DashStart(Player p, int dash)
	{
		switch (dash)
		{
			case 1:
			{
				for (int num39 = 0; num39 < 20; num39++)
				{
					int num40 = Dust.NewDust(new Vector2(p.position.X, p.position.Y), p.width, p.height, 31, 0f, 0f, 100, default, 2f);
					Main.dust[num40].position.X += Main.rand.Next(-5, 6);
					Main.dust[num40].position.Y += Main.rand.Next(-5, 6);
					Main.dust[num40].velocity *= 0.2f;
					Main.dust[num40].scale *= 1f + (float)Main.rand.Next(20) * 0.01f;
				}
				int num41 = Gore.NewGore(new Vector2(p.position.X + (float)(p.width / 2) - 24f, p.position.Y + (float)(p.height / 2) - 34f), default, Main.rand.Next(61, 64));
				Main.gore[num41].velocity.X = (float)Main.rand.Next(-50, 51) * 0.01f;
				Main.gore[num41].velocity.Y = (float)Main.rand.Next(-50, 51) * 0.01f;
				Main.gore[num41].velocity *= 0.4f;
				num41 = Gore.NewGore(new Vector2(p.position.X + (float)(p.width / 2) - 24f, p.position.Y + (float)(p.height / 2) - 14f), default, Main.rand.Next(61, 64));
				Main.gore[num41].velocity.X = (float)Main.rand.Next(-50, 51) * 0.01f;
				Main.gore[num41].velocity.Y = (float)Main.rand.Next(-50, 51) * 0.01f;
				Main.gore[num41].velocity *= 0.4f;
				return true;
			}
			case 3:
			{
				for (int num44 = 0; num44 < 20; num44++)
				{
					int num45 = Dust.NewDust(new Vector2(p.position.X, p.position.Y), p.width, p.height, 6, 0f, 0f, 100, default, 2f);
					Main.dust[num45].position.X += Main.rand.Next(-5, 6);
					Main.dust[num45].position.Y += Main.rand.Next(-5, 6);
					Main.dust[num45].velocity *= 0.2f;
					Main.dust[num45].scale *= 1f + (float)Main.rand.Next(20) * 0.01f;
					Main.dust[num45].shader = GameShaders.Armor.GetSecondaryShader(p.ArmorSetDye(), p);
					Main.dust[num45].noGravity = true;
					Main.dust[num45].fadeIn = 0.5f;
				}
				return true;
			}
			case 5:
			{
				for (int num46 = 0; num46 < 20; num46++)
				{
					int type3 = Main.rand.NextFromList(new short[3] { 68, 69, 70 });
					int num47 = Dust.NewDust(new Vector2(p.position.X, p.position.Y), p.width, p.height, type3, 0f, 0f, 100, default, 1.5f);
					Main.dust[num47].position.X += Main.rand.Next(-5, 6);
					Main.dust[num47].position.Y += Main.rand.Next(-5, 6);
					Main.dust[num47].velocity = p.DirectionTo(Main.dust[num47].position) * 2f;
					Main.dust[num47].scale *= 1f + (float)Main.rand.Next(20) * 0.01f;
					Main.dust[num47].fadeIn = 0.5f + (float)Main.rand.Next(20) * 0.01f;
					Main.dust[num47].noGravity = true;
					Main.dust[num47].shader = GameShaders.Armor.GetSecondaryShader(p.ArmorSetDye(), p);
				}
				return true;
			}
			default:
				return false;
		}
	}
}
