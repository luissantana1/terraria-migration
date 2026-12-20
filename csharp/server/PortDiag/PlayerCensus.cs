// N32-012 (plans/58-player-module-roadmap.md): the player census, `PLAYER_CENSUS=1`.
//
// The headless oracle's synthetic player (SyntheticPlayer.cs, slot 0) is a remote player: Main.myPlayer is 255, so
// ResetControls and the local-input block never run for it, and its controls keep whatever value they were given. This
// script sets them directly, every tick, from Oracle.Activity (before UpdatePlayers), over a fixed schedule, so the
// movement and Update paths run: walking, running, jumps, slopes and stairs, platforms, a long fall, a grappling hook,
// spikes, a rope, a double jump, wings, the flying carpet, a dash, water, lava (immune), honey, shimmer, and a death and
// respawn.
//
// It builds its own arena at runtime, in the oracle's world copy only (the oracle never saves: autoSave is off and the
// run ends through Environment.Exit): a box of the sky beside spawn is cleared and gets a floor, a ceiling for the hook,
// a rope, a ramp with slopes and half bricks, stairs, a spike patch, a platform row and four liquid pools. Everything is tick-keyed, so the run
// is reproducible; each phase starts by teleporting the player to a fixed spot with zero velocity, so one phase's outcome
// cannot shift the next one's start.
//
// Remote-player limits of the server (pristine behaviour, not the script's), and what the script does instead, as a
// client's packets would: QuickGrapple runs only for the local player and the server cannot spawn or latch a remote
// owner's hook, so the hook arrives as MessageBuffer case 27 does, already latched (ai[0] = 2); a dead remote player is
// only respawned by its client, so the script calls Spawn itself; the Shimmer buff is given by the local player to
// itself, so the script adds it. Still out of reach on the server: the input block, touch damage (ApplyTouchDamage),
// cracked brick / ice breaking, the shimmer unstuck helpers (all inside `Main.myPlayer == whoAmI` blocks), wind, mounts.
//
// ABI 33 (N33-001) adds item phases after the movement phases. Almost all of ItemCheck's item use runs only for its
// owner (`whoAmI == Main.myPlayer`: ItemCheck_OwnerOnlyCode, the shoot, the melee hits, mining, placement, buckets,
// wires), which a dedicated server never is. So during the item phases the script plays the synthetic player's own
// client for the duration of its ItemCheckWrapped call only (PlayerBridge.ItemUseScope, around the native and the
// managed path alike): Main.myPlayer is the synthetic slot, and the mouse and Player.tileTargetX/Y point at the phase's
// target. Everything else in the tick (Update, the input block, projectiles, NPCs, net) still sees the remote player.
// The item phases give the player one item each (inventory slot 0, selected) plus ammo, mana, a target NPC, a block or a
// wall as needed, pulse controlUseItem (or hold it for channelled items), and report what happened (`seen=`: anim,
// shot, hitNpc, manaUsed, ammoUsed, stackUsed, healed, placed, mined, wallHit, minion, buff, bucket, wire). A yoyo is not
// among them: its throw ends in AchievementsHelper, which needs Main.Achievements (null on a dedicated server).
//
// ABI 34 (N34-001) adds buff, equipment and regen phases after the item phases. The synthetic player stays a remote
// player there (no owner scope): Update runs ResetEffects, UpdateBuffs, UpdateEquips, UpdateArmorSets, the luck and the
// regen for every player, so their remote paths run as they would on a server. The phases wear fourteen armor sets in
// turn (set bonuses), two batches of seven accessories (slots 3..9; 8 and 9 stay locked outside expert / master mode, so
// the last two of each batch exercise the locked-slot path) plus a vanity accessory, a batch of potion buffs (Lucky among
// them), a batch of debuffs (fire, poison, bleeding, ichor, ...) and low life and mana with regen gear. A remote player's
// buff timers do not run down on a server (only the owner decrements them), so each phase clears its buffs at the end.
// Seen flags: `set:<Benefit>` (the complete set's ArmorSetBonuses.Benefits method), `defense`, `noFall`, `noKB`,
// `pStone`, `lifeforce`, `luck` (only the owner sets luckPotion, so not on a server), `moveBoost`, `dot` (life lost to debuffs), `lifeRegen`, `manaRegen`, and the debuff
// flags `onFire`, `poisoned`, `bleed`, `ichor`, `slow`, `chilled`.
//
// Report at exit: `[PLAYER-CENSUS] entries native/managed/failures: ...` (every hooked entry, both arms: without
// PLAYER_LIVE the managed calls are counted too, PlayerBridge.CensusCounting), the per-unit totals, the body segments,
// and one `[PLAYER-CENSUS] phase` line per phase with what the player did (flags seen, x range, lowest point, ...).
// Opt-in: nothing here runs, and nothing is counted, without PLAYER_CENSUS=1, so the default arm's hash is unchanged.
using System;
using System.Collections.Generic;
using System.Reflection;
using Microsoft.Xna.Framework;
using Terraria.DataStructures;
using Terraria.GameContent;
using Terraria.Graphics;
using Terraria.ID;

namespace Terraria.PortDiag;

internal static class PlayerCensus
{
	internal static readonly bool On = PortDiagEnv.Get("PLAYER_CENSUS") == "1";
	// Plan 72, 10b-1 owner-scope census: the owner phases run only with PLAYER_CENSUS=1, TRS_CENSUS=1 and TRS_CENSUS_OWNER=1.
	internal static readonly bool OwnerOn = On && PortDiagEnv.Get("TRS_CENSUS") == "1" && PortDiagEnv.Get("TRS_CENSUS_OWNER") == "1";

	private const long BuildTick = 35L, FirstTick = 40L;

	// Arena geometry, in tiles, relative to (_ax, _floor): _floor is the walking row (its top is the ground).
	private static int _ax => CensusArena.Ax;
	private static int _floor => CensusArena.Floor;
	private static int _trackRow => CensusArena.TrackRow;
	private static bool _built => CensusArena.Built;
	/// The arena box in tiles (x0, y0, x1, y1), once built: the gameplay trace hashes its tiles (GameplayTrace.cs).
	internal static bool ArenaBox(out int x0, out int y0, out int x1, out int y1)
	{
		x0 = _ax; y0 = _floor - 45; x1 = _ax + 160; y1 = _floor + 12;
		return _built;
	}

	private sealed class Phase
	{
		internal string Name;
		internal int Length;
		internal Action<Player> Setup;
		internal Action<Player, int> Controls; // (player, tick within the phase)
		internal Action<Player> Teardown;
		// Owner-scope phase (10b-1 owner-scope census): the synthetic player is Main.myPlayer for the whole tick.
		internal bool Owner;
		// Observations, read at the start of each tick (the previous tick's update).
		internal int Ticks, MinX = int.MaxValue, MaxX = int.MinValue, MaxY = int.MinValue, MinY = int.MaxValue;
		internal float MaxFallSpeed, MaxSpeedX;
		internal int LastCarpetTime;
		internal readonly SortedSet<string> Seen = new SortedSet<string>();
	}

	private static List<Phase> _phases;
	private static int _phaseIndex = -1;
	private static long _phaseStart;
	private static int _hook = -1;
	private static bool _respawned;

	// ABI 33 item phases: the owner scope (ItemUseScope), the aim and the phase's target NPC.
	private static bool _owner;
	private static int _aimX, _aimY, _target = -1;
	private static int _savedMyPlayer, _savedMouseX, _savedMouseY;
	private static bool _viewMatrixMade;
	// Owner-scope phases (10b-1 owner-scope census): scoped for the current tick, and the aim the scope points at.
	private static bool _ownerScoped;
	private static int _ownerAimX, _ownerAimY;
	private static readonly SortedDictionary<string, int> _itemErrors = new SortedDictionary<string, int>();
	private static int _startStack, _startAmmo, _startLife, _startMana, _lastOwned;

	private static Phase P(string name, int length, Action<Player> setup, Action<Player, int> controls, Action<Player> teardown = null)
		=> new Phase { Name = name, Length = length, Setup = setup, Controls = controls, Teardown = teardown };

	private static void Place(Player p, int tileX, int tileYFeet)
	{
		// Feet on the top of row tileYFeet (the player's bottom edge at tileYFeet * 16).
		p.position = new Vector2(tileX * 16 + 8 - p.width / 2, tileYFeet * 16 - p.height);
		p.velocity = Vector2.Zero;
		p.fallStart = (int)(p.position.Y / 16f);
		p.fallStart2 = p.fallStart;
		p.statLife = p.statLifeMax2 > 0 ? p.statLifeMax2 : p.statLifeMax;
		p.immune = false;
		p.immuneTime = 0;
		DumpLine("tele " + p.position.X.ToString("R", System.Globalization.CultureInfo.InvariantCulture) + " " + p.position.Y.ToString("R", System.Globalization.CultureInfo.InvariantCulture));
	}

	private static void Equip(Player p, int slot, int itemType)
	{
		p.armor[slot] = new Item();
		p.armor[slot].SetDefaults(itemType);
	}

	private static void Unequip(Player p, int slot)
	{
		p.armor[slot] = new Item();
	}

	// ---- PLAYER_CENSUS_DUMP=<file> (plans/72 round 8, sub-step a): the offline generator of tools/capture/arena.script. The census runs as usual; every
	// tick of the movement, liquid and death phases writes the controls (as key transitions), the teleports, the equipment, the buff set and the
	// kill, in script ticks (100 + the dumped tick). The scripted phases that need the remote-player hacks (slot-clicks, the latched hook) and the
	// item phases (from "sword" on) are not dumped. The same file drives the port (TRS_INPUT_SCRIPT for the keys, TRS_LINKED_EVENTS for the events)
	// and the vanilla probe.
	private static System.IO.StreamWriter _dump;
	private static bool _dumpInit, _dumpOn, _dumpDone;
	private static int _dumpT;
	private static readonly bool[] _dumpKeys = new bool[5];
	private static string _dumpBuffs = "";
	private static bool _dumpWasDead, _dumpTimerLogged;
	private static readonly string[] DumpKeyNames = { "a", "d", "w", "s", "space" };
	private static readonly string[] DumpPhases = { "walk", "run", "jumps", "slopes-stairs", "platform-drop", "spikes", "high-fall", "grapple", "rope", "double-jump", "wings", "carpet", "dash", "water", "lava-immune", "honey", "shimmer", "death-respawn",
		"sword", "bow", "magic", "throw", "potion", "place", "pickaxe", "axe", "hammer", "summon", "channel", "whip", "spear", "flail", "bucket", "wrench",
		"armor-sets", "accessories-1", "accessories-2", "potions", "debuffs", "regen", "lucky-coin", "armor-family1", "npc-contact", "mounts", "cart-hook" };
	private static readonly int[] _dumpArmor = new int[20];
	private static readonly int[] _dumpInvType = new int[58], _dumpInvStack = new int[58];
	private static string _dumpStats = "";
	private static bool _dumpMouse;
	private static int _dumpMount = -1;

