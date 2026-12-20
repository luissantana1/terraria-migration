using System.Reflection;
using Microsoft.Xna.Framework;
using ReLogic.Utilities;
using Terraria;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.Enums;
using Terraria.GameContent;
using Terraria.ID;
using Terraria.Net;

namespace Terraria.PortDiag;

// ABI 35 unit 40 (teleport) CALLs 819..825 (plans/58, plans/player-abi35-brief.md). The native bodies are in
// rust/crates/terraria_rs/src/player/u40_teleport.rs. Each CALL runs one managed statement of Teleport or Shellphone_Spawn on
// the real Player, in pristine order. Reflection reaches the private members of Player.
internal static class TeleportCall
{
	internal const int TpFunky = 819, TpEffectEntry = 820, TpPressure = 821, TpSounds = 822, TpCamera = 823, TpEffectExit = 824, TeleportNet = 825, TeleWorldFlags = 826;
	// Step 1d part 7 (presentation, deferred): the dust of UpdateTeleportVisuals; the state part is native (u1_body_a.rs).
	internal const int TeleportDust = 862;
}

internal static unsafe partial class PlayerBridge
{
	internal const int TeleportCallFirst = 819, TeleportCallLast = 826;

	private static readonly MethodInfo _biomesFadeTp = typeof(Player).GetMethod("UpdateBiomesIfMovedEnoughForBlackFade", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);

	/// UpdateTeleportVisuals' dust (pristine Player.cs 16727), for the styles that draw: 0, 1, 4 and 9. The state write and
	/// the decrement are native; the payload is style (i1), lastPortalColorIndex (i2), lastTeleportPylonStyleUsed (i3) and
	/// teleportTime at the dust (f0). The rolls are drawn here, as the handler drew them.
	private static void ExecuteTeleportDust(Player p, ref NativeNpcCommand c)
	{
		int style = c.Ints[1], portal = c.Ints[2], pylon = c.Ints[3];
		float teleportTime = c.Floats[0];
		if (style == 0)
		{
			if ((float)Main.rand.Next(100) <= 100f * teleportTime * 2f)
			{
				int num = Dust.NewDust(new Vector2(p.getRect().X, p.getRect().Y), p.getRect().Width, p.getRect().Height, 159);
				Main.dust[num].scale = teleportTime * 1.5f;
				Main.dust[num].noGravity = true;
				Main.dust[num].velocity *= 1.1f;
			}
		}
		else if (style == 1)
		{
			if ((float)Main.rand.Next(100) <= 100f * teleportTime)
			{
				int num = Dust.NewDust(new Vector2(p.getRect().X, p.getRect().Y), p.getRect().Width, p.getRect().Height, 164);
				Main.dust[num].scale = teleportTime * 1.5f;
				Main.dust[num].noGravity = true;
				Main.dust[num].velocity *= 1.1f;
			}
		}
		else if (style == 4)
		{
			if ((float)Main.rand.Next(100) <= 100f * teleportTime)
			{
				Dust obj = Main.dust[Dust.NewDust(p.position, p.width, p.height, 263)];
				obj.color = PortalHelper.GetPortalColor(portal);
				obj.noLight = true;
				obj.noGravity = true;
				obj.scale = 1.2f;
				obj.fadeIn = 0.4f;
			}
		}
		else if (style == 9)
		{
			Rectangle hitbox = p.Hitbox;
			hitbox.Inflate(5, 5);
			if ((float)Main.rand.Next(100) <= 100f * teleportTime)
			{
				TeleportPylonsSystem.SpawnInWorldDust(pylon, hitbox);
			}
		}
		InvalidateContext();
	}

	private static bool ExecuteTeleportCall(Player p, int id, ref NativeNpcCommand c, NativePlayerHostResult* result)
	{
		int a1 = c.Ints[1], a2 = c.Ints[2];
		Vector2 f01 = new Vector2(c.Floats[0], c.Floats[1]);
		switch (id)
		{
			case TeleportCall.TeleportDust:
				ExecuteTeleportDust(p, ref c);
				return true;
			case TeleportCall.TpFunky:
				p._funkytownAchievementCheckCooldown = 100;
				return true;
			case TeleportCall.TpEffectEntry:
				// Main.TeleportEffect(getRect(), Style, extraInfo2, num, TeleportationSide.Entry, newPos) (pristine 37800).
				Main.TeleportEffect(p.getRect(), a1, a2, c.Floats[0], TeleportationSide.Entry, new Vector2(c.Floats[1], c.Floats[2]));
				InvalidateContext();
				return true;
			case TeleportCall.TpPressure:
				PressurePlateHelper.UpdatePlayerPosition(p);
				InvalidateContext();
				return true;
			case TeleportCall.TpSounds:
				SoundEngine.PlaySound(SoundID.Item6, new Vector2(c.Floats[0], c.Floats[1]));
				SoundEngine.PlaySound(SoundID.Item6, new Vector2(c.Floats[2], c.Floats[3]));
				return true;
			case TeleportCall.TpCamera:
			{
				// if (whoAmI == Main.myPlayer) StartCameraTransitionForPlayerTeleport(vector, 0.1f, delay) (pristine 37800-37850).
				// The biome fade (UpdateBiomesIfMovedEnoughForBlackFade) and the map part are CALLs 845..847 (native order).
				// The camera is the client's: skipped on a dedicated host (no Lighting engine; 10b-0a).
				if (Main.myPlayer != p.whoAmI || Main.dedServ) return true;
				Vector2 vector = new Vector2(c.Floats[0], c.Floats[1]);
				Main.StartCameraTransitionForPlayerTeleport(vector, 0.1f, a1);
				InvalidateContext();
				return true;
			}
			case TeleportCall.TpEffectExit:
				Main.TeleportEffect(p.getRect(), a1, a2, c.Floats[0], TeleportationSide.Exit, new Vector2(c.Floats[1], c.Floats[2]));
				InvalidateContext();
				return true;
			case TeleportCall.TeleportNet:
				// if (Main.netMode == 2): RemoteClient.CheckSection(whoAmI, position); SendData(65, ..., newPos.X, newPos.Y, style[, 1]).
				if (Main.netMode == 2)
				{
					RemoteClient.CheckSection(p.whoAmI, p.position);
					if (a2 == 0)
					{
						NetMessage.SendData(65, -1, -1, null, 0, p.whoAmI, c.Floats[0], c.Floats[1], a1);
					}
					else
					{
						NetMessage.SendData(65, -1, -1, null, 0, p.whoAmI, c.Floats[0], c.Floats[1], a1, 1);
					}
				}
				return true;
			case TeleportCall.TeleWorldFlags:
			{
				// The world flags of the teleport search (teleport_search.rs WorldFlags).
				int bits = 0;
				if (NPC.downedPlantBoss) bits |= 1;
				if (NPC.downedBoss3) bits |= 2;
				if (Main.dualDungeonsSeed) bits |= 4;
				if (WorldGen.Skyblock.lowTiles) bits |= 8;
				result->Ints[0] = bits;
				return true;
			}
			default:
				return false;
		}
	}
}
