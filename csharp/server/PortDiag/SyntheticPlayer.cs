// MIGRATION ORACLE: a scripted player for the headless server.
//
// The recorded run has no clients, so no player is ever active. Every player-gated function
// (Player.Hurt, pick swings, inventory, and the rest) is therefore unreachable, and the oracle
// cannot verify it. This file activates one player in a fixed slot, from a fixed state, so the
// player code runs under the same deterministic clock as everything else.
//
// It has no input: a client would send input over the net, and the server has none. The player
// stands still unless the oracle moves it, so the run stays reproducible.
//
// Env: SYNTH_PLAYER=0 leaves the slot inactive, which restores the pre-player baseline.
using System;
using Microsoft.Xna.Framework;

namespace Terraria.PortDiag;

public static class SyntheticPlayer
{
	/// The slot the scripted player occupies. Slot 0 is the server's default `myPlayer`, so it is
	/// the one the game's own local-player code reads.
	public const int Slot = 0;

	/// The scripted defense, applied before each scripted hit. Non-zero so that the defense term of
	/// `CalculateDamagePlayersTake` is exercised: at 0 the term vanishes, and a mutation to it would
	/// go unseen.
	public const int Defense = 11;

	private static bool _activated;

	/// Whether the scripted player is wanted for this run. On by default, since the player is the
	/// point of the oracle's player coverage; `SYNTH_PLAYER=0` restores the no-player baseline.
	public static bool Wanted => Environment.GetEnvironmentVariable("SYNTH_PLAYER") != "0";

	/// Make the player active, once. Called from `Oracle.Activity` at a fixed tick.
	public static void Activate()
	{
		if (_activated || !Wanted)
		{
			return;
		}
		_activated = true;
		Player p = Main.player[Slot];
		p.whoAmI = Slot;
		p.name = "PortDiag";
		p.active = true;
		p.dead = false;
		p.statLifeMax = 200;
		p.statLife = 200;
		p.statManaMax = 20;
		p.statMana = 20;
		p.position = new Vector2(Main.spawnTileX * 16, (Main.spawnTileY - 3) * 16);
		p.velocity = Vector2.Zero;
		Console.WriteLine("[ORACLE] synthetic player active in slot " + Slot + " at " + p.position);
	}
}
