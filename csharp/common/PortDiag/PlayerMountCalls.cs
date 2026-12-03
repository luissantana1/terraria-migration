using System;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria;
using Terraria.Audio;
using Terraria.GameContent.Achievements;
using Terraria.ID;

namespace Terraria.PortDiag;

// ABI 42 unit 55 (mount; plans/61 unit 44c): the native bodies of Mount.Dismount, SetMount, TryDismount, CheckMountBuff and
// TryEarlyDismount are in rust/crates/terraria_rs/src/player/u55_mount.rs. The rewriter mode `mount-unit-boundaries` wraps
// the managed methods to the RunMount* hooks below, which run the native entry when the mount is the player's own
// (`mountedPlayer.mount == this`), and CALL 861 runs the host's part of those bodies (one op per call, in pristine order).
internal static class MountCall
{
	internal const int Fx = 861;
	internal const int FxStopPetting = 0, FxSpawnDust = 1, FxShadows = 2, FxPalChilletSound = 3, FxAchievement = 4;
}

internal static unsafe partial class PlayerBridge
{
	internal const int MountCallFirst = 861, MountCallLast = 861;

	private static Action<Mount, Player, bool> _mountDoSpawnDust;

	private static bool ExecuteMountCall(Player p, int id, ref NativeNpcCommand c, NativePlayerHostResult* result)
	{
		if (id != MountCall.Fx) return false;
		switch (c.Ints[1])
		{
			case MountCall.FxStopPetting:
				if (p.petting.isPetting && p.petting.mount) p.StopPettingAnimal();
				return true;
			case MountCall.FxSpawnDust:
				if (_mountDoSpawnDust == null)
				{
					MethodInfo m = typeof(Mount).GetMethod("DoSpawnDust", BindingFlags.Instance | BindingFlags.NonPublic | BindingFlags.Public);
					_mountDoSpawnDust = (Action<Mount, Player, bool>)Delegate.CreateDelegate(typeof(Action<Mount, Player, bool>), m);
				}
				_mountDoSpawnDust(p.mount, p, c.Ints[2] != 0);
				return true;
			case MountCall.FxShadows:
				for (int i = 0; i < p.shadowPos.Length; i++)
				{
					p.shadowPos[i].X += c.Floats[0];
					p.shadowPos[i].Y += c.Floats[1];
					p.shadowPos[i].X -= c.Floats[2];
					p.shadowPos[i].Y -= c.Floats[3];
				}
				return true;
			case MountCall.FxPalChilletSound:
				SoundEngine.PlaySound(SoundID.PalChillet, p.Center);
				return true;
			case MountCall.FxAchievement:
				AchievementsHelper.NotifyProgressionEvent(c.Ints[2]);
				return true;
			default:
				return false;
		}
	}

	// ---------------------------------------------------------------------------------------------------------------
	// The hooks of the Mount wrappers. Native only for the player's own mount; any other (a Mount object not on that
	// player) runs managed and counts as managed.

	private static bool OwnMount(Mount mount, Player p) => p != null && p.mount == mount;

	internal static void RunMountVoid(Mount mount, Player p, int entry, Action<Player> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); managed(p); return; }
		NativeNpcCommand args = default;
		if (!OwnMount(mount, p)) { _managed[entry]++; managed(p); return; }
		if (!TryEntry(p, entry, ref args, out _)) managed(p);
	}

	internal static void RunMountVoidBool(Mount mount, Player p, int entry, bool a, Action<Player, bool> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); managed(p, a); return; }
		NativeNpcCommand args = default;
		args.Ints[0] = a ? 1 : 0;
		if (!OwnMount(mount, p)) { _managed[entry]++; managed(p, a); return; }
		if (!TryEntry(p, entry, ref args, out _)) managed(p, a);
	}

	internal static void RunMountVoidIntPlayer(Mount mount, int a, Player p, int entry, Action<int, Player> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); managed(a, p); return; }
		NativeNpcCommand args = default;
		args.Ints[0] = a;
		if (!OwnMount(mount, p)) { _managed[entry]++; managed(a, p); return; }
		if (!TryEntry(p, entry, ref args, out _)) managed(a, p);
	}

	internal static bool RunMountRetBool(Mount mount, Player p, int entry, Func<Player, bool> managed)
	{
		if (!PortDiagEnv.PlayerLive) { CountOff(entry); return managed(p); }
		NativeNpcCommand args = default;
		if (!OwnMount(mount, p)) { _managed[entry]++; return managed(p); }
		if (!TryEntry(p, entry, ref args, out NativeNpcCommand done)) return managed(p);
		return done.Ints[0] != 0;
	}
}