	private static void DumpLine(string text)
	{
		if (!_dumpOn || _dump == null) return;
		_dump.WriteLine((100 + _dumpT) + " " + text);
	}

	private static void DumpPhaseStart(Phase ph)
	{
		if (!_dumpInit)
		{
			_dumpInit = true;
			string path = PortDiagEnv.Get("PLAYER_CENSUS_DUMP");
			if (!string.IsNullOrEmpty(path))
			{
				_dump = new System.IO.StreamWriter(path);
				_dump.WriteLine("# GENERATED by PLAYER_CENSUS_DUMP (tools/gen-census-script.sh): the census movement, liquid and death phases as a capture script.");
				_dump.WriteLine("# Keys are the controls; `tele X Y` (player position in pixels), `equip SLOT TYPE`, `buffs ID:TIME,...`, `kill`, `respawntimer N` and `arena` are events (the probe applies them at the tick, the port host reads them from TRS_LINKED_EVENTS).");
				_dump.WriteLine("0 arena");
				_dump.WriteLine("99 equip 4 " + ItemID.LuckyHorseshoe + " # no fall damage: only an owner takes it, so a local player would die in the high-fall phase");
				_dump.WriteLine("30 key a down");
				_dump.WriteLine("31 key a up");
			}
		}
		if (_dump == null || _dumpDone) { _dumpOn = false; return; }
		if (ph.Name == "entry-reach" || ph.Name == "quick-buff") { _dumpDone = true; _dumpOn = false; _dump.WriteLine((100 + _dumpT + 20) + " end"); _dump.Flush(); _dump.Close(); return; }
		// The phases a capture can replay: the movement, liquid and death phases (sub-step a), the item phases, the equipment and buff phases, the
		// latched hook, the mounts and the minecart hook (sub-step b). The slot-click battery, the entry calls and the owner-only service phases stay out.
		_dumpOn = Array.IndexOf(DumpPhases, ph.Name) >= 0;
		if (!_dumpOn) return;
		DumpLine("# phase " + ph.Name + " (" + ph.Length + " ticks)");
		for (int q = 1; q <= 3; q++) _dump.WriteLine((100 + _dumpT + ph.Length * q / 4) + " grab a_" + ph.Name.Replace('-', '_') + "_" + q);
	}

	private static void DumpAim(Player p)
	{
		Vector2 c = p.Center;
		DumpLine("aim " + (_aimX * 16 + 8 - c.X).ToString("R", System.Globalization.CultureInfo.InvariantCulture) + " " + (_aimY * 16 + 8 - c.Y).ToString("R", System.Globalization.CultureInfo.InvariantCulture));
	}

	/// The inventory and pools at a phase boundary (after Setup and after Teardown): the gives and clears the phase made, and its stats.
	private static void DumpSync(Player p)
	{
		if (!_dumpOn || _dump == null) return;
		for (int k = 0; k < 58; k++)
		{
			int ty = p.inventory[k].IsAir ? 0 : p.inventory[k].type, st = p.inventory[k].IsAir ? 0 : p.inventory[k].stack;
			if (ty != _dumpInvType[k] || st != _dumpInvStack[k]) { _dumpInvType[k] = ty; _dumpInvStack[k] = st; DumpLine("give " + k + " " + ty + " " + st); }
		}
		string stats = p.statLife + " " + p.statLifeMax + " " + p.statMana + " " + p.statManaMax;
		if (stats != _dumpStats) { _dumpStats = stats; DumpLine("stats " + stats); }
		if (_owner) DumpAim(p);
	}

	private static void DumpTick(Player p)
	{
		if (!_dumpOn || _dump == null) return;
		bool[] now = { p.controlLeft, p.controlRight, p.controlUp, p.controlDown, p.controlJump };
		if (p.controlUseItem != _dumpMouse) { _dumpMouse = p.controlUseItem; DumpLine("mouse left " + (_dumpMouse ? "down" : "up")); }
		if (_owner && _dumpT % 5 == 0) DumpAim(p);
		for (int i = 0; i < 20; i++) { int ty = p.armor[i] == null ? 0 : p.armor[i].type; if (ty != _dumpArmor[i]) { _dumpArmor[i] = ty; DumpLine("equip " + i + " " + ty); } }
		int mt = p.mount.Active ? p.mount.Type : -1;
		if (mt != _dumpMount) { _dumpMount = mt; DumpLine("mount " + mt); }
		for (int i = 0; i < 5; i++)
			if (now[i] != _dumpKeys[i]) { DumpLine("key " + DumpKeyNames[i] + (now[i] ? " down" : " up")); _dumpKeys[i] = now[i]; }
		var sb = new System.Text.StringBuilder();
		for (int i = 0; i < p.buffType.Length; i++) if (p.buffType[i] > 0) sb.Append(sb.Length > 0 ? "," : "").Append(p.buffType[i]).Append(':').Append(p.buffTime[i]);
		string buffs = sb.ToString();
		string kinds = "";
		for (int i = 0; i < p.buffType.Length; i++) if (p.buffType[i] > 0) kinds += p.buffType[i] + ",";
		if (kinds != _dumpBuffs) { _dumpBuffs = kinds; DumpLine("buffs " + buffs); }
		if (p.dead && !_dumpWasDead) { DumpLine("kill"); _dumpTimerLogged = false; }
		if (p.dead && p.respawnTimer == 30 && !_dumpTimerLogged) { _dumpTimerLogged = true; DumpLine("respawntimer 30"); }
		_dumpWasDead = p.dead;
		_dumpT++;
	}

	private static void Jump(Player p, int r, int from, int to)
	{
		if (r >= from && r < to) p.controlJump = true;
	}

