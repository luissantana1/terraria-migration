using System;
using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.GameContent.Events;
using Terraria.Graphics.Effects;
using Terraria.ID;

namespace Terraria.PortDiag;

// NPC AI style 105 (Eternia Crystal): the host half of rust/crates/terraria_rs/src/npc/ai_105.rs. Presentation id 10500,
// service ids 10500..10504 (the style 105 block of npc.rs). Bodies are the pristine aiStyle 105 code.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle105(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 10500 || id > 10599) return;
		switch (id)
		{
			case 10500: Lighting.AddLight(npc.Center, 1.3f, 0.5f, 1.5f); break;
			default: return;
		}
		handled = true;
	}

	private static void Style105ResetStands()
	{
		for (int i = 0; i < Main.maxNPCs; i++)
		{
			NPC other = Main.npc[i];
			if (other.active && other.type == 549)
			{
				other.ai[1] = 1f;
				other.ai[0] = 0f;
				other.netUpdate = true;
			}
		}
		InvalidateContext();
	}

	static partial void ServiceStyle105(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 10500 || id > 10599) return;
		switch (id)
		{
			case 10500:
			{
				StrayMethods.CheckArenaScore(npc.Bottom, out var xLeftEnd, out var xRightEnd);
				xLeftEnd.X += 2;
				xRightEnd.X -= 2;
				int num1496 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), xLeftEnd.X, xLeftEnd.Y, 549);
				Main.npc[num1496].Bottom = xLeftEnd.ToWorldCoordinates(8f, 16f);
				num1496 = NPC.NewNPC(npc.GetSpawnSourceForNPCFromNPCAI(), xRightEnd.X, xRightEnd.Y, 549, 0, 0f, 0f, 1f);
				Main.npc[num1496].Bottom = xRightEnd.ToWorldCoordinates(8f, 16f);
				DD2Event.FindArenaHitbox();
				InvalidateContext();
				break;
			}
			case 10501:
				SoundEngine.PlayTrackedSound(SoundID.DD2_WinScene, npc.Center);
				Style105ResetStands();
				if (Main.netMode != 1) Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), npc.Center - Vector2.UnitY * 40f, Vector2.Zero, 713, 0, 0f, Main.myPlayer);
				break;
			case 10502: Style105WinTick(npc); break;
			case 10503:
				Style105ResetStands();
				if (Main.netMode != 1)
				{
					DD2Event.ReportLoss();
					Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), npc.Center - Vector2.UnitY * 40f, Vector2.Zero, 672, 0, 0f, Main.myPlayer);
				}
				break;
			case 10504: Style105LossTick(npc); break;
			default: return;
		}
		handled = true;
	}

	private static void Style105WinTick(NPC npc)
	{
		float lerpValue = Utils.GetLerpValue(480f, 570f, npc.ai[0], clamped: true);
		if (lerpValue != 0f) MoonlordDeathDrama.RequestLight(lerpValue, npc.Center);
		if (npc.ai[0] >= 600f)
		{
			DD2Event.StopInvasion(win: true);
			npc.dontTakeDamage = false;
			npc.life = 0;
			npc.checkDead();
			npc.netUpdate = true;
		}
		Vector2 vector220 = npc.Center + new Vector2(0f, -20f);
		float num1499 = 0.99f;
		if (npc.ai[0] >= 60f) num1499 = 0.79f;
		if (npc.ai[0] >= 120f) num1499 = 0.58f;
		if (npc.ai[0] >= 180f) num1499 = 0.43f;
		if (npc.ai[0] >= 240f) num1499 = 0.33f;
		if (npc.ai[0] >= 540f) num1499 = 1f;
		for (int num1500 = 0; num1500 < 9; num1500++)
		{
			if (!(Main.rand.NextFloat() < num1499))
			{
				float num1501 = Main.rand.NextFloat() * (MathF.PI * 2f);
				float num1502 = Main.rand.NextFloat();
				Vector2 vector221 = vector220 + num1501.ToRotationVector2() * (110f + 600f * num1502);
				Vector2 vector222 = (num1501 - MathF.PI).ToRotationVector2() * (14f + 0f * Main.rand.NextFloat() + 8f * num1502);
				Dust dust26 = Dust.NewDustPerfect(vector221, 264, vector222);
				dust26.scale = 0.9f;
				dust26.fadeIn = 1.15f + num1502 * 0.3f;
				dust26.color = new Color(1f, 1f, 1f, num1499) * (1f - num1499);
				dust26.noGravity = true;
				dust26.noLight = true;
			}
		}
		float a = npc.ai[0];
		if (a == 100f || a == 160f || a == 220f || a == 280f || a == 340f || a == 370f || a == 400f || a == 430f || a == 460f || a == 500f || a == 520f || a == 540f)
		{
			float num1503 = Main.rand.NextFloat() * (MathF.PI * 2f);
			float num1504 = 120f;
			for (int num1505 = 0; (float)num1505 < num1504; num1505++)
			{
				float num1506 = (float)num1505 / num1504 * (MathF.PI * 2f);
				float num1507 = Main.rand.NextFloat();
				Vector2 vector223 = npc.Center + new Vector2(0f, -20f) + num1506.ToRotationVector2() * (810f - npc.ai[0]);
				Vector2 vector224 = (num1506 - MathF.PI).ToRotationVector2() * (14f + 5f * (npc.ai[0] / 600f) + 8f * num1507);
				Dust dust27 = Dust.NewDustPerfect(vector223, 264, vector224);
				dust27.scale = 0.9f;
				dust27.fadeIn = 1.15f + num1507 * 0.3f;
				dust27.color = new Color(1f, 1f, 1f, 0f);
				dust27.noGravity = true;
				dust27.noLight = true;
			}
		}
	}

	private static void Style105LossTick(NPC npc)
	{
		float lerpValue2 = Utils.GetLerpValue(480f, 600f, npc.ai[0], clamped: true);
		if (lerpValue2 != 0f) MoonlordDeathDrama.RequestLight(lerpValue2, npc.Center);
		Vector2 vector225 = npc.Center + new Vector2(0f, MathHelper.Lerp(0f, -70f, Utils.GetLerpValue(0f, 300f, npc.ai[0], clamped: true)));
		float num1510 = 0.99f;
		if (npc.ai[0] >= 60f) num1510 = 0.79f;
		if (npc.ai[0] >= 120f) num1510 = 0.58f;
		if (npc.ai[0] >= 180f) num1510 = 0.23f;
		if (npc.ai[0] >= 240f) num1510 = 0.35f;
		if (npc.ai[0] >= 300f) num1510 = 0.6f;
		if (npc.ai[0] >= 360f) num1510 = 0.98f;
		if (npc.ai[0] >= 420f) num1510 = 0.995f;
		if (npc.ai[0] >= 450f) num1510 = 1f;
		for (int num1511 = 0; num1511 < 12; num1511++)
		{
			if (!(Main.rand.NextFloat() < num1510))
			{
				float num1512 = Main.rand.NextFloat() * (MathF.PI * 2f);
				float num1513 = Main.rand.NextFloat();
				Vector2 vector226 = vector225 + num1512.ToRotationVector2() * (70f + 600f * num1513);
				Vector2 vector227 = (num1512 - MathF.PI / 2f - MathF.PI / 8f).ToRotationVector2() * (12f + 9f * Main.rand.NextFloat() + 4f * num1513);
				Dust dust28 = Dust.NewDustPerfect(vector226, 240, vector227);
				dust28.scale = 0.8f;
				dust28.fadeIn = 0.95f + num1513 * 0.3f;
				dust28.noGravity = true;
			}
		}
		if (npc.ai[0] >= 600f)
		{
			DD2Event.StopInvasion();
			if (!Main.dedServ)
			{
				Filters.Scene.Deactivate("CrystalDestructionVortex");
				Filters.Scene.Deactivate("CrystalDestructionColor");
				Filters.Scene.Deactivate("CrystalWin");
			}
			npc.dontTakeDamage = false;
			npc.life = 0;
			npc.checkDead();
			npc.netUpdate = true;
		}
	}
}
