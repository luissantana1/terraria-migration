using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.GameContent.Achievements;
using Terraria.Graphics.Shaders;
using Terraria.ID;

namespace Terraria.PortDiag;

// ABI 32 unit 4 `body_d` (plans/58, plans/player-unit-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u4_body_d.rs. Presentation and service ids 204000..=204999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	// Services (u4_body_d.rs D_SERVICE_*).
	private const int D_ServiceWofNpcIndex = 204000, D_ServiceLocalUi = 204001, D_ServiceRamNpcInfo = 204002, D_ServiceRamNpcHit = 204003;
	// Presentation (u4_body_d.rs D_PRES_*): the glide's wing dust, pristine Player.cs 27240-27515.
	private const int D_PresWing10 = 204100, D_PresWing34 = 204101, D_PresWing51 = 204102, D_PresWing9 = 204103, D_PresWing29 = 204104,
		D_PresWing6 = 204105, D_PresWing5 = 204106, D_PresWing4Sound = 204107, D_PresWing4Dust = 204108, D_PresWing26 = 204109, D_PresWing37 = 204110;

	static partial void PresentationUnit4(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		bool noLightEmittance = p.wingsLogic != p.wings;
		switch (c.Ints[0])
		{
			case D_PresWing10:
			{
				int num46 = 4;
				if (p.direction == 1) num46 = -40;
				int num47 = Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num46, p.position.Y + (float)(p.height / 2) - 15f), 30, 30, 76, 0f, 0f, 50, default, 0.6f);
				Main.dust[num47].fadeIn = 1.1f;
				Main.dust[num47].noGravity = true;
				Main.dust[num47].noLight = true;
				Main.dust[num47].velocity *= 0.3f;
				Main.dust[num47].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
				break;
			}
			case D_PresWing34:
			{
				int num48 = 4;
				if (p.direction == 1) num48 = -40;
				int num49 = Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num48, p.position.Y + (float)(p.height / 2) - 15f), 30, 30, 261, 0f, 0f, 50, default, 0.6f);
				Main.dust[num49].fadeIn = 1.1f;
				Main.dust[num49].noGravity = true;
				Main.dust[num49].noLight = true;
				Main.dust[num49].noLightEmittance = noLightEmittance;
				Main.dust[num49].velocity *= 0.3f;
				Main.dust[num49].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
				break;
			}
			case D_PresWing51:
			{
				int num50 = 4;
				if (p.direction == 1) num50 = -40;
				int num51 = Dust.NewDust(newColor: new Color(230, 130, 55), Position: new Vector2(p.position.X + (float)(p.width / 2) + (float)num50, p.position.Y + (float)(p.height / 2) - 15f), Width: 30, Height: 30, Type: 261, SpeedX: 0f, SpeedY: 0f, Alpha: 50, Scale: 0.6f);
				Main.dust[num51].fadeIn = 1.1f;
				Main.dust[num51].noGravity = true;
				Main.dust[num51].noLight = true;
				Main.dust[num51].noLightEmittance = noLightEmittance;
				Main.dust[num51].velocity *= 0.3f;
				Main.dust[num51].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
				break;
			}
			case D_PresWing9:
			{
				int num52 = 8;
				if (p.direction == 1) num52 = -40;
				int num53 = Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num52, p.position.Y + (float)(p.height / 2) - 15f), 30, 30, 6, 0f, 0f, 200, default, 2f);
				Main.dust[num53].noGravity = true;
				Main.dust[num53].velocity *= 0.3f;
				Main.dust[num53].noLightEmittance = noLightEmittance;
				Main.dust[num53].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
				break;
			}
			case D_PresWing29:
			{
				int num54 = 8;
				if (p.direction == 1) num54 = -40;
				int num55 = Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num54, p.position.Y + (float)(p.height / 2) - 15f), 30, 30, 6, 0f, 0f, 100, default, 2.4f);
				Main.dust[num55].noGravity = true;
				Main.dust[num55].velocity *= 0.3f;
				Main.dust[num55].noLightEmittance = noLightEmittance;
				if (Main.rand.Next(10) == 0) Main.dust[num55].fadeIn = 2f;
				Main.dust[num55].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
				break;
			}
			case D_PresWing6:
			{
				int num56 = 4;
				if (p.direction == 1) num56 = -40;
				int num57 = Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num56, p.position.Y + (float)(p.height / 2) - 12f), 30, 20, 55, 0f, 0f, 200);
				Main.dust[num57].noLightEmittance = noLightEmittance;
				Main.dust[num57].velocity *= 0.3f;
				Main.dust[num57].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
				break;
			}
			case D_PresWing5:
			{
				int num58 = 6;
				if (p.direction == 1) num58 = -30;
				int num59 = Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num58, p.position.Y), 18, p.height, 58, 0f, 0f, 255, default, 1.2f);
				Main.dust[num59].velocity *= 0.3f;
				Main.dust[num59].noLightEmittance = noLightEmittance;
				Main.dust[num59].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
				break;
			}
			case D_PresWing4Sound:
				SoundEngine.PlaySound(SoundID.Item13, p.position);
				break;
			case D_PresWing4Dust:
			{
				int num61 = Dust.NewDust(new Vector2(c.Floats[0], c.Floats[1]), 8, 8, 6, 0f, 0f, 100, default, 1.5f);
				Main.dust[num61].velocity.X *= 0.3f;
				Main.dust[num61].velocity.Y += 10f;
				Main.dust[num61].noGravity = true;
				Main.dust[num61].noLightEmittance = noLightEmittance;
				Main.dust[num61].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
				break;
			}
			case D_PresWing26:
			{
				int num65 = 6;
				if (p.direction == 1) num65 = -30;
				int num66 = Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num65, p.position.Y), 18, p.height, 217, 0f, 0f, 100, default, 1.4f);
				Main.dust[num66].noGravity = true;
				Main.dust[num66].noLight = true;
				Main.dust[num66].velocity /= 4f;
				Main.dust[num66].velocity -= p.velocity;
				Main.dust[num66].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
				if (Main.rand.Next(2) == 0)
				{
					num65 = -24;
					if (p.direction == 1) num65 = 12;
					float num67 = p.position.Y;
					if (p.gravDir == -1f) num67 += (float)(p.height / 2);
					num66 = Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num65, num67), 12, p.height / 2, 217, 0f, 0f, 100, default, 1.4f);
					Main.dust[num66].noGravity = true;
					Main.dust[num66].noLight = true;
					Main.dust[num66].velocity /= 4f;
					Main.dust[num66].velocity -= p.velocity;
					Main.dust[num66].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
				}
				break;
			}
			case D_PresWing37:
			{
				Color color = Color.Lerp(Color.Black, Color.White, Main.rand.NextFloat());
				int num68 = 6;
				if (p.direction == 1) num68 = -30;
				int num69 = Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num68, p.position.Y), 24, p.height, Utils.SelectRandom<int>(Main.rand, 31, 31, 31), 0f, 0f, 100, default, 0.7f);
				Main.dust[num69].noGravity = true;
				Main.dust[num69].noLight = true;
				Main.dust[num69].velocity /= 4f;
				Main.dust[num69].velocity -= p.velocity;
				Main.dust[num69].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
				if (Main.dust[num69].type == 55) Main.dust[num69].color = color;
				if (Main.rand.Next(3) == 0)
				{
					num68 = -24;
					if (p.direction == 1) num68 = 12;
					float num70 = p.position.Y;
					if (p.gravDir == -1f) num70 += (float)(p.height / 2);
					num69 = Dust.NewDust(new Vector2(p.position.X + (float)(p.width / 2) + (float)num68, num70), 12, p.height / 2, Utils.SelectRandom<int>(Main.rand, 31, 31, 31), 0f, 0f, 140, default, 0.7f);
					Main.dust[num69].noGravity = true;
					Main.dust[num69].noLight = true;
					Main.dust[num69].velocity /= 4f;
					Main.dust[num69].velocity -= p.velocity;
					Main.dust[num69].shader = GameShaders.Armor.GetSecondaryShader(p.cWings, p);
					if (Main.dust[num69].type == 55) Main.dust[num69].color = color;
				}
				break;
			}
			default: return;
		}
		handled = true;
	}

	static partial void ServiceUnit4(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case D_ServiceWofNpcIndex:
				result->IntValue = Main.wofNPCIndex;
				break;
			case D_ServiceLocalUi:
				D_LocalUi(p);
				break;
			case D_ServiceRamNpcInfo:
			{
				int n = c.Ints[1], i = c.Ints[2];
				if (n < 0 || n >= Main.maxNPCs || Main.npc[n] == null || i < 0 || i >= Main.npc[n].immune.Length) return;
				result->IntValue = Main.npc[n].immune[i];
				result->FloatValue = Main.npc[n].knockBackResist;
				break;
			}
			case D_ServiceRamNpcHit:
			{
				int n = c.Ints[1], i = c.Ints[2];
				if (n < 0 || n >= Main.maxNPCs || Main.npc[n] == null || i < 0 || i >= Main.npc[n].immune.Length) return;
				Main.npc[n].immune[i] = 30;
				if (!Main.npc[n].active) AchievementsHelper.HandleSpecialEvent(p, 9);
				InvalidateContext(); NpcBridge.InvalidateContext();
				break;
			}
			default: return;
		}
		handled = true;
	}

	/// Pristine Player.cs 27698-27740 (local player only): NPC chat and sign reach checks, sign / chest text input.
	private static void D_LocalUi(Player p)
	{
		if (p.talkNPC >= 0)
		{
			Rectangle worldRegion = TileReachCheckSettings.Simple.GetWorldRegion(p);
			Rectangle value2 = new Rectangle((int)Main.npc[p.talkNPC].position.X, (int)Main.npc[p.talkNPC].position.Y, Main.npc[p.talkNPC].width, Main.npc[p.talkNPC].height);
			if (!worldRegion.Intersects(value2) || p.chest != -1 || !Main.npc[p.talkNPC].active || p.tileEntityAnchor.InUse)
			{
				if (p.chest == -1) SoundEngine.PlaySound(11);
				p.SetTalkNPC(-1);
				Main.npcChatCornerItem = 0;
				Main.npcChatText = "";
			}
		}
		if (p.sign >= 0)
		{
			Rectangle worldRegion2 = TileReachCheckSettings.Simple.GetWorldRegion(p);
			try
			{
				Sign sign = Main.sign[p.sign];
				if (sign == null || !new Rectangle(sign.x * 16, sign.y * 16, 32, 32).Intersects(worldRegion2)) p.CloseSign();
			}
			catch
			{
				p.CloseSign();
			}
		}
		if (Main.editSign)
		{
			if (p.sign == -1) Main.editSign = false;
			else Main.InputTextSign();
		}
		else if (Main.editChest)
		{
			Main.InputTextChest();
			if (Main.player[Main.myPlayer].chest == -1) Main.editChest = false;
		}
	}
}
