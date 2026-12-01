// ABI 34 integration gate I6 (unit 35 `luck`) CALLs 652..655 (plans/58, the gate). Each runs one managed statement or body
// on the real Player object. The bodies named <Name>CSharp are the rewriter's managed copies (UpdateBiomes and
// UpdateSunScorch are hooked, so the CALL runs the copy directly, not the native wrapper). Dispatched from PlayerCalls.cs.
using System.Reflection;
using Terraria;
using Terraria.Net;

namespace Terraria.PortDiag;

internal static unsafe partial class PlayerBridge
{
	internal const int LuckCallTryRecalculatingTorchLuck = 652, LuckCallUpdateBiomesBody = 653, LuckCallUpdateSunScorchBody = 654, LuckCallSendLuckSync = 655;

	private static readonly MethodInfo _tryRecalculatingTorchLuck = typeof(Player).GetMethod("TryRecalculatingTorchLuck", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _updateBiomesCs = typeof(Player).GetMethod("UpdateBiomesCSharp", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
	private static readonly MethodInfo _updateSunScorchCs = typeof(Player).GetMethod("UpdateSunScorchCSharp", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);

	private static bool ExecuteLuckCall(Player p, int id)
	{
		switch (id)
		{
			case LuckCallTryRecalculatingTorchLuck:
				_tryRecalculatingTorchLuck.Invoke(p, null);
				InvalidateContext();
				return true;
			case LuckCallUpdateBiomesBody:
				_updateBiomesCs.Invoke(p, null);
				InvalidateContext();
				return true;
			case LuckCallUpdateSunScorchBody:
				_updateSunScorchCs.Invoke(p, null);
				InvalidateContext();
				return true;
			case LuckCallSendLuckSync:
				// NetMessage.SendData(134, -1, -1, null, whoAmI) (pristine 29299).
				NetMessage.SendData(134, -1, -1, null, p.whoAmI);
				return true;
			default:
				return false;
		}
	}
}