	private static List<Phase> Schedule()
	{
		int fx = _floor;
		List<Phase> list = new List<Phase>
		{
			// Plan 70 8d2a-4a: ItemSlot.RightClick, managed against native on the same states (SlotClickBattery.cs).
			P("slot-clicks", 2, p => SlotClickBattery.Run(p), (p, r) => { }),
			P("walk", 90, p => Place(p, _ax + 15, fx), (p, r) => { p.controlRight = r < 40; p.controlLeft = r >= 40 && r < 80; }),
			P("run", 100, p => { Place(p, _ax + 4, fx); Equip(p, 3, ItemID.HermesBoots); }, (p, r) => { p.controlRight = r < 55; p.controlLeft = r >= 55 && r < 95; }, p => Unequip(p, 3)),
			P("jumps", 150, p => Place(p, _ax + 15, fx), (p, r) =>
			{
				Jump(p, r, 0, 2);          // short tap
				Jump(p, r, 45, 80);        // held
				Jump(p, r, 110, 140);      // held while walking
				p.controlRight = r >= 105 && r < 145;
			}),
			P("slopes-stairs", 300, p => Place(p, _ax + 29, fx), (p, r) => { p.controlRight = r < 145; p.controlLeft = r >= 150 && r < 295; p.controlDown = r >= 60 && r < 90; }),
			P("platform-drop", 70, p => Place(p, _ax + 70, fx - 8), (p, r) => { p.controlDown = r >= 20 && r < 30; }),
			P("spikes", 40, p => Place(p, _ax + 62, fx - 1), (p, r) => { p.controlRight = r >= 20 && r < 24; }),
			P("high-fall", 90, p => Place(p, _ax + 72, fx - 45), (p, r) => { }),
			P("grapple", 150, p => { Place(p, _ax + 15, fx); _hook = SpawnHook(p, _ax + 18, fx - 14); }, (p, r) =>
			{
				Jump(p, r, 60, 62);        // jumping releases the hook (GrappleMovement)
				if (r == 85) _hook = SpawnHook(p, _ax + 12, fx - 14);
				if (r == 125) KillHook();
				p.controlLeft = r >= 90 && r < 110;
			}, p => KillHook()),
			P("rope", 120, p => Place(p, _ax + 5, fx), (p, r) =>
			{
				p.controlUp = r < 40 || (r >= 65 && r < 85);
				p.controlRight = r >= 45 && r < 50;
				p.controlLeft = r >= 55 && r < 60;
				p.controlDown = r >= 85 && r < 95;
				Jump(p, r, 100, 103);      // let go
			}),
			P("double-jump", 80, p => { Place(p, _ax + 15, fx); Equip(p, 3, ItemID.CloudinaBottle); }, (p, r) => { Jump(p, r, 0, 15); Jump(p, r, 22, 40); }, p => Unequip(p, 3)),
			P("wings", 180, p => { Place(p, _ax + 15, fx); Equip(p, 3, ItemID.AngelWings); }, (p, r) =>
			{
				Jump(p, r, 0, 100);        // jump, then fly up (the ceiling at -14 stops it)
				p.controlRight = r >= 40 && r < 70;
				p.controlLeft = r >= 70 && r < 100;
				Jump(p, r, 120, 160);      // glide down
				p.controlDown = r >= 160 && r < 170;
			}, p => Unequip(p, 3)),
			P("carpet", 100, p => { Place(p, _ax + 15, fx - 10); Equip(p, 3, ItemID.FlyingCarpet); }, (p, r) => { Jump(p, r, 5, 80); p.controlRight = r >= 30 && r < 60; }, p => Unequip(p, 3)),
			P("dash", 90, p => { Place(p, _ax + 8, fx); Equip(p, 3, ItemID.Tabi); }, (p, r) =>
			{
				p.controlRight = (r >= 0 && r < 3) || (r >= 7 && r < 10);
				p.controlLeft = (r >= 45 && r < 48) || (r >= 52 && r < 55);
			}, p => Unequip(p, 3)),
			P("water", 180, p => Place(p, _ax + 90, fx + 4), (p, r) => { Jump(p, r, 60, 70); Jump(p, r, 80, 120); p.controlRight = r >= 120 && r < 150; p.controlLeft = r >= 150 && r < 175; }),
			P("lava-immune", 100, p => { p.AddBuff(BuffID.ObsidianSkin, 3600); Place(p, _ax + 106, fx + 4); }, (p, r) => { Jump(p, r, 40, 70); p.controlRight = r >= 70 && r < 90; }, p => ClearBuffs(p)),
			P("honey", 80, p => Place(p, _ax + 122, fx + 4), (p, r) => { Jump(p, r, 20, 60); p.controlLeft = r >= 40 && r < 70; }),
			P("shimmer", 140, p => Place(p, _ax + 138, fx + 4), (p, r) =>
			{
				p.controlRight = r >= 20 && r < 40;
				// Only the local player gives itself the Shimmer buff on contact (Player.cs:27942); a client syncs it to
				// the server. The script stands in for that sync, so the shimmering path (falling through tiles) runs.
				if (r == 10) p.AddBuff(BuffID.Shimmer, 90);
			}, p => { ClearBuffs(p); Place(p, _ax + 15, fx); }),
			P("death-respawn", 130, p => Place(p, _ax + 15, fx), (p, r) =>
			{
				if (r == 2) p.KillMe(PlayerDeathReason.ByCustomReason("PLAYER_CENSUS"), 9999.0, 0);
				// A remote player respawns when its client says so (MessageBuffer case 12 calls Spawn); the script is
				// that client, with a short timer.
				if (r == 3 && p.dead) p.respawnTimer = 30;
				if (p.dead && p.respawnTimer <= 0) { p.Spawn(PlayerSpawnContext.ReviveFromDeath); _respawned = !p.dead; Place(p, _ax + 15, fx); }
				p.controlRight = !p.dead && r >= 90 && r < 110;
			}),
			// ---- ABI 33 item phases (owner scope on; see the header) ----
			IP("sword", 120, p => { Give(p, ItemID.CopperBroadsword); SpawnTarget(_ax + 17, fx); }, _ax + 17, fx - 1, Pulse(40, 110)),
			IP("bow", 110, p => { Give(p, ItemID.WoodenBow); Give(p, ItemID.WoodenArrow, 54, 100); }, _ax + 26, fx - 2, Pulse(40, 100)),
			IP("magic", 110, p => { Give(p, ItemID.AmethystStaff); p.statManaMax = 100; p.statMana = 100; }, _ax + 26, fx - 2, Pulse(40, 100)),
			IP("throw", 110, p => Give(p, ItemID.Shuriken, 0, 50), _ax + 26, fx - 2, Pulse(30, 100)),
			IP("potion", 90, p => { Give(p, ItemID.LesserHealingPotion, 0, 5); p.statLife = 50; }, _ax + 16, fx - 1, Pulse(40, 60)),
			IP("place", 100, p => { Give(p, ItemID.DirtBlock, 0, 50); At(_ax + 17, fx - 1).ClearEverything(); }, _ax + 17, fx - 1, Pulse(30, 90)),
			IP("pickaxe", 130, p => Give(p, ItemID.CopperPickaxe), _ax + 17, fx - 1, Hold(120)),
			IP("axe", 80, p => Give(p, ItemID.CopperAxe), _ax + 17, fx, Hold(70)),
			IP("hammer", 260, p => Give(p, ItemID.WoodenHammer), _ax + 13, fx - 2, Hold(250)),
			IP("summon", 100, p => Give(p, ItemID.SlimeStaff), _ax + 18, fx - 3, Pulse(50, 60)),
			// A yoyo cannot be thrown here: ItemCheck_Shoot ends a yoyo throw with AchievementsHelper.HandleSpecialEvent(this, 7)
			// (pristine 50062), which dereferences Main.Achievements, null on a dedicated server, as soon as the thrower is
			// Main.myPlayer. The channelled-weapon path runs with Magic Missile instead (channel, aiStyle 9).
			IP("channel", 100, p => { Give(p, ItemID.MagicMissile); p.statManaMax = 100; p.statMana = 100; }, _ax + 22, fx - 3, Hold(70)),
			IP("whip", 100, p => { Give(p, ItemID.BlandWhip); SpawnTarget(_ax + 18, fx); }, _ax + 18, fx - 1, Pulse(45, 95)),
			IP("spear", 100, p => { Give(p, ItemID.Spear); SpawnTarget(_ax + 18, fx); }, _ax + 18, fx - 1, Pulse(40, 90)),
			IP("flail", 110, p => { Give(p, ItemID.Mace); SpawnTarget(_ax + 19, fx); }, _ax + 19, fx - 1, Hold(80)),
			IP("bucket", 80, p => Give(p, ItemID.EmptyBucket), _ax + 86, fx, Pulse(40, 60), _ax + 82),
			IP("wrench", 90, p => { Give(p, ItemID.Wrench); Give(p, ItemID.Wire, 1, 50); }, _ax + 17, fx - 3, Hold(60)),
			// ---- ABI 34 phases: buffs, equipment, set bonuses, luck, regen (remote player; see the header) ----
			EP("armor-sets", ArmorSets.Length * SetTicks, p => { }, (p, r) => { if (r % SetTicks == 0) WearSet(p, ArmorSets[r / SetTicks]); }),
			EP("accessories-1", 120, p => { Wear(p, 3, ItemID.CharmofMyths, ItemID.BandofRegeneration, ItemID.LuckyHorseshoe, ItemID.ObsidianShield, ItemID.FeralClaws, ItemID.WarriorEmblem, ItemID.MagicQuiver); Equip(p, 13, ItemID.HermesBoots); },
				(p, r) => { p.controlRight = r >= 20 && r < 60; Jump(p, r, 70, 90); }),
			EP("accessories-2", 120, p => Wear(p, 3, ItemID.AnkhShield, ItemID.FrogLeg, ItemID.LavaWaders, ItemID.CelestialShell, ItemID.ManaFlower, ItemID.ManaRegenerationBand, ItemID.Shackle),
				(p, r) => { p.controlLeft = r >= 20 && r < 60; Jump(p, r, 70, 90); }),
			EP("potions", 150, p => AddBuffs(p, 18000, BuffID.Regeneration, BuffID.Swiftness, BuffID.Ironskin, BuffID.ManaRegeneration, BuffID.MagicPower, BuffID.Featherfall,
				BuffID.Spelunker, BuffID.Shine, BuffID.NightOwl, BuffID.Archery, BuffID.Hunter, BuffID.Lifeforce, BuffID.Endurance, BuffID.Rage, BuffID.Wrath, BuffID.WellFed, BuffID.Lucky),
				(p, r) => { p.controlRight = r >= 30 && r < 70; }),
			EP("debuffs", 150, p => { SetPools(p, 400, 400, 100, 100); AddBuffs(p, 600, BuffID.OnFire, BuffID.Poisoned, BuffID.Bleeding, BuffID.Ichor, BuffID.Slow, BuffID.Darkness,
				BuffID.Weak, BuffID.Chilled, BuffID.BrokenArmor, BuffID.Stinky, BuffID.Frostburn); }, (p, r) => { p.controlLeft = r >= 30 && r < 70; }),
			EP("regen", 180, p => { SetPools(p, 400, 20, 200, 0); Wear(p, 3, ItemID.BandofRegeneration, ItemID.ManaRegenerationBand); AddBuffs(p, 18000, BuffID.Regeneration, BuffID.ManaRegeneration); },
				(p, r) => { }),
			// ABI 34, appended last so the earlier phases keep their tick offsets. Negative luck (the Lucky Coin roll is the
			// only bad-luck caller the item phases reach: ProcessHitAgainstNPC, sItem TaxCollectorsStickOfDoom, RollBadLuck(25)).
			IP("lucky-coin", 100, p => { Give(p, ItemID.TaxCollectorsStickOfDoom); SpawnTarget(_ax + 18, fx); p.luck = -0.5f; }, _ax + 18, fx - 1, Pulse(45, 95)),
			// ABI 34 unit 31 family 1 (GrantArmorBenefits switch and 5001): the phase wears the family-1 types, nine sets of
			// three (pristine Player.cs 13201-13342). Appended last, so the earlier phases keep their tick offsets.
			EP("armor-family1", 9 * SetTicks, p => { }, (p, r) => { if (r % SetTicks == 0) WearSet(p, Family1Sets[r / SetTicks]); }),
			// ABI 35 (units 37..42; see the header). The teleport items (Teleport through TeleportationPotion, Shellphone_Spawn), each
			// an item phase on the owner scope, the NPC contact and dodge accessories against a sturdy Blue Slime (Update_NPCCollision
			// calls Hurt on the player, the black belt and the Brain of Confusion dodge in Hurt), then the entry-reach phase below.
			IP("magic-conch", 80, p => Give(p, ItemID.MagicConch), _ax + 17, fx - 1, Pulse(40, 50)),
			IP("demon-conch", 80, p => Give(p, ItemID.DemonConch), _ax + 17, fx - 1, Pulse(40, 50)),
			IP("shellphone", 80, p => Give(p, ItemID.ShellphoneSpawn), _ax + 17, fx - 1, Pulse(40, 50)),
			IP("teleport-potion", 80, p => Give(p, ItemID.TeleportationPotion), _ax + 17, fx - 1, Pulse(40, 50)),
			EP("npc-contact", 120, p => { Wear(p, 3, ItemID.BlackBelt, ItemID.BrainOfConfusion); SpawnTarget(_ax + 15, fx); }, (p, r) =>
			{
				p.controlRight = r >= 20 && r < 60;
				if (r == 110 && _target >= 0) { Main.npc[_target].active = false; _target = -1; }
			}),
			// ABI 34 gate I8, appended last. The entries below are called only from native code in the scripted phases, so their
			// wrappers never run in a census and their entry counters stay 0. This phase calls each wrapper once per tick through
			// reflection on the synthetic player (the wrapper runs the native pump when PLAYER_LIVE=1). Its side effects are on
			// the last phase, so the other phases are unaffected; coin luck and life are restored at its end.
			// ABI 42 unit 55 (plans/61): every mount type in turn, MountTicks each: SetMount at the phase spot, ride right with a
			// jump, TryEarlyDismount, TryDismount (even types) or Dismount (odd), then Dismount if it is still on. CheckMountBuff runs every tick (ResetEffects).
			// Unit 46: the drill (8) is switched on, aims and mines blocks then walls; the Scutlix (9) aims and charges; the
			// Scutlix and the Santank (46) get a Blue Slime target for their turret.
			// Before entry-reach, which leaves the player dead.
			P("mounts", MountID.Count * MountTicks, p => { _mountsMounted = 0; _mountsDismounted = 0; _cartsRiding = 0; _cartsSnapped = 0; }, (p, r) => MountStep(p, r), p => MountTeardown(p)),
			// ABI 42 unit 48: a hook latched on the arena's track pulls the player in; GrappleMovement mounts the minecart
			// on the track (its minecart hook). Before entry-reach.
			P("cart-hook", 60, p => { Place(p, _ax + 110, _trackRow + 4); _hook = SpawnHook(p, _ax + 110, _trackRow, ProjectileID.TrackHook); }, (p, r) =>
			{
				if (r == 40 && p.mount.Active) { _cartHooked = p.mount.Type; p.mount.Dismount(p); }
			}, p => { KillHook(); if (p.mount.Active) p.mount.Dismount(p); ClearBuffs(p); Console.WriteLine("[PLAYER-CENSUS] cart-hook: mounted type " + _cartHooked); }),
			// Plan 72, 10b-1 rerun (the families the first census did not reach). Each phase calls the same Player entry
			// that the vanilla input or UI reaches, through its wrapper, for the synthetic (remote) player; a family whose
			// pristine path is owner-only (Main.myPlayer == whoAmI) is not driven here and is listed as not measured.
			P("quick-buff", 120, p => { Place(p, _ax + 15, _floor); ClearBuffs(p); Give(p, ItemID.SwiftnessPotion, 1, 5); Give(p, ItemID.IronskinPotion, 2, 5); Give(p, ItemID.RegenerationPotion, 3, 5); Give(p, ItemID.Apple, 4, 5); },
				(p, r) => { if (r % 20 == 5) ReachCall(p, "QuickBuff", new object[0]); },
				p => { ClearRerunSlots(p); ClearBuffs(p); }),
			P("quick-mount", 60, p => { Place(p, _ax + 15, _floor); Give(p, ItemID.DrillContainmentUnit, 1, 1); },
				(p, r) => { if (r == 5 || r == 35) ReachCall(p, "QuickMount", new object[0]); },
				p => { if (p.mount.Active) p.mount.Dismount(p); ClearRerunSlots(p); }),
			// The torch god event (happyFunTorchTime) over eight placed torches. Measured 10b-1 rerun: CALLs 694..703 stay at 0,
			// because pristine Player.Update runs TryRecalculatingTorchLuck (and TorchGodsFlavor) only for whoAmI == Main.myPlayer.
			P("torch-god", 200, p => { Place(p, _ax + 15, _floor); for (int x = _ax + 6; x <= _ax + 13; x++) Torch(x, _floor - 1); Give(p, 5043, 1, 1); p.happyFunTorchTime = true; },
				(p, r) => { },
				p => { p.happyFunTorchTime = false; for (int x = _ax + 6; x <= _ax + 13; x++) At(x, _floor - 1).ClearEverything(); ClearRerunSlots(p); }),
			// Placed torches through the item-use path (ItemCheck's placement, as the other IP phases).
			IP("torch", 100, p => { Give(p, ItemID.Torch, 0, 50); At(_ax + 21, _floor - 1).ClearEverything(); }, _ax + 21, _floor - 1, Pulse(30, 90)),
			IP("torch-cursed", 100, p => { Give(p, ItemID.CursedTorch, 0, 50); At(_ax + 23, _floor - 1).ClearEverything(); }, _ax + 23, _floor - 1, Pulse(30, 90)),
			IP("torch-ice", 100, p => { Give(p, ItemID.IceTorch, 0, 50); At(_ax + 25, _floor - 1).ClearEverything(); }, _ax + 25, _floor - 1, Pulse(30, 90)),
			// The bank and safe rows: a remote player's chest code (vanilla sets it when a bank is opened): -2 piggy bank,
			// -3 safe, -4 defender's forge, -5 void vault.
			P("banks", 4 * 40, p => Place(p, _ax + 15, _floor), (p, r) => { if (r % 40 == 0) p.chest = BankChestCodes[r / 40]; }, p => p.chest = -1),
			// A real chest object (Main.chest) opened by the player's chest index, as the vanilla open does.
			P("chest", 60, p => { Place(p, _ax + 15, _floor); _chestIndex = Chest.CreateChest(_ax + 10, _floor - 2); }, (p, r) => { if (r == 5 && _chestIndex >= 0) p.chest = _chestIndex; if (r == 40) p.chest = -1; },
				p => { p.chest = -1; if (_chestIndex >= 0) Main.chest[_chestIndex] = null; _chestIndex = -1; }),
			// The remote cart-hook cart does mount (type 13, 10b-1 owner-scope census). Track service 205105 is owner-only and is counted by own-cart-hook.
		};
		// Owner-scope phases go before entry-reach (which leaves the player dead).
		if (OwnerOn) list.AddRange(OwnerPhases());
		list.Add(EP("entry-reach", 80, p => { }, (p, r) => EntryReach(p, r)));
		return list;
	}

