using Microsoft.Xna.Framework;
using Terraria.Audio;
using Terraria.ID;

namespace Terraria.PortDiag;

// ABI 32 unit 3 `body_c` (plans/58, plans/player-unit-brief.md): the host side of
// rust/crates/terraria_rs/src/player/u3_body_c.rs. Presentation and service ids 203000..=203999 only; check the id, run it,
// set handled = true (an id nobody handles is a native failure: the entry is restored and runs managed).
internal static unsafe partial class PlayerBridge
{
	private const int Unit3SoundItem8 = 203000, Unit3SoundItem32 = 203001, Unit3SoundItem13 = 203002, Unit3SoundItem24 = 203003;
	private const int Unit3IsRope = 203100, Unit3PulleyCamera = 203101, Unit3MountFishronSpecial = 203102, Unit3MinecartOnTrack = 203103;

	static partial void PresentationUnit3(Player p, ref NativeNpcCommand c, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit3SoundItem8: SoundEngine.PlaySound(SoundID.Item8, p.position); handled = true; break;
			case Unit3SoundItem32: SoundEngine.PlaySound(SoundID.Item32, p.position); handled = true; break;
			case Unit3SoundItem13: SoundEngine.PlaySound(SoundID.Item13, p.position); handled = true; break;
			case Unit3SoundItem24: SoundEngine.PlaySound(SoundID.Item24, p.position); handled = true; break;
		}
	}

	static partial void ServiceUnit3(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case Unit3IsRope:
			{
				// pristine 26510-26518: IsRope(num36, num38 - 1) || IsRope(num36, num38 + 1), then IsRope(num36, num37).
				int x = c.Ints[1];
				bool a = WorldGen.IsRope(x, c.Ints[2]);
				bool b = !a && WorldGen.IsRope(x, c.Ints[3]);
				result->Ints[0] = a ? 1 : 0;
				result->Ints[1] = b ? 1 : 0;
				result->Ints[2] = WorldGen.IsRope(x, c.Ints[4]) ? 1 : 0;
				handled = true;
				break;
			}
			case Unit3PulleyCamera:
				// pristine 26541 / 26557 / 26581 / 26597 (one of them, when i1) and 26695-26696; local player only.
				if (c.Ints[1] != 0)
				{
					Main.cameraX = Main.cameraX + c.Floats[0] - c.Floats[1];
				}
				Main.cameraX += c.Floats[2] - c.Floats[3];
				Main.cameraX = MathHelper.Clamp(Main.cameraX, -32f, 32f);
				handled = true;
				break;
			case Unit3MountFishronSpecial:
			{
				bool v = p.MountFishronSpecial;
				result->BoolValue = (byte)(v ? 1 : 0);
				result->IntValue = v ? 1 : 0;
				handled = true;
				break;
			}
			case Unit3MinecartOnTrack:
			{
				bool v = Minecart.OnTrack(p.position, p.width, p.height, p.MinecartSettings);
				result->BoolValue = (byte)(v ? 1 : 0);
				result->IntValue = v ? 1 : 0;
				handled = true;
				break;
			}
		}
	}
}
