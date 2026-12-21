using System;
using System.Reflection;
using Terraria.Audio;
using Terraria.DataStructures;
using Terraria.GameInput;
using Terraria.GameContent.UI;

namespace Terraria.PortDiag;

// Plan 72 10b-8 part 4 (unit 61 `misc`): the host side of rust/crates/terraria_rs/src/player/u61_misc.rs (QuickGrapple 976,
// WOFTongue 977, PurgeDD2EnergyCrystals 978). Services 261100-261120, presentation 261020.
internal static unsafe partial class PlayerBridge
{
	private static FieldInfo _quickGrappleCooldown;
	private static MethodInfo _grabItemsManaged;

	static partial void PresentationUnit61(Player p, ref NativeNpcCommand c, ref bool handled)
	{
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
			case 261130:
			{
				// GrabItems(i): the world-item pump runs it (ItemBridge.RunGrab); when it declines, the managed body runs.
				if (!ItemBridge.RunGrab(p, c.Ints[1]))
				{
					_grabItemsManaged ??= typeof(Player).GetMethod("GrabItemsCSharp", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
					_grabItemsManaged.Invoke(p, new object[] { c.Ints[1] });
				}
				handled = true;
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