	// ---- plan 72, 10b-1 rerun helpers ----------------------------------------------------------------------------

	private static readonly int[] BankChestCodes = { -2, -3, -4, -5 };
	private static int _chestIndex = -1;

	private static void ClearRerunSlots(Player p)
	{
		for (int k = 1; k <= 4; k++) p.inventory[k] = new Item();
		p.selectedItemState.Select(0);
	}

	private static void Torch(int x, int y)
	{
		Tile t = At(x, y);
		t.ClearEverything();
		t.type = TileID.Torches;
		t.active(active: true);
		t.frameX = 0;
		t.frameY = 0;
	}

	// ---- ABI 42 mounts --------------------------------------------------------------------------------------------

	private const int MountTicks = 10;
	private static int _mountsMounted, _mountsDismounted, _cartsRiding, _cartsSnapped, _cartHooked = -1;

	private static void MountStep(Player p, int r)
	{
		int t = r / MountTicks, k = r % MountTicks;
		if (k == 0)
		{
			Place(p, _ax + 15, _floor);
			p.mount.SetMount(t, p);
			if (p.mount.Active && p.mount.Type == t) _mountsMounted++;
			// Unit 47: a cart starts on the track (pristine GetOnTrack), so the track physics run as it rides.
			if (MountID.Sets.Cart[t])
			{
				Vector2 pos = new Vector2((_ax + 102) * 16, (_trackRow - 3) * 16);
				if (Minecart.GetOnTrack(_ax + 102, _trackRow, ref pos, p.width, p.height, p.MinecartSettings)) { _cartsSnapped++; p.position = pos; p.velocity = Vector2.Zero; p.fallStart = p.fallStart2 = (int)(pos.Y / 16f); }
			}
			// Unit 46: the drill switched on (a remote rider's toggle), a target for the Scutlix / Santank turrets.
			if (t == MountID.Drill) p.mount.UseAbility(p, p.Center + new Vector2(64f, 0f), toggleOn: true);
			if (t == MountID.Scutlix || t == MountID.Santank) SpawnTarget(_ax + 20, _floor);
			return;
		}
		p.controlRight = k < 7;
		p.controlJump = k >= 3 && k < 5;
		if (k == 2 && MountID.Sets.Cart[t] && p.onTrack) _cartsRiding++;
		if (t == MountID.Drill)
		{
			p.controlUseItem = k >= 1 && k < 4;
			p.controlUseTile = k >= 4 && k < 7;
			if (k == 2) p.mount.AimAbility(p, p.Center + new Vector2(48f, 24f));
		}
		if (t == MountID.Scutlix && k == 2) { p.mount.AimAbility(p, p.Center + new Vector2(100f, -20f)); p.mount.StartAbilityCharge(p); }
		if (k == 7) p.mount.TryEarlyDismount(p);
		// Even types: TryDismount; odd types: Dismount directly (every other one with ignoreEffect).
		if (k == 8 && p.mount.Active)
		{
			if (t % 2 == 0) p.mount.TryDismount(p);
			else p.mount.Dismount(p, t % 4 == 3);
		}
		if (k == 9)
		{
			p.controlUseItem = p.controlUseTile = false;
			if (_target >= 0) { Main.npc[_target].active = false; _target = -1; }
			if (p.mount.Active) p.mount.Dismount(p);
			if (!p.mount.Active) _mountsDismounted++;
		}
	}

	private static void MountTeardown(Player p)
	{
		if (p.mount.Active) p.mount.Dismount(p);
		ClearBuffs(p);
		Console.WriteLine("[PLAYER-CENSUS] mounts: types " + MountID.Count + ", mounted " + _mountsMounted + ", dismounted " + _mountsDismounted + ", carts snapped " + _cartsSnapped + ", on the track " + _cartsRiding);
	}

	// ---- ABI 34 phases ---------------------------------------------------------------------------------------------

	private const int SetTicks = 25;

	/// Head, body, legs of fourteen sets (ArmorSetBonuses.Initialize): Wood, Iron, Necro, Shadow, Jungle, Molten, Frost,
	/// Turtle, Titanium, Beetle (damage), Spooky, Solar, Nebula, Stardust.
	// ABI 34 family 1 types (25 switch cases of GrantArmorBenefits plus 5001): 26 ids in nine sets; the last set repeats one id.
	private static readonly int[][] Family1Sets =
	{
		new[] { 5007, 3797, 3798 }, new[] { 3799, 3800, 3801 }, new[] { 3802, 3806, 3807 }, new[] { 3808, 3803, 3804 },
		new[] { 3805, 3871, 3872 }, new[] { 3873, 3874, 3875 }, new[] { 3876, 3877, 3878 }, new[] { 3879, 3880, 3881 },
		new[] { 3882, 5001, 5001 },
	};

	private static readonly int[][] ArmorSets =
	{
		new[] { 727, 728, 729 }, new[] { 90, 81, 77 }, new[] { 151, 152, 153 }, new[] { 102, 101, 100 }, new[] { 228, 229, 230 }, new[] { 231, 232, 233 },
		new[] { 684, 685, 686 }, new[] { 1316, 1317, 1318 }, new[] { 1215, 1218, 1219 }, new[] { 2199, 2200, 2202 }, new[] { 1832, 1833, 1834 },
		new[] { 2763, 2764, 2765 }, new[] { 2760, 2761, 2762 }, new[] { 3381, 3382, 3383 },
	};

