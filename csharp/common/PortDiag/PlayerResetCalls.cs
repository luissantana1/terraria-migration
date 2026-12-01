// ABI 34 integration gate I3 (unit 29 `reset`, ResetEffects) CALLs 635..639 (plans/58, the gate). Each runs one managed
// statement of ResetEffects on the real objects, with the arguments of the pristine statement. Dispatched from
// PlayerCalls.cs ExecuteCall, before the reflected range.
using Terraria;
using Terraria.Audio;
using Terraria.GameContent.Creative;

namespace Terraria.PortDiag;

internal static unsafe partial class PlayerBridge
{
	internal const int ResetCallFarPlacementEnabled = 635, ResetCallPlaySoundTile = 636, ResetCallPortableStoolReset = 637,
		ResetCallMinecartSettingsDefault = 638, ResetCallMountCheckBuff = 639;

	private static bool ExecuteResetCall(Player p, int id, ref NativeNpcCommand c, NativePlayerHostResult* result)
	{
		int a1 = c.Ints[1], a2 = c.Ints[2], a3 = c.Ints[3];
		switch (id)
		{
			case ResetCallFarPlacementEnabled:
			{
				// pristine 18933-18934: CreativePowerManager.Instance.GetPower<FarPlacementRangePower>(); GetIsUnlocked() && IsEnabledForPlayer(whoAmI).
				var power = CreativePowerManager.Instance.GetPower<CreativePowers.FarPlacementRangePower>();
				SetBool(result, power.GetIsUnlocked() && power.IsEnabledForPlayer(p.whoAmI));
				return true;
			}
			case ResetCallPlaySoundTile:
				// SoundEngine.PlaySound(type, x, y, style) (the int-position overload): a1 = type, a2 = x, a3 = y, ints[4] = style.
				SoundEngine.PlaySound(a1, a2, a3, c.Ints[4]);
				return true;
			case ResetCallPortableStoolReset:
				// portableStoolInfo.Reset() (DataStructures/PortableStoolUsage.cs): the field is a struct, reset in place.
				p.portableStoolInfo.Reset();
				return true;
			case ResetCallMinecartSettingsDefault:
				// MinecartSettings = Minecart.Customization.Default (Minecart.cs 29).
				p.MinecartSettings = Minecart.Customization.Default;
				return true;
			case ResetCallMountCheckBuff:
				// mount.CheckMountBuff(this) (Mount.cs 5341): it may dismount or change this player's buffs.
				p.mount.CheckMountBuff(p);
				InvalidateContext();
				return true;
			default:
				return false;
		}
	}
}
