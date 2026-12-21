using System;
using System.Reflection;
using Terraria.Audio;
using Terraria.DataStructures;
using Microsoft.Xna.Framework;
using Terraria.GameContent;
using Terraria.Graphics.Shaders;
using Terraria.GameInput;
using Terraria.GameContent.UI;

namespace Terraria.PortDiag;

// Plan 72 10b-8 part 4 (unit 61 `misc`): the host side of rust/crates/terraria_rs/src/player/u61_misc.rs (QuickGrapple 976,
// WOFTongue 977, PurgeDD2EnergyCrystals 978). Services 261100-261120, presentation 261020.
internal static unsafe partial class PlayerBridge
{
	private static FieldInfo _quickGrappleCooldown;

	static partial void PresentationUnit61(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		if (c.Ints[0] == 261025)
		{
			// UpdateMinionTarget's stardust guardian dust (pristine 57834-57850), verbatim.
			Vector2 minionRestTargetPoint = p.MinionRestTargetPoint;
			float num = (float)p.miscCounter / 150f;
			float num2 = MathF.PI * 2f / 3f;
			for (int i = 0; i < 3; i++)
			{
				int num3 = Dust.NewDust(minionRestTargetPoint, 0, 0, 135, 0f, 0f, 100, default, 1.5f);
				Main.dust[num3].noGravity = true;
				Main.dust[num3].velocity = Vector2.Zero;
				Main.dust[num3].noLight = true;
				Main.dust[num3].position = minionRestTargetPoint + (num * (MathF.PI * 2f) + num2 * (float)i).ToRotationVector2() * 4f;
				Main.dust[num3].shader = GameShaders.Armor.GetSecondaryShader(p.cPet, p);
			}
			handled = true;
			return;
		}
		if (c.Ints[0] == 261020)
		{
			// WOFTongue: SoundEngine.PlaySound(4, (int)npc.position.X, (int)npc.position.Y, 10)
			SoundEngine.PlaySound(4, c.Ints[1], c.Ints[2], 10);
			handled = true;
		}
	}

	static partial void ServiceUnit61(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 261100:
			{
				// QuickGrapple's shared-input gate (pristine 6296-6303). Bits: 1 shared, 2 blocked, 4 UsingGamepad.
				int bits = PlayerInput.UsingGamepad ? 4 : 0;
				if (PlayerInput.GrappleAndInteractAreShared)
				{
					bits |= 1;
					_quickGrappleCooldown ??= typeof(Player).GetField("_quickGrappleCooldown", BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic);
					int cooldown = (int)_quickGrappleCooldown.GetValue(p);
					if (p.CanTogglePanControlModeWithInteract() || Main.HoveringOverAnNPC || Main.SmartInteractShowingGenuine || Main.SmartInteractShowingFake || (cooldown > 0 && !Main.mapFullscreen) || (WiresUI.Settings.DrawToolModeUI && PlayerInput.UsingGamepad))
						bits |= 2;
				}
				result->IntValue = bits;
				handled = true;
				break;
			}
			case 261101:
				SetBool(result, p.mount.DismountOnItemUse && p.mount.CanDismount(p) && !p.cursed);
				handled = true;
				break;
			case 261102:
				p.UpdateBlacklistedTilesForGrappling();
				handled = true;
				break;
			case 261110:
				result->IntValue = Main.wofNPCIndex;
				result->Ints[0] = Main.UnderworldLayer;
				result->Ints[1] = Main.MaxWorldViewSize.X;
				handled = true;
				break;
			case 261111:
				result->IntValue = Main.npc[c.Ints[1]].GetAttackDamage_ScaledByDifficulty(50f);
				handled = true;
				break;
			case 261112:
				p.Hurt(PlayerDeathReason.LegacyDefault(), c.Ints[1], c.Ints[2]);
				handled = true;
				break;
			case 261113:
				p.KillMe(PlayerDeathReason.ByOther(c.Ints[1]), 1000.0, 0);
				handled = true;
				break;
			case 261140:
			{
				// UpdatePetLight's table tests (pristine 17434, 17436): bit 1 = neither a vanity nor a light pet, bit 2 = the collector's item.
				int btype = c.Ints[1], itemType = c.Ints[2], bits = 0;
				if (!Main.vanityPet[btype] && !Main.lightPet[btype]) bits |= 1;
				if (itemType == 603 && !Main.runningCollectorsEdition) bits |= 2;
				result->IntValue = bits;
				handled = true;
				break;
			}
			case 261150: PortalHelper.TryGoingThroughPortals(p); handled = true; break;
			case 261160:
			{
				// UpdateMinionTarget: the attack target is kept when it can be chased and is within 3000 of the player (pristine 57825).
				NPC n = Main.npc[c.Ints[1]];
				SetBool(result, n.CanBeChasedBy(p) && !(n.Hitbox.Distance(p.Center) > 3000f));
				handled = true;
				break;
			}
			case 261130:
			{
				// GrabItems(i): the world-item pump runs it (ItemBridge.RunGrab). When it declines or fails, the service is left
				// unhandled, so this native entry fails as a whole: PlayerBridge restores the record and the hook's managed
				// GrabItemsCSharp runs exactly once (not from inside the pump, where a later failure would run it a second time).
				handled = ItemBridge.RunGrab(p, c.Ints[1]);
				break;
			}
			case 261120:
				// PurgeDD2EnergyCrystals' first two statements (pristine 31753-31760).
				if (p.trashItem.type == 3822) p.trashItem.TurnToAir();
				if (Main.myPlayer == p.whoAmI && Main.mouseItem.type == 3822) Main.mouseItem.TurnToAir();
				handled = true;
				break;
		}
	}
}