	private static int _savedLifeMax = -1, _savedManaMax = -1, _phaseStartLife, _phaseStartMana, _lastLife, _lastMana;

	/// An equipment phase: the player stands at _ax + 15; the teardown takes every armor and accessory off, clears the buffs
	/// and restores the life and mana pools.
	private static Phase EP(string name, int length, Action<Player> setup, Action<Player, int> controls)
		=> P(name, length, p =>
		{
			Place(p, _ax + 15, _floor);
			setup(p);
			_phaseStartLife = p.statLife; _phaseStartMana = p.statMana;
		}, controls, p =>
		{
			for (int k = 0; k < p.armor.Length; k++) p.armor[k] = new Item();
			ClearBuffs(p);
			if (_savedLifeMax >= 0) { p.statLifeMax = _savedLifeMax; p.statLife = _savedLifeMax; _savedLifeMax = -1; }
			if (_savedManaMax >= 0) { p.statManaMax = _savedManaMax; p.statMana = _savedManaMax; _savedManaMax = -1; }
		});

	private static void WearSet(Player p, int[] set)
	{
		for (int k = 0; k < 3; k++) Equip(p, k, set[k]);
	}

	private static void Wear(Player p, int firstSlot, params int[] types)
	{
		for (int k = 0; k < types.Length; k++) Equip(p, firstSlot + k, types[k]);
	}

	private static void AddBuffs(Player p, int time, params int[] types)
	{
		foreach (int t in types) p.AddBuff(t, time);
	}

	private static void SetPools(Player p, int lifeMax, int life, int manaMax, int mana)
	{
		_savedLifeMax = p.statLifeMax; _savedManaMax = p.statManaMax;
		p.statLifeMax = lifeMax; p.statLifeMax2 = lifeMax; p.statLife = life;
		p.statManaMax = manaMax; p.statManaMax2 = manaMax; p.statMana = mana;
	}

	private static void ObserveEquipment(Phase ph, Player p)
	{
		if (_phaseIndex < 0 || _phases[_phaseIndex].Name == null || !IsEquipmentPhase(ph)) return;
		ArmorSetBonus set = ArmorSetBonuses.GetCompleteSet(new ArmorSetBonus.QueryContext(p));
		if (set?.Effect != null) ph.Seen.Add("set:" + set.Effect.Method.Name);
		if (p.statDefense > 0) ph.Seen.Add("defense");
		if (p.noFallDmg) ph.Seen.Add("noFall");
		if (p.noKnockback) ph.Seen.Add("noKB");
		if (p.statLifeMax2 > p.statLifeMax) ph.Seen.Add("lifeforce");
		if (p.luck > 0f) ph.Seen.Add("luck");
		if (p.moveSpeed > 1f) ph.Seen.Add("moveBoost");
		if (p.onFire) ph.Seen.Add("onFire");
		if (p.poisoned) ph.Seen.Add("poisoned");
		if (p.bleed) ph.Seen.Add("bleed");
		if (p.ichor) ph.Seen.Add("ichor");
		if (p.slow) ph.Seen.Add("slow");
		if (p.chilled) ph.Seen.Add("chilled");
		if (ph.Name == "debuffs" && p.statLife < _phaseStartLife) ph.Seen.Add("dot");
		// The synthetic player's scripted hits (every 40 ticks) outweigh the regen, so regen is a tick-to-tick rise.
		if (ph.Name == "regen" && ph.Ticks > 1 && p.statLife > _lastLife) ph.Seen.Add("lifeRegen");
		if (ph.Name == "regen" && ph.Ticks > 1 && p.statMana > _lastMana) ph.Seen.Add("manaRegen");
		if (p.pStone) ph.Seen.Add("pStone");
		_lastLife = p.statLife; _lastMana = p.statMana;
	}

	private static bool IsEquipmentPhase(Phase ph) => ph.Name == "armor-sets" || ph.Name.StartsWith("accessories", StringComparison.Ordinal) || ph.Name == "potions" || ph.Name == "debuffs" || ph.Name == "regen";

	// ---- ABI 33 item phases --------------------------------------------------------------------------------------

	/// An item phase: the player stands at (standX or _ax + 15, floor), aims at tile (aimX, aimY), and the owner scope is
	/// on. The teardown clears the inventory slots the phase used, kills the player's projectiles and the target NPC.
	private static Phase IP(string name, int length, Action<Player> give, int aimX, int aimY, Action<Player, int> controls, int standX = -1)
		=> P(name, length, p =>
		{
			Place(p, standX >= 0 ? standX : _ax + 15, _floor);
			p.direction = aimX * 16 + 8 >= p.Center.X ? 1 : -1;
			p.lastItemUseAttemptSuccess = true;
			give(p);
			p.selectedItemState.Select(0);
			_aimX = aimX; _aimY = aimY; _owner = true;
			_startStack = p.inventory[0].stack; _startAmmo = p.inventory[54].stack; _startLife = p.statLife; _startMana = p.statMana; _lastOwned = OwnedProjectiles(p);
		}, controls, p =>
		{
			_owner = false;
			p.controlUseItem = false;
			p.channel = false;
			p.itemAnimation = p.itemAnimationMax = 0;
			p.itemTime = p.itemTimeMax = 0;
			for (int k = 0; k < 58; k++) p.inventory[k] = new Item();
			p.selectedItemState.Select(0);
			for (int j = 0; j < Main.maxProjectiles; j++) if (Main.projectile[j].active && Main.projectile[j].owner == p.whoAmI) Main.projectile[j].Kill();
			if (_target >= 0 && Main.npc[_target].active) Main.npc[_target].active = false;
			_target = -1;
			ClearBuffs(p);
			DumpLine("clear");
		});

	private static void Give(Player p, int type, int slot = 0, int stack = 1)
	{
		p.inventory[slot] = new Item();
		p.inventory[slot].SetDefaults(type);
		p.inventory[slot].stack = stack;
	}

	/// Press for one tick out of every `period` (ItemCheck starts a use on the release edge), until `until`.
	private static Action<Player, int> Pulse(int period, int until) => (p, r) => p.controlUseItem = r < until && r % period != 0;

	/// Hold the use button (channelled items, mining) until `until`.
	private static Action<Player, int> Hold(int until) => (p, r) => p.controlUseItem = r >= 1 && r < until;

	/// A sturdy Blue Slime standing on tile (x, floor - 1) as the phase's target.
	private static void SpawnTarget(int tileX, int floorRow)
	{
		int n = NPC.NewNPC(new EntitySource_DebugCommand(), tileX * 16 + 8, floorRow * 16, NPCID.BlueSlime);
		if (n < 0 || n >= Main.maxNPCs) return;
		NPC npc = Main.npc[n];
		npc.lifeMax = npc.life = 5000;
		npc.knockBackResist = 0f;
		_target = n;
		DumpLine("target " + tileX + " " + floorRow);
	}

	private static int OwnedProjectiles(Player p)
	{
		int n = 0;
		for (int j = 0; j < Main.maxProjectiles; j++) if (Main.projectile[j].active && Main.projectile[j].owner == p.whoAmI) n++;
		return n;
	}

	/// PlayerBridge.ItemUseScope: around every ItemCheckWrapped of a player. Acts as the synthetic player's own client
	/// while an item phase runs (see the header); everything is restored at the end of the call.
	private static void ItemScope(Player p, bool begin)
	{
		if (!_owner || p.whoAmI != SyntheticPlayer.Slot) return;
		if (begin)
		{
			_savedMyPlayer = Main.myPlayer; _savedMouseX = Main.mouseX; _savedMouseY = Main.mouseY;
			Main.myPlayer = p.whoAmI;
			Main.mouseX = (int)Math.Round(16.0 * _aimX + 8.0 - Main.screenPosition.X);
			Main.mouseY = (int)Math.Round(16.0 * _aimY + 8.0 - Main.screenPosition.Y);
			Player.tileTargetX = _aimX;
			Player.tileTargetY = _aimY;
			// The owner code reads Main.Camera (ItemCheck_PlayInstruments: Camera.SmallerScaledAxis), whose view matrix a
			// dedicated server never builds. A client's 1920x1080 view, for the scope only.
			if (Main.GameViewMatrix == null)
			{
				SpriteViewMatrix view = new SpriteViewMatrix(null);
				view.SetViewportOverride(new Microsoft.Xna.Framework.Graphics.Viewport(0, 0, 1920, 1080));
				Main.GameViewMatrix = view;
				_viewMatrixMade = true;
			}
		}
		else
		{
			Main.myPlayer = _savedMyPlayer; Main.mouseX = _savedMouseX; Main.mouseY = _savedMouseY;
			if (_viewMatrixMade) { Main.GameViewMatrix = null; _viewMatrixMade = false; }
		}
	}

	/// An exception leaving ItemCheckWrapped in an item phase (Main swallows it): counted per phase and first frame, and
	/// reported at exit as `[PLAYER-CENSUS] item use threw ...`.
	private static void ItemScopeError(Exception e)
	{
		string at = (e.StackTrace ?? "").Split('\n')[0].Trim();
		string key = (_phaseIndex >= 0 && _phaseIndex < _phases.Count ? _phases[_phaseIndex].Name : "?") + " " + e.GetType().Name + " " + at;
		_itemErrors[key] = _itemErrors.TryGetValue(key, out int n) ? n + 1 : 1;
	}

	private static void ObserveItems(Phase ph, Player p)
	{
		if (!_owner) return;
		if (p.itemAnimation > 0) ph.Seen.Add("anim");
		int owned = OwnedProjectiles(p);
		if (owned > _lastOwned) ph.Seen.Add("shot");
		_lastOwned = owned;
		if (_target >= 0 && Main.npc[_target].active && Main.npc[_target].life < Main.npc[_target].lifeMax) ph.Seen.Add("hitNpc");
		if (p.statMana < _startMana) ph.Seen.Add("manaUsed");
		if (p.inventory[54].stack < _startAmmo) ph.Seen.Add("ammoUsed");
		if (p.inventory[0].stack < _startStack || (p.inventory[0].IsAir && _startStack > 0)) ph.Seen.Add("stackUsed");
		if (p.statLife > _startLife) ph.Seen.Add("healed");
		Tile aim = Main.tile[_aimX, _aimY];
		if (ph.Name == "place" && aim.active() && aim.type == TileID.Dirt) ph.Seen.Add("placed");
		if (ph.Name == "pickaxe" && !aim.active()) ph.Seen.Add("mined");
		if (ph.Name == "hammer" && aim.wall == 0) ph.Seen.Add("wallHit");
		if (p.numMinions > 0 || p.ownedProjectileCounts[ProjectileID.BabySlime] > 0) ph.Seen.Add("minion");
		for (int b = 0; b < Player.maxBuffs; b++) if (p.buffType[b] > 0 && p.buffTime[b] > 0) { ph.Seen.Add("buff"); break; }
		if (p.inventory[0].type == ItemID.WaterBucket) ph.Seen.Add("bucket");
		if (aim.wire()) ph.Seen.Add("wire");
	}

