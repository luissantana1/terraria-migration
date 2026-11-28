using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 117 (Dreadnautilus), the host side of rust/crates/terraria_rs/src/npc/ai_117.rs (ids 11700..11799).
// Every body is the pristine NPC.AI_117_BloodNautilus code for that spot, with `this` as `npc`; the dust bodies run
// inside the pristine `position += netOffset` bracket and draw from Main.rand here, in the pristine order.
internal static unsafe partial class NpcBridge
{
	private static Action<NPC> _style117CallForHelp;

	private static void Style117CallForHelp(NPC npc)
	{
		if (_style117CallForHelp == null)
		{
			MethodInfo method = typeof(NPC).GetMethod("BloodNautilus_CallForHelp", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
			_style117CallForHelp = (Action<NPC>)Delegate.CreateDelegate(typeof(Action<NPC>), method);
		}
		_style117CallForHelp(npc);
	}

	static partial void PresentationStyle117(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 11700 || id > 11799) return;
		switch (id)
		{
			case 11700:
			{
				npc.position += npc.netOffset;
				Dust dust = Dust.NewDustDirect(npc.position + new Vector2(5f), npc.width - 10, npc.height - 10, 5);
				dust.velocity *= 0.5f;
				if (dust.velocity.Y < 0f) dust.velocity.Y *= -1f;
				dust.alpha = 120;
				dust.scale = 1f + Main.rand.NextFloat() * 0.4f;
				dust.velocity += npc.velocity * 0.3f;
				npc.position -= npc.netOffset;
				break;
			}
			case 11701:
			{
				int num18 = 36;
				for (int l = 0; l < num18; l++)
				{
					npc.position += npc.netOffset;
					Vector2 vector3 = (Vector2.Normalize(npc.velocity) * new Vector2((float)npc.width / 2f, npc.height) * 0.75f * 0.5f).RotatedBy((float)(l - (num18 / 2 - 1)) * (MathF.PI * 2f) / (float)num18) + npc.Center;
					Vector2 vector4 = vector3 - npc.Center;
					int num19 = Dust.NewDust(vector3 + vector4, 0, 0, 5, vector4.X * 2f, vector4.Y * 2f, 100, default(Color), 1.4f);
					Main.dust[num19].noGravity = true;
					Main.dust[num19].velocity = Vector2.Normalize(vector4) * 3f;
					npc.position -= npc.netOffset;
				}
				break;
			}
			case 11702: SoundEngine.PlaySound(SoundID.Item170, npc.Center); break;
			case 11703: SoundEngine.PlaySound(SoundID.Item172, npc.Center); break;
			case 11704:
			{
				npc.position += npc.netOffset;
				npc.BloodNautilus_GetMouthPositionAndRotation(out var mouthPosition4, out var mouthDirection4);
				Dust dust6 = Dust.NewDustDirect(mouthPosition4 + mouthDirection4 * 60f - new Vector2(40f), 80, 80, 16, 0f, 0f, 150, Color.Transparent, 0.6f);
				dust6.fadeIn = 1f;
				dust6.velocity = dust6.position.DirectionTo(mouthPosition4 + Main.rand.NextVector2Circular(15f, 15f)) * dust6.velocity.Length();
				dust6.noGravity = true;
				dust6 = Dust.NewDustDirect(mouthPosition4 + mouthDirection4 * 100f - new Vector2(30f), 60, 60, 16, 0f, 0f, 100, Color.Transparent, 0.9f);
				dust6.fadeIn = 1.5f;
				dust6.velocity = dust6.position.DirectionTo(mouthPosition4 + Main.rand.NextVector2Circular(15f, 15f)) * (dust6.velocity.Length() + 5f);
				dust6.noGravity = true;
				npc.position -= npc.netOffset;
				break;
			}
			case 11705:
			{
				npc.position += npc.netOffset;
				npc.BloodNautilus_GetMouthPositionAndRotation(out var mouthPosition5, out var mouthDirection5);
				for (int m = 0; m < 4; m++)
				{
					Dust dust7 = Dust.NewDustDirect(mouthPosition5 + mouthDirection5 * 60f - new Vector2(15f), 30, 30, 5, 0f, 0f, 0, Color.Transparent, 1.5f);
					dust7.velocity = dust7.position.DirectionFrom(mouthPosition5 + Main.rand.NextVector2Circular(5f, 5f)) * dust7.velocity.Length();
					dust7.position -= mouthDirection5 * 60f;
					dust7 = Dust.NewDustDirect(mouthPosition5 + mouthDirection5 * 100f - new Vector2(20f), 40, 40, 5, 0f, 0f, 100, Color.Transparent, 1.5f);
					dust7.velocity = dust7.position.DirectionFrom(mouthPosition5 + Main.rand.NextVector2Circular(10f, 10f)) * (dust7.velocity.Length() + 5f);
					dust7.position -= mouthDirection5 * 100f;
				}
				npc.position -= npc.netOffset;
				break;
			}
			case 11706:
			{
				npc.position += npc.netOffset;
				npc.BloodNautilus_GetMouthPositionAndRotation(out var mouthPosition2, out var mouthDirection2);
				Dust dust3 = Dust.NewDustDirect(mouthPosition2 + mouthDirection2 * 60f - new Vector2(60f), 120, 120, 16, 0f, 0f, 150, Color.Transparent, 0.6f);
				dust3.fadeIn = 1f;
				dust3.velocity = dust3.position.DirectionTo(mouthPosition2 + Main.rand.NextVector2Circular(15f, 15f)) * (dust3.velocity.Length() + 3f);
				dust3.noGravity = true;
				dust3 = Dust.NewDustDirect(mouthPosition2 + mouthDirection2 * 100f - new Vector2(80f), 160, 160, 16, 0f, 0f, 100, Color.Transparent, 0.9f);
				dust3.fadeIn = 1.5f;
				dust3.velocity = dust3.position.DirectionTo(mouthPosition2 + Main.rand.NextVector2Circular(15f, 15f)) * (dust3.velocity.Length() + 5f);
				dust3.noGravity = true;
				npc.position -= npc.netOffset;
				break;
			}
			case 11707:
			{
				npc.position += npc.netOffset;
				npc.BloodNautilus_GetMouthPositionAndRotation(out var mouthPosition3, out var mouthDirection3);
				for (int i = 0; i < 5; i++)
				{
					Dust dust4 = Dust.NewDustDirect(mouthPosition3 + mouthDirection3 * 50f - new Vector2(15f), 30, 30, 5, 0f, 0f, 0, Color.Transparent, 1.5f);
					dust4.velocity = dust4.position.DirectionFrom(mouthPosition3 + Main.rand.NextVector2Circular(5f, 5f)) * dust4.velocity.Length();
					dust4.position -= mouthDirection3 * 60f;
					dust4 = Dust.NewDustDirect(mouthPosition3 + mouthDirection3 * 90f - new Vector2(20f), 40, 40, 5, 0f, 0f, 100, Color.Transparent, 1.5f);
					dust4.velocity = dust4.position.DirectionFrom(mouthPosition3 + Main.rand.NextVector2Circular(10f, 10f)) * (dust4.velocity.Length() + 5f);
					dust4.position -= mouthDirection3 * 100f;
				}
				npc.position -= npc.netOffset;
				break;
			}
			case 11708:
			{
				npc.position += npc.netOffset;
				npc.BloodNautilus_GetMouthPositionAndRotation(out var mouthPosition3, out var mouthDirection3);
				for (int j = 0; j < 20; j++)
				{
					Dust dust5 = Dust.NewDustDirect(mouthPosition3 + mouthDirection3 * 60f - new Vector2(15f), 30, 30, 5, 0f, 0f, 0, Color.Transparent, 1.5f);
					dust5.velocity = dust5.position.DirectionFrom(mouthPosition3 + Main.rand.NextVector2Circular(5f, 5f)) * dust5.velocity.Length();
					dust5.position -= mouthDirection3 * 60f;
					dust5 = Dust.NewDustDirect(mouthPosition3 + mouthDirection3 * 100f - new Vector2(20f), 40, 40, 5, 0f, 0f, 100, Color.Transparent, 1.5f);
					dust5.velocity = dust5.position.DirectionFrom(mouthPosition3 + Main.rand.NextVector2Circular(10f, 10f)) * (dust5.velocity.Length() + 5f);
					dust5.position -= mouthDirection3 * 100f;
				}
				npc.position -= npc.netOffset;
				break;
			}
			case 11709:
			{
				npc.position += npc.netOffset;
				Lighting.AddLight(npc.Center, new Vector3(1f, 0.5f, 0.5f) * c.Floats[0]);
				if (c.Ints[1] != 0)
				{
					Dust dust2 = Dust.NewDustDirect(npc.Center - new Vector2(6f), 12, 12, 5, 0f, 0f, 60, Color.Transparent, 1.4f);
					dust2.position += new Vector2(npc.spriteDirection * 12, 12f);
					dust2.velocity *= 0.1f;
				}
				npc.position -= npc.netOffset;
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle117(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 11700 || id > 11799) return;
		switch (id)
		{
			case 11700:
			{
				npc.position += npc.netOffset;
				npc.BloodNautilus_GetMouthPositionAndRotation(out var mouthPosition3, out var mouthDirection3);
				int num14 = Main.rand.Next(5, 11);
				Vector2 vector = mouthDirection3 * 10f;
				int attackDamage_ForProjectiles = npc.GetAttackDamage_ForProjectiles(30f, 25f);
				for (int k = 0; k < num14; k++)
				{
					Vector2 vector2 = vector + Main.rand.NextVector2Square(-6f, 6f);
					Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), mouthPosition3 - mouthDirection3 * 5f, vector2, 814, attackDamage_ForProjectiles, 0f, Main.myPlayer);
				}
				npc.position -= npc.netOffset;
				break;
			}
			case 11701:
				Style117CallForHelp(npc);
				break;
			default:
				return;
		}
		handled = true;
	}
}
