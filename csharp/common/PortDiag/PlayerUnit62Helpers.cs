using Microsoft.Xna.Framework;
using Terraria.GameContent.Drawing;

namespace Terraria.PortDiag;

// Plan 72 10b-8 part 6 (the id block of unit 62): the host side of rust/crates/terraria_rs/src/player/u62_helpers.rs, the sitting,
// sleeping and shimmer helper updates run inline in the body. Services 262000..=262004.
internal static unsafe partial class PlayerBridge
{
	static partial void ServiceUnit62(Player p, ref NativeNpcCommand c, NativePlayerHostResult* result, ref bool handled)
	{
		switch (c.Ints[0])
		{
			case 262000: // GetNextPlayerStackIndexInCoords of Main.sittingManager (ints[1] 0) or Main.sleepingManager (1)
				result->IntValue = (c.Ints[1] == 0 ? Main.sittingManager : Main.sleepingManager).GetNextPlayerStackIndexInCoords(new Point(c.Ints[2], c.Ints[3]));
				handled = true;
				break;
			case 262001: // AddPlayerAndGetItsStackedIndexInCoords(whoAmI, coords, out index)
			{
				(c.Ints[1] == 0 ? Main.sittingManager : Main.sleepingManager).AddPlayerAndGetItsStackedIndexInCoords(c.Ints[2], new Point(c.Ints[3], c.Ints[4]), out int index);
				result->IntValue = index;
				handled = true;
				break;
			}
			case 262002: NPC.RedHatSkeletron(c.Ints[1]); handled = true; break;
			case 262003: SetBool(result, NPC.AnyDanger(quickBossNPCCheck: true)); handled = true; break;
			case 262004:
				ParticleOrchestrator.BroadcastOrRequestParticleSpawn(ParticleOrchestraType.ShimmerTownNPC, new ParticleOrchestraSettings { PositionInWorld = p.Bottom });
				handled = true;
				break;
		}
	}
}