	private static void ClearBuffs(Player p)
	{
		for (int b = 0; b < Player.maxBuffs; b++)
		{
			p.buffType[b] = 0;
			p.buffTime[b] = 0;
		}
	}

	private static int _hookKeys;

	private static int SpawnHook(Player p, int tileX, int tileY, int type = ProjectileID.Hook)
	{
		Tile t = Main.tile[tileX, tileY];
		if (t == null || !t.active()) throw new InvalidOperationException("PLAYER_CENSUS: no ceiling tile at " + tileX + "," + tileY);
		// The server cannot spawn a projectile for a remote owner (NewProjectile returns 1000 unless Owner == myPlayer), so
		// the hook arrives the way a client's hook does: MessageBuffer case 27 (NewProjectileSetup with the client's key,
		// SetDefaults, owner, position, ai, FinalizeProjectile), already latched (ai[0] = 2) as the client's sync of a hook
		// that hit a tile leaves it.
		ProjectileKey key = new ProjectileKey(p.whoAmI, 900 + (_hookKeys++ % 100), 1);
		Projectile h = Projectile.NewProjectileSetup(key);
		if (h == null) return -1;
		h.SetDefaults(type);
		h.owner = p.whoAmI;
		h.Center = new Vector2(tileX * 16 + 8, tileY * 16 + 8);
		h.velocity = Vector2.Zero;
		h.damage = 0;
		h.knockBack = 0f;
		for (int k = 0; k < Projectile.maxAI; k++) h.ai[k] = 0f;
		h.ai[0] = 2f;
		h.FinalizeProjectile();
		DumpLine("hook " + tileX + " " + tileY + " " + type);
		return h.whoAmI;
	}

	private static void KillHook()
	{
		DumpLine("killhook");
		if (_hook >= 0 && _hook < Main.maxProjectiles && Main.projectile[_hook].active && Main.projectile[_hook].aiStyle == 7) Main.projectile[_hook].Kill();
		_hook = -1;
	}

	// ---- arena -------------------------------------------------------------------------------------------------

	private static Tile At(int x, int y) => CensusArena.At(x, y);
	private static void Solid(int x, int y, ushort type = TileID.GrayBrick, byte slope = 0, bool half = false) => CensusArena.Solid(x, y, type, slope, half);
	private static void Fill(int x, int y, int liquidType) => CensusArena.Fill(x, y, liquidType);
	private static void Build() => CensusArena.Build();

	// ---- per tick ----------------------------------------------------------------------------------------------

	/// From Oracle.Activity, every tick, before UpdatePlayers.
	internal static void Tick(long t)
	{
		EndOwnerTick();
		if (!On) return;
		if (t == BuildTick)
		{
			if (!SyntheticPlayer.Wanted) throw new InvalidOperationException("PLAYER_CENSUS needs the synthetic player (SYNTH_PLAYER=0 is set)");
			if (Main.myPlayer != 255) throw new InvalidOperationException("PLAYER_CENSUS: Main.myPlayer is " + Main.myPlayer + ", expected 255; the control injection assumes a remote player");
			Build();
			if (PortDiagEnv.Get("PLAYER_ARMOR_FIXTURE") == "1") PlayerArmorFixture.Run();
			_phases = Schedule();
			// PLAYER_CENSUS_ONLY=<phase name>: ITERATION ONLY. Keeps the named phase and nothing else; the phase then runs
			// without the 41 phases before it, so its counts are not phase evidence. Unset, the schedule is untouched.
			string only = PortDiagEnv.Get("PLAYER_CENSUS_ONLY");
			if (!string.IsNullOrEmpty(only))
			{
				_phases = _phases.FindAll(ph => ph.Name == only);
				if (_phases.Count == 0) throw new InvalidOperationException("PLAYER_CENSUS_ONLY: no phase named " + only);
				Console.WriteLine("[PLAYER-CENSUS] ITERATION-ONLY short mode, phase " + only + " alone (not phase evidence)");
			}
			PlayerBridge.ItemUseScope = ItemScope;
			PlayerBridge.ItemUseScopeError = ItemScopeError;
		}
		if (!_built || t < FirstTick || _phaseIndex >= _phases.Count) return;
		Player p = Main.player[SyntheticPlayer.Slot];
		if (_phaseIndex >= 0) Observe(_phases[_phaseIndex], p);
		if (_phaseIndex < 0 || t - _phaseStart >= _phases[_phaseIndex].Length)
		{
			if (_phaseIndex >= 0) { _phases[_phaseIndex].Teardown?.Invoke(p); DumpSync(p); }
			_phaseIndex++;
			_phaseStart = t;
			if (_phaseIndex >= _phases.Count) { Release(p); return; }
			DumpPhaseStart(_phases[_phaseIndex]);
			_phases[_phaseIndex].Setup(p);
			DumpSync(p);
		}
		Release(p);
		// Owner-scope phase: the scope covers the controls and the whole tick after them (the controls call the entries too).
		if (OwnerOn && _phases[_phaseIndex].Owner) BeginOwnerTick(p);
		_phases[_phaseIndex].Controls(p, (int)(t - _phaseStart));
		DumpTick(p);
		SimInput.FromScript(p);
	}

	// ---- plan 72, 10b-1 owner-scope census (TRS_CENSUS_OWNER=1) -----------------------------------------------------------
	//
	// The census player is a remote player, so every branch gated on `whoAmI == Main.myPlayer` is out of reach. An owner phase
	// makes the synthetic player the local owner for its whole tick: Main.myPlayer, the mouse and Player.tileTargetX/Y are set
	// before the phase's controls and restored at the start of the next tick (EndOwnerTick), so Player.Update, the smart cursor
	// and the entries the phase calls run their owner branches. Census-only: off unless TRS_CENSUS_OWNER=1; no snapshot change.
	private static Phase OP(string name, int length, Action<Player> setup, Action<Player, int> controls, Action<Player> teardown = null)
	{
		Phase ph = P(name, length, p => { _ownerAimX = _ax + 15; _ownerAimY = _floor - 1; setup(p); }, controls, teardown);
		ph.Owner = true;
		return ph;
	}

	private static bool _achievementsTried;

	/// Vanilla's owner code reaches AchievementsHelper (HandleRunning, service 205104), which needs Main.Achievements. A dedicated
	/// server never creates it (Main.cs LoadContent, line 10805, is client only), so the census creates it once, the way that line
	/// and AchievementInitializer.Load do. Census-only: BeginOwnerTick runs only in owner phases.
	private static void MakeAchievementsForOwner()
	{
		if (_achievementsTried || Main.Achievements != null) return;
		_achievementsTried = true;
		try
		{
			FieldInfo f = typeof(Main).GetField("_achievements", BindingFlags.Instance | BindingFlags.NonPublic);
			Type init = typeof(Main).Assembly.GetType("Terraria.Initializers.AchievementInitializer");
			f.SetValue(Main.instance, Activator.CreateInstance(f.FieldType));
			init?.GetMethod("Load", BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic)?.Invoke(null, null);
			Console.WriteLine("[PLAYER-CENSUS] owner: Main.Achievements created for the census owner (census-only)");
		}
		catch (Exception e) { Console.WriteLine("[PLAYER-CENSUS] owner: Main.Achievements not created: " + e.GetType().Name + " " + e.Message); }
	}

	private static void BeginOwnerTick(Player p)
	{
		if (_ownerScoped) return;
		MakeAchievementsForOwner();
		_ownerScoped = true;
		_savedMyPlayer = Main.myPlayer; _savedMouseX = Main.mouseX; _savedMouseY = Main.mouseY;
		Main.myPlayer = p.whoAmI;
		Main.mouseX = (int)Math.Round(16.0 * _ownerAimX + 8.0 - Main.screenPosition.X);
		Main.mouseY = (int)Math.Round(16.0 * _ownerAimY + 8.0 - Main.screenPosition.Y);
		Player.tileTargetX = _ownerAimX;
		Player.tileTargetY = _ownerAimY;
		if (Main.GameViewMatrix == null)
		{
			SpriteViewMatrix view = new SpriteViewMatrix(null);
			view.SetViewportOverride(new Microsoft.Xna.Framework.Graphics.Viewport(0, 0, 1920, 1080));
			Main.GameViewMatrix = view;
			_viewMatrixMade = true;
		}
	}

	private static void EndOwnerTick()
	{
		if (!_ownerScoped) return;
		_ownerScoped = false;
		Main.myPlayer = _savedMyPlayer; Main.mouseX = _savedMouseX; Main.mouseY = _savedMouseY;
		if (_viewMatrixMade) { Main.GameViewMatrix = null; _viewMatrixMade = false; }
	}

	private static void Block(int x, int y, ushort type)
	{
		Tile t = At(x, y);
		t.active(true);
		t.type = type;
	}

	/// The vanilla reforge button's entry (Main.cs ReforgeItemInReforgeSlot), with the reforge menu open on the owner.
	private static void CallReforge()
	{
		MethodInfo m = typeof(Main).GetMethod("ReforgeItemInReforgeSlot", BindingFlags.NonPublic | BindingFlags.Static);
		if (m == null) { Console.WriteLine("[PLAYER-CENSUS] own-reforge: ReforgeItemInReforgeSlot not found"); return; }
		try { m.Invoke(null, null); Console.WriteLine("[PLAYER-CENSUS] own-reforge: called, item type " + Main.reforgeItem.type + " prefix " + Main.reforgeItem.prefix); }
		catch (TargetInvocationException e) { Console.WriteLine("[PLAYER-CENSUS] own-reforge threw " + e.InnerException); }
	}

