using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.GameContent.Achievements;

namespace Terraria.PortDiag;

// ABI 35 phase D audit (plans/player-abi35-brief.md, "D: audit"): the CALLs that split whole Player bodies. Each is one read of
// other objects (a getter) or one managed statement; the logic around them is native (rust/crates/terraria_rs/src/player/).
// CALLs 842..847 (player.rs PLAYER_CALL_SPECTATE_CLOSEST .. PLAYER_CALL_TP_MAP_MAXQ).
internal static unsafe partial class PlayerBridge
{
	internal const int AuditCallFirst = 842, AuditCallLast = 848;

	private static readonly MethodInfo _closestSpectatable = typeof(Player).GetMethod("ClosestSpectatablePlayerTo", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public, null, new[] { typeof(Vector2) }, null);
	private static readonly MethodInfo _findItemAudit = typeof(Player).GetMethod("FindItem", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public, null, new[] { typeof(int) }, null);

	private static bool ExecuteAuditCall(Player p, int id, ref NativeNpcCommand c, NativePlayerHostResult* result)
	{
		switch (id)
		{
			case 842:
				// SpectateNextClosestPlayer's argument: ClosestSpectatablePlayerTo(SpectatingCameraPosition) (pristine 17288).
				result->Ints[0] = (int)_closestSpectatable.Invoke(p, new object[] { p.SpectatingCameraPosition });
				return true;
			case 843:
			{
				// AutoFinchStaff (pristine 37883): FindItem(4281); the buff type of that item, or -1.
				int num = (int)_findItemAudit.Invoke(p, new object[] { 4281 });
				result->Ints[0] = num != -1 ? p.inventory[num].buffType : -1;
				return true;
			}
			case 844:
				// HardcoreDeathPenalty: the survived penalty's progression event (pristine 39161-39171).
				AchievementsHelper.NotifyProgressionEvent(35);
				return true;
			case 845:
				result->Floats[0] = Main.BlackFadeDist;
				return true;
			case 846:
				// UpdateSceneMetrics() (pristine 16797): the owner's scan, then UpdateBiomes (entry 570) runs natively.
				p.UpdateSceneMetrics();
				InvalidateContext();
				return true;
			case 848:
				// UnbreakableWallScan.NetModule.BroadcastChange(this) (pristine 28863).
				Terraria.GameContent.UnbreakableWallScan.NetModule.BroadcastChange(p);
				return true;
			case 847:
				// Teleport's map part (pristine 37838-37846): Main.mapTime >= 5, maxQ, renderNow.
				if (Main.mapTime < 5) Main.mapTime = 5;
				Main.maxQ = true;
				Main.renderNow = true;
				return true;
			default:
				return false;
		}
	}
}
