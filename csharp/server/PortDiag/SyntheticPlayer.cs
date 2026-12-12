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
using Terraria.ID;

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
	public static bool Wanted => PortDiagEnv.Get("SYNTH_PLAYER") != "0";

	/// Env `SNAP_ITEM_FIXTURE=1` (plan 70 8d1 part 0): the scripted player carries items in the lists of the snapshot's item table
	/// (inventory, armour, dye, trash and a loadout) and a bow with arrows, so the item rows and the hotbar count are not empty. Off by
	/// default: the default oracle player holds nothing, so the sweep's item rows are all empty then.
	private static void GiveSnapshotFixtureItems(Player p)
	{
		Give(p, ItemID.Torch, 0, 50);
		Give(p, ItemID.LesserHealingPotion, 1, 5);
		Give(p, ItemID.WoodenArrow, 2, 100);
		Give(p, ItemID.WoodenBow, 3, 1);
		Give(p, ItemID.DirtBlock, 4, 999);
		p.armor[0] = Make(ItemID.IronHelmet);
		p.armor[1] = Make(ItemID.IronChainmail);
		p.dye[0] = Make(ItemID.RedDye);
		p.trashItem = Make(ItemID.Gel, 10);
		p.Loadouts[1].Armor[0] = Make(ItemID.IronHelmet);
		p.Loadouts[2].Dye[0] = Make(ItemID.RedDye);
	}

	private static void Give(Player p, int type, int slot, int stack)
	{
		p.inventory[slot] = Make(type, stack);
	}

	private static Item Make(int type, int stack = 1)
	{
		var item = new Item();
		item.SetDefaults(type);
		item.stack = stack;
		return item;
	}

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
		if (PortDiagEnv.Get("SNAP_ITEM_FIXTURE") == "1") GiveSnapshotFixtureItems(p);
		Console.WriteLine("[ORACLE] synthetic player active in slot " + Slot + " at " + p.position);
	}
}
