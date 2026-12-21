using System;
using System.Reflection;
using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// Plan 72 10b-8 (unit 60 `quick`): the host side of rust/crates/terraria_rs/src/player/u60_quick.rs (QuickBuff 960, QuickMount 961).
// Services 260100..=260108 and presentations 260020..=260022; each body is the pristine statement(s) named in the Rust unit.
internal static unsafe partial class PlayerBridge
{
	private static MethodInfo _qbBother, _qmMinecart, _qmMinecartSnap;

	private static MethodInfo PlayerMethod(ref MethodInfo cache, string name) => cache ??= typeof(Player).GetMethod(name, BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic);

	static partial void PresentationUnit60(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 260020: // QuickBuff's final PlaySound(legacySoundStyle, position); the style is the last used item's UseSound
			{
				var style = ID.ContentSamples.ItemsByType.TryGetValue(c.Ints[1], out Item sample) ? sample.UseSound : null;
				if (style != null) SoundEngine.PlaySound(style, p.position);
				handled = true;
				break;
			}
			case 260021: // QuickMount, FailedNoSpaceCount < 3: PlaySound(0, position) and DoFailedDismountDust
				SoundEngine.PlaySound(0, (int)p.position.X, (int)p.position.Y);
				p.mount.DoFailedDismountDust(p, c.Ints[1]);
				handled = true;
				break;
			case 260022: // QuickMount: PlaySound(item.UseSound, Center)
			{
				var style = ID.ContentSamples.ItemsByType.TryGetValue(c.Ints[1], out Item sample) ? sample.UseSound : null;
				if (style != null) SoundEngine.PlaySound(style, p.Center);
				handled = true;
				break;
			}
		}
	}

	static partial void ServiceUnit60(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 260100: // QuickBuff_ShouldBotherUsingThisBuff and the pet / collector's-edition filters of QuickBuff_ShouldUseItem
			{
				int btype = c.Ints[1], itemType = c.Ints[2];
				bool bother = (bool)PlayerMethod(ref _qbBother, "QuickBuff_ShouldBotherUsingThisBuff").Invoke(p, new object[] { btype });
				int bits = bother ? 1 : 0;
				if (Main.lightPet[btype] || Main.vanityPet[btype]) bits |= 2;
				if (p.whoAmI == Main.myPlayer && itemType == 603 && !Main.runningCollectorsEdition) bits |= 4;
				result->IntValue = bits;
				handled = true;
				break;
			}
			case 260101: result->IntValue = (int)p.mount.TryDismountWithResult(p); handled = true; break;
			case 260102: p.mount.Dismount(p, ignoreEffect: true); handled = true; break;
			case 260103: p.PlayerNoSpaceTeleport(); handled = true; break;
			case 260104: NetMessage.SendData(73, -1, -1, null, 4); handled = true; break;
			case 260105: SetBool(result, p.mount.CanMount(c.Ints[1], p)); handled = true; break;
			case 260106: PlayerMethod(ref _qmMinecart, "QuickMinecart").Invoke(p, null); handled = true; break;
			case 260107: SetBool(result, (bool)PlayerMethod(ref _qmMinecartSnap, "QuickMinecartSnap").Invoke(p, null)); handled = true; break;
			case 260108: SetBool(result, p.TryingToUseItem()); handled = true; break;
		}
	}
}