	/// The vanilla quick craft entry (ItemSlot.cs: CraftingRequests.CraftItem(recipe, 1, quickCraft: true)) for a wood platform.
	private static void CallQuickCraft(Player p)
	{
		int r = -1;
		for (int i = 0; i < Recipe.numRecipes; i++) if (Main.recipe[i].createItem.type == ItemID.WoodPlatform) { r = i; break; }
		if (r < 0) { Console.WriteLine("[PLAYER-CENSUS] own-quick-craft: no wooden platform recipe"); return; }
		try { CraftingRequests.CraftItem(Main.recipe[r], 1, quickCraft: true); Console.WriteLine("[PLAYER-CENSUS] own-quick-craft: called, stack " + p.inventory[0].stack + " type " + p.inventory[0].type); }
		catch (Exception e) { Console.WriteLine("[PLAYER-CENSUS] own-quick-craft threw " + e.GetType().Name + ": " + e.Message); }
	}

	/// The owner-scope phases (appended before entry-reach when TRS_CENSUS_OWNER=1).
	private static List<Phase> OwnerPhases()
	{
		return new List<Phase>
		{
			// Smart cursor: a pickaxe in slot 0 and a dirt block at the aim tile (Player.Update runs SmartCursorHelper.SmartCursorLookup for the owner).
			OP("own-smart-cursor", 120, p =>
			{
				Place(p, _ax + 15, _floor);
				Give(p, ItemID.CopperPickaxe, 0, 1);
				p.selectedItemState.Select(0);
				_ownerAimX = _ax + 19; _ownerAimY = _floor - 1;
				At(_ownerAimX, _ownerAimY).ClearEverything();
				Block(_ownerAimX, _ownerAimY, TileID.Dirt);
			}, (p, r) => { }, p => { p.inventory[0] = new Item(); p.selectedItemState.Select(0); ClearRerunSlots(p); At(_ownerAimX, _ownerAimY).ClearEverything(); }),
			// Torch god: the same eight torches and the same event as the remote torch-god phase, now on the owner.
			OP("own-torch-god", 200, p => { Place(p, _ax + 15, _floor); for (int x = _ax + 6; x <= _ax + 13; x++) Torch(x, _floor - 1); Give(p, 5043, 1, 1); p.happyFunTorchTime = true; },
				(p, r) => { },
				p => { p.happyFunTorchTime = false; for (int x = _ax + 6; x <= _ax + 13; x++) At(x, _floor - 1).ClearEverything(); ClearRerunSlots(p); }),
			// QuickMount and quick buff: the same calls as the remote phases, made while the owner scope is on.
			OP("own-quick-mount", 60, p => { Place(p, _ax + 15, _floor); Give(p, ItemID.DrillContainmentUnit, 1, 1); },
				(p, r) => { if (r == 5 || r == 35) ReachCall(p, "QuickMount", new object[0]); },
				p => { if (p.mount.Active) p.mount.Dismount(p); ClearRerunSlots(p); }),
			OP("own-quick-buff", 120, p => { Place(p, _ax + 15, _floor); ClearBuffs(p); Give(p, ItemID.SwiftnessPotion, 1, 5); Give(p, ItemID.IronskinPotion, 2, 5); Give(p, ItemID.RegenerationPotion, 3, 5); Give(p, ItemID.Apple, 4, 5); },
				(p, r) => { if (r % 20 == 5) ReachCall(p, "QuickBuff", new object[0]); },
				p => { ClearRerunSlots(p); ClearBuffs(p); }),
			// Quick craft: wood in slot 1, one quick craft of a wooden platform through the vanilla entry.
			OP("own-quick-craft", 40, p => { Place(p, _ax + 15, _floor); Give(p, ItemID.Wood, 1, 20); },
				(p, r) => { if (r == 5) CallQuickCraft(p); },
				p => ClearRerunSlots(p)),
			// Reforge: an accessory in the reforge slot with the reforge menu open, then the vanilla reforge entry.
			OP("own-reforge", 30, p =>
			{
				Place(p, _ax + 15, _floor);
				Main.reforgeItem = new Item();
				Main.reforgeItem.SetDefaults(ItemID.BandofRegeneration);
				Main.InReforgeMenu = true;
			}, (p, r) => { if (r == 5) CallReforge(); },
				p => { Main.InReforgeMenu = false; Main.reforgeItem = new Item(); }),
			// Cart on the track (the remote cart-hook phase mounts the cart, type 13). The track switch service 205105 is
			// owner-only (Player.cs HitTrackSwitch runs under `bitsByte[3] && whoAmI == Main.myPlayer`), so it is counted here.
			// The hook pulls the cart onto the track; at tick 20 the hook is released and the cart rolls right over the rise
			// (x 118..122, type-1 track pieces), where the switch flag (Minecart.TrackCollision flag3) can be set.
			OP("own-cart-hook", 60, p => { Place(p, _ax + 110, _trackRow + 4); _hook = SpawnHook(p, _ax + 110, _trackRow, ProjectileID.TrackHook); }, (p, r) =>
			{
				if (r == 20) { p.RemoveAllGrapplingHooks(); p.velocity = new Vector2(8f, p.velocity.Y); }
				p.controlRight = r >= 20 && r < 60;
				if (r == 59 && p.mount.Active) _cartHooked = p.mount.Type;
			}, p => { KillHook(); if (p.mount.Active) p.mount.Dismount(p); ClearBuffs(p); Console.WriteLine("[PLAYER-CENSUS] own-cart-hook: mounted type " + _cartHooked); }),
			// Chest and banks: the owner's chest index and bank codes, as the vanilla open sets them.
			OP("own-chest", 60, p => { Place(p, _ax + 15, _floor); _chestIndex = Chest.CreateChest(_ax + 10, _floor - 2); }, (p, r) => { if (r == 5 && _chestIndex >= 0) p.chest = _chestIndex; if (r == 40) p.chest = -1; },
				p => { p.chest = -1; if (_chestIndex >= 0) Main.chest[_chestIndex] = null; _chestIndex = -1; }),
			OP("own-banks", 4 * 40, p => Place(p, _ax + 15, _floor), (p, r) => { if (r % 40 == 0) p.chest = BankChestCodes[r / 40]; }, p => p.chest = -1),
		};
	}

	private static void Release(Player p)
	{
		p.controlLeft = p.controlRight = p.controlUp = p.controlDown = p.controlJump = p.controlHook = false;
		if (_owner) p.controlUseItem = false;
	}

	private static void Observe(Phase ph, Player p)
	{
		ph.Ticks++;
		int tx = (int)((p.position.X + p.width * 0.5f) / 16f) - _ax, ty = (int)((p.position.Y + p.height) / 16f) - _floor;
		ph.MinX = Math.Min(ph.MinX, tx); ph.MaxX = Math.Max(ph.MaxX, tx);
		ph.MinY = Math.Min(ph.MinY, ty); ph.MaxY = Math.Max(ph.MaxY, ty);
		ph.MaxFallSpeed = Math.Max(ph.MaxFallSpeed, p.velocity.Y);
		if (p.velocity.Y == 0f && p.velocity.X != 0f) ph.Seen.Add("walk");
		ph.MaxSpeedX = Math.Max(ph.MaxSpeedX, Math.Abs(p.velocity.X));
		if (p.jump > 0) ph.Seen.Add("jump");
		if (p.wet) ph.Seen.Add("wet");
		if (p.lavaWet) ph.Seen.Add("lava");
		if (p.honeyWet) ph.Seen.Add("honey");
		if (p.shimmerWet) ph.Seen.Add("shimmerWet");
		if (p.shimmering) ph.Seen.Add("shimmering");
		if (p.lavaImmune) ph.Seen.Add("lavaImmune");
		if (p.breath < p.breathMax) ph.Seen.Add("breath");
		if (p.grapCount > 0) ph.Seen.Add("grapple");
		if (p.wings > 0 && p.wingTime < p.wingTimeMax) ph.Seen.Add("flew");
		if (p.carpetTime > 0 && p.carpetTime < ph.LastCarpetTime) ph.Seen.Add("carpet");
		ph.LastCarpetTime = p.carpetTime;
		if (p.dashDelay != 0) ph.Seen.Add("dash");
		if (p.isPerformingJump_Cloud) ph.Seen.Add("cloud");
		if (p.slideDir != 0) ph.Seen.Add("wallslide");
		if (p.dead) ph.Seen.Add("dead");
		if (p.mount.Active) ph.Seen.Add("mount");
		if (p.onTrack) ph.Seen.Add("onTrack");
		if (p.pulley) ph.Seen.Add("rope");
		if (_respawned && !p.dead) ph.Seen.Add("respawned");
		if (_hook >= 0) { Projectile h = Main.projectile[_hook]; ph.Seen.Add(h.active && h.type == ProjectileID.Hook ? "hookAi" + (int)h.ai[0] : "hookGone"); }
		if (p.statLife < p.statLifeMax2) ph.Seen.Add("hurt");
		if (p.gfxOffY != 0f) ph.Seen.Add("stepOffset");
		if (p.controlDown && p.velocity.Y > 0f) ph.Seen.Add("dropDown");
		ObserveItems(ph, p);
		ObserveEquipment(ph, p);
	}

	// ---- entry reach (ABI 34 gate I8) -------------------------------------------------------------------------------

	private static readonly string[] ReachNoArgs =
	{
		"UpdateLuckFactors", "RecalculateLuck", "UpdateBiomes", "Update_TimerCrit", "Update_SnappingStone", "Update_HarpyCharm",
		"Update_SnakeBand", "Update_AmmoCycler", "Update_SentryBackpack", "TryToResetHungerToNeutral",
		"UpdateAbigailStatus", "UpdateStormTigerStatus", "RefreshInfoAccsFromTeamPlayers", "CanUseStressBall", "CountBuffs",
	};

