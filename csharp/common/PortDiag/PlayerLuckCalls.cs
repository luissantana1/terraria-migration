// ABI 34 integration gate I6 (unit 35 `luck`) CALLs 652..655 (plans/58, the gate). Each runs one managed statement or body
// on the real Player object. The bodies named <Name>CSharp are the rewriter's managed copies (UpdateBiomes and
// UpdateSunScorch are hooked, so the CALL runs the copy directly, not the native wrapper). Dispatched from PlayerCalls.cs.
using System.Reflection;
using Terraria;
using Terraria.Net;

namespace Terraria.PortDiag;

internal static unsafe partial class PlayerBridge
{
	internal const int LuckCallSendLuckSync = 655; // 652 retired (I9 decision 1, native torch part); 653 and 654 retired (I6b)


	private static bool ExecuteLuckCall(Player p, int id)
	{
		switch (id)
		{
			case LuckCallSendLuckSync:
				// NetMessage.SendData(134, -1, -1, null, whoAmI) (pristine 29299).
				NetMessage.SendData(134, -1, -1, null, p.whoAmI);
				return true;
			default:
				return false;
		}
	}
}
