using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.GameContent.Events;
using Terraria.ID;
using Terraria.Utilities;
using Terraria.WorldBuilding;

namespace Terraria.PortDiag;

// NPC AI style 109 (Dark Mage): the host half of rust/crates/terraria_rs/src/npc/ai_109.rs. Presentation ids
// 10900..10904, services 10900..10903. Bodies are the pristine AI_109_DarkMage code, `this` as `npc`.
internal static unsafe partial class NpcBridge
{
	static partial void PresentationStyle109(NPC npc, ref NativeNpcCommand c, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 10900 || id > 10999) return;
		switch (id)
		{
			case 10900:
				DelegateMethods.v3_1 = new Vector3(0.3f, 0.05f, 0.45f) * 1.5f;
				Utils.PlotTileLine(npc.Top, npc.Bottom, npc.width, DelegateMethods.CastLightOpen);
				break;
			case 10901:
				SoundEngine.PlayTrackedSound(SoundID.DD2_DarkMageSummonSkeleton, npc.Center);
				break;
			case 10902:
				SoundEngine.PlayTrackedSound(SoundID.DD2_DarkMageCastHeal, npc.Center);
				break;
			case 10903:
				SoundEngine.PlayTrackedSound(SoundID.DD2_EtherianPortalSpawnEnemy, npc.Center);
				break;
			case 10904:
			{
				float num16 = c.Floats[0];
				Dust dust = Dust.NewDustDirect(npc.position, npc.width, npc.height, 27, npc.velocity.X * 1f, 0f, 100);
				dust.scale = 0.55f;
				dust.fadeIn = 0.7f;
				dust.velocity *= 0.1f * num16;
				dust.velocity += npc.velocity;
				break;
			}
			default:
				return;
		}
		handled = true;
	}

	static partial void ServiceStyle109(NPC npc, ref NativeNpcCommand c, ref NativeNpcHostResult result, ref bool handled)
	{
		int id = c.Ints[0];
		if (id < 10900 || id > 10999) return;
		switch (id)
		{
			case 10900:
				DD2Event.RaiseGoblins(npc, npc.Center);
				InvalidateContext();
				break;
			case 10901:
				if (WorldUtils.Find(new Vector2(npc.Center.X + (float)(npc.direction * 240), npc.Center.Y).ToTileCoordinates(), Searches.Chain(new Searches.Down(50), new Terraria.WorldBuilding.Conditions.IsSolid()), out var result2))
				{
					Projectile.NewProjectile(npc.GetSpawnSource_ForProjectile(), result2.ToWorldCoordinates(8f, 0f), Vector2.Zero, 674, 0, 0f, Main.myPlayer);
				}
				break;
			case 10902:
				result.BoolValue = B(DD2Event.CanRaiseGoblinsHere(npc.Center));
				break;
			case 10903:
				NPCUtils.TargetClosestOldOnesInvasion(npc);
				break;
			default:
				return;
		}
		handled = true;
	}
}