	private static void EntryReach(Player p, int r)
	{
		if (r == 0)
		{
			Console.WriteLine("[PLAYER-CENSUS] entry-reach: calling the unreached wrappers once per tick");
			SpawnTarget(_ax + 18, _floor); // the target for the NPC entries (ABI 35), killed at the end
		}
		NPC npc = _target >= 0 ? Main.npc[_target] : null;
		foreach (string name in ReachNoArgs) ReachCall(p, name, new object[0]);
		ReachCall(p, "UpdateStarvingState", new object[] { false });
		ReachCall(p, "AddCoinLuck", new object[] { p.Center, 1 });
		ReachCall(p, "ClearBuff", new object[] { 0 });
		ReachCall(p, "FindBuffIndex", new object[] { 0 });
		ReachCall(p, "GrantPrefixBenefits", new object[] { p.inventory[0] });
		ReachCall(p, "RefreshAutoKitingFromItemTypeAndSlot", new object[] { 0, 0 });
		ReachCall(p, "SpawnHallucination", new object[] { p.inventory[0] });
		ReachCall(p, "RollBadLuck", new object[] { 25 });
		ReachCall(p, "RollOnlyBadLuck", new object[] { 25 });
		ReachCall(p, "RollOnlyBadLuckExtreme", new object[] { 25 });
		ReachCall(p, "HurtLifeRegen", new object[] { 0 });
		// ABI 35 (units 37..42): the dodges, the hurt and death family, the spawn points, the teleports and the NPC contact
		// helpers. A reflection call with valid arguments; an NPC entry runs against the target above.
		ReachCall(p, "ShadowDodge", new object[0]);
		ReachCall(p, "BrainOfConfusionDodge", new object[0]);
		ReachCall(p, "NinjaDodge", new object[0]);
		ReachCall(p, "SetOrRequestSpectating", new object[] { -1 });
		ReachCall(p, "Hurt", new object[] { PlayerDeathReason.ByCustomReason("PLAYER_CENSUS"), 1, 0, false, false, false, -1, true });
		ReachCall(p, "Hurt", new object[] { PlayerDeathReason.ByCustomReason("PLAYER_CENSUS"), 1, 0, true, false, false, -1, true });
		ReachCall(p, "KillMe_DustExplosion", new object[] { PlayerDeathReason.ByCustomReason("PLAYER_CENSUS"), 0 });
		if (r == 3) ReachCall(p, "UpdateDead", new object[0]);
		if (r == 4) ReachCall(p, "Ghost", new object[0]);
		if (r == 5) ReachCall(p, "KillMe", new object[] { PlayerDeathReason.ByCustomReason("PLAYER_CENSUS"), 9999.0, 0, false });
		if (r == 6) ReachCall(p, "Spawn", new object[] { PlayerSpawnContext.ReviveFromDeath });
		if (r == 7) ReachCall(p, "Spawn_SetPositionAtTeamSpawn", new object[] { PlayerSpawnContext.ReviveFromDeath });
		if (r == 8) ReachCall(p, "Spawn_SetPositionAtWorldSpawn", new object[0]);
		ReachCall(p, "Spawn_SetPosition", new object[] { _ax + 15, _floor });
		ReachCall(p, "FindSpawn", new object[0]);
		ReachCall(p, "ChangeSpawn", new object[] { _ax + 15, _floor });
		ReachCall(p, "RemoveSpawn", new object[0]);
		ReachCall(p, "Teleport", new object[] { p.Center, 0, 0 });
		if (r == 10) ReachCall(p, "Shellphone_Spawn", new object[0]);
		if (r == 12) ReachCall(p, "MagicConch", new object[0]); // ABI 35 unit 40b: the conch searches (teleport_search.rs)
		if (r == 14) ReachCall(p, "DemonConch", new object[0]);
		if (r == 16) ReachCall(p, "TeleportationPotion", new object[0]); // ABI 35 unit 40: its teleport to the spawn tile (CALL 792 and Teleport)
		if (npc != null)
		{
			ReachCall(p, "StatusFromNPC", new object[] { npc });
			ReachCall(p, "StatusToNPC", new object[] { BuffID.Poisoned, _target });
			ReachCall(p, "StatusToPlayerPvP", new object[] { BuffID.Poisoned, p.whoAmI });
			ReachCall(p, "OnHit", new object[] { p.Center.X, p.Center.Y, npc });
			ReachCall(p, "CollideWithNPCs", new object[] { new Rectangle((int)p.position.X, (int)p.position.Y, p.width, p.height), 10f, 1f, 10, 10, 0 });
			ReachCall(p, "ApplyDamageToNPC", new object[] { npc, 10, 1f, 1, false, "PLAYER_CENSUS", 0, 0 });
			ReachCall(p, "ApplyDamageToNPC", new object[] { npc, 10, 1f, 1, false, PlayerNPCHitSource.FromOther("PLAYER_CENSUS") });
			ReachCall(p, "GiveImmuneTimeForCollisionAttack", new object[] { 0 });
			ReachCall(p, "CanNPCBeHitByPlayerOrPlayerProjectile", new object[] { npc, null });
		}
		if (r == 79)
		{
			p.coinLuck = 0f;
			if (npc != null) { Main.npc[_target].active = false; _target = -1; }
		}
	}

	private static void ReachCall(Player p, string name, object[] args)
	{
		// By name and parameter count: the overloads of ApplyDamageToNPC (8 and 6 parameters) are both reached.
		MethodInfo m = null;
		foreach (MethodInfo c in typeof(Player).GetMethods(BindingFlags.Instance | BindingFlags.Static | BindingFlags.Public | BindingFlags.NonPublic))
			if (c.Name == name && c.GetParameters().Length == args.Length) { m = c; break; }
		if (m == null) { Console.WriteLine("[PLAYER-CENSUS] entry-reach " + name + ": no method with " + args.Length + " parameters, not called"); return; }
		try { m.Invoke(p, args); }
		catch (TargetInvocationException e) { Console.WriteLine("[PLAYER-CENSUS] entry-reach " + name + " threw " + e.InnerException); }
		catch (Exception e) { Console.WriteLine("[PLAYER-CENSUS] entry-reach " + name + " failed: " + e.GetType().Name); }
	}

	// ---- report ------------------------------------------------------------------------------------------------

	private static List<(int Id, string Name)> Entries()
	{
		List<(int, string)> list = new List<(int, string)>();
		foreach (FieldInfo f in typeof(PlayerEntry).GetFields(BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public))
		{
			if (!f.IsLiteral || f.FieldType != typeof(int) || f.Name == "Slots" || f.Name == "SelfTest" || f.Name == "FirstItemEntry") continue;
			// Names a CALL-only use shares (none today); every other constant is an entry.
			list.Add(((int)f.GetRawConstantValue(), f.Name));
		}
		list.Sort((a, b) => a.Item1.CompareTo(b.Item1));
		return list;
	}

	/// At exit, from the oracle's exit path.
	internal static void Report()
	{
		if (!On) return;
		long native = 0, managed = 0, failures = 0;
		List<string> perEntry = new List<string>(), unreached = new List<string>();
		var declinedList = new List<string>();
		int unitCount = PlayerBridge.UnitCount;
		long[] un = new long[unitCount], um = new long[unitCount], uf = new long[unitCount];
		foreach (var (id, name) in Entries())
		{
			long n = PlayerBridge.NativeCalls(id), m = PlayerBridge.ManagedCalls(id), f = PlayerBridge.Failures(id);
			native += n; managed += m; failures += f;
			int u = id / 16;
			if (u < unitCount) { un[u] += n; um[u] += m; uf[u] += f; }
			long dc = PlayerBridge.DeclinedCalls(id); if (dc > 0) declinedList.Add(id + "-" + name + ":" + dc);
			if (n + m + f == 0) unreached.Add(id + "-" + name);
			else perEntry.Add(id + "-" + name + ":" + n + "/" + m + "/" + f);
		}
		List<string> units = new List<string>();
		for (int u = 1; u < unitCount; u++) if (u == 1 || u >= 6) units.Add(u + "-" + PlayerBridge.UnitName(u) + ":" + un[u] + "/" + um[u] + "/" + uf[u]);
		string segments = "";
		for (int k = 0; k < 5; k++) segments += (k == 0 ? "" : " ") + (k + 1) + ":" + PlayerBridge.BodySegmentRuns(k) + "/" + PlayerBridge.BodySegmentFailures(k);
		Console.WriteLine("[PLAYER-CENSUS] live=" + (PortDiagEnv.PlayerLive ? 1 : 0) + " phases=" + Math.Min(_phaseIndex, _phases == null ? 0 : _phases.Count) + "/" + (_phases == null ? 0 : _phases.Count)
			+ " nativeCalls=" + native + " managedCalls=" + managed + " failures=" + failures + " " + CensusArena.Note);
		Console.WriteLine("[PLAYER-CENSUS] entries native/managed/failures: " + string.Join(" ", perEntry));
		Console.WriteLine("[PLAYER-CENSUS] declined (routed to managed per call, not failures): " + (declinedList.Count == 0 ? "none" : string.Join(" ", declinedList)));
		{
			int famTypes, famZeros; ulong famSum; var famLines = new List<string>();
			PlayerBridge.ArmorFamilyCounts(out famTypes, out famSum, out famZeros, famLines);
			Console.WriteLine("[PLAYER-CENSUS] armor family 1 native per type (type:count): " + string.Join(" ", famLines)
				+ " | types=" + famTypes + " zero=" + famZeros + " sum=" + famSum + " entry496native=" + PlayerBridge.NativeCalls(PlayerEntry.GrantArmorBenefits));
		}
 		foreach (var kv in _itemErrors) Console.WriteLine("[PLAYER-CENSUS] item use threw x" + kv.Value + ": " + kv.Key);
		Console.WriteLine("[PLAYER-CENSUS] unreached entries: " + (unreached.Count == 0 ? "none" : string.Join(" ", unreached)));
		Console.WriteLine("[PLAYER-CENSUS] units native/managed/failures: " + string.Join(" ", units) + " (units 1-5 are entry 16; 17-19 share entry 272 ItemCheck_Shoot, counted in 17; 25-27 share entry 400 UpdateBuffs, counted in 25; 32-33 share entry 512 ApplyEquipFunctional, counted in 32; body segments yielded/failed " + segments + ")");
		if (_phases == null) return;
		foreach (Phase ph in _phases)
		{
			Console.WriteLine("[PLAYER-CENSUS] phase " + ph.Name + ": ticks=" + ph.Ticks + " x=" + (ph.Ticks == 0 ? "-" : ph.MinX + ".." + ph.MaxX) + " feetRow=" + (ph.Ticks == 0 ? "-" : ph.MinY + ".." + ph.MaxY)
				+ " maxFallSpeed=" + ph.MaxFallSpeed.ToString("0.00") + " maxSpeedX=" + ph.MaxSpeedX.ToString("0.00") + " seen=" + (ph.Seen.Count == 0 ? "none" : string.Join(",", ph.Seen)));
		}
	}
}
