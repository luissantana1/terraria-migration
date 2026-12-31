# Plan 88: faster searches for targets in translated mods

Status: **built and checked by scripts 2026-12-30; not yet played.** Changes the translator, its runtime and the mod loader; never a mod's own code. Mods must be translated again (`made` 18).

## What was found

- Calamity has about 450 loops over all creatures; 153 ask `CanBeChasedBy`, 71 also ask for a free line of sight, and in at least 23 of those the line is looked along *before* the distance is known (counted by
  text, so roughly).
- Stress run (200 NPCs, 1,000 shots), translator 17: 36 ms a tick; `tiny_flare_ai` 4.3 ms (334 calls), `draconic_spark_ai` 0.7 to 2.4 ms, depending on how many there are. Usual fight (20 NPCs, 60 shots): 6 to 7 ms of the 16.7 a tick has.
- **A mistake of ours:** `NPC.CanBeChasedBy` is translated without `chaseable`, `dontTakeDamage` and `immortal`, and with a `life > 0` that vanilla does not ask (`Code.cs`, "NPC.CanBeChasedBy";
  vanilla: `NPC.cs:91304`). So shots and minions of mods aim at target dummies and at creatures that cannot be hurt just then.

## Steps (one go: one build, one translation of Calamity, one check at the end)

1. **`CanBeChasedBy` as vanilla has it**, with `ignoreDontTakeDamage`. The game works the answer out, one value beside those a search already brings, so it is right and also cheaper than the five looks of now.
2. **Line of sight last.** Where a loop's conditions only read, the translator asks the cheap ones first and `Collision.CanHit` at the end: within one `&&`, and from an outer `if` into the inner one when
   nothing but plain reading stands between them. The answer is the same, as none of them changes anything. Where that is not certain the code stays as it is, and the report counts both.
3. **Only creatures that can be a target.** A loop over all creatures whose whole body stands behind `CanBeChasedBy` goes through a list of those only, in the same order. What the body itself changes is seen
   as before: the condition is still asked for each one.
4. **Boss fight as a third measurement**, as the stress run is no real fight: one Calamity boss with a usual number of shots.

## Checks

- Each of 2 and 3 is timed alone first; what gains nothing is not kept.
- Small test mods: a dummy, an invulnerable creature, an unchaseable one; the same loop in both orders gives the same target, over many random places.
- Calamity before and after with step 1 in both: same calls, same end position of the player, no function left out. Vanilla's fingerprint unchanged. The mod and translator tests.

## What to expect

A guess from the numbers above, not a measurement: 3 to 5 ms less in the stress run, next to nothing in a usual fight. Step 1 is worth it for how the game plays, not for speed.

## Not in this plan

The start of the game with mods (3.6 s, cause unknown), entering a world (0.7 s), vanilla's check of shots against creatures.

## What came of it

1. **Built.** `npc::CHASED` (`Npc::can_be_chased`), worked out by the game with vanilla's own function.
2. **Built** (`mod-translator/src/Late.cs`). 39 places in Calamity (`/* late */` in its code; the report does not count them). `draconic_spark_ai` 1.85 to 0.36 ms a tick; `tiny_flare_ai` asks no line and stays at 5.5.
3. **Not kept.** Tried on `HomeInOnNPC`, timed alone: 5.5 ms with it and without it.
4. **Built:** `trs_host … --boss calamity_mod:yharon`: the boss is called when it is not there, its life goes down over the run, the player cannot be hurt; `[BOSS]` says how often it was called, its way, the most
   shots and creatures, and the ticks the player was dead. Ten bosses, 3,600 ticks each with 60 shots of the mod around: 3.5 to 5.7 ms a tick. Eight stay the whole time or nearly; the Perforators and the Hive
   Mind leave again and again, as they do outside of the Crimson and the Corruption, so those two were not seen in a whole fight.

**What the boss fights showed, both faults of the translator:**
- *Names of pictures.* 197 of Calamity's drawn pictures had names of more than 64 letters, which the game does not take. The Plaguebringer Goliath's charge so switched off `player_draw`, all of
  Calamity's extra drawing, until the next start. Such names are shortened now (`Short` in `Drawn.cs`). Pictures are also looked up by name in a set instead of one by one (`show.rs`): `player_draw` 4.3 to 0.85 ms in the stress run.
- *What the maker writes.* A new shot or creature got the first values of its own variables, its `SetDefaults` and `OnSpawn` at its first tick, after its maker had written into it, so that was lost. The
  Devourer of Gods' rift closed at once and it flew away for good after its first phase; the mark of a rogue's **stealth strike** (more than 150 places) was lost as well. Whoever reaches a new one first
  now begins it (`mod-translator/src/Young.cs`), and the list of its variables is made at the end, when all are known. Checked with `LandTest` (`what_the_maker_writes_stays`) and with the Devourer, which now goes
  through its rifts. Stealth strikes themselves were not tried in the game.

**Times**, 300 ticks: stress run 39.7 ms a tick with step 1 alone, 37.7 with step 2 (same calls), 33.7 with the pictures (same calls); usual fight 7.4 to 7.3. The 36 ms from before this plan are not comparable: which
creatures are aimed at has changed, and with it how many shots fly.

Still thrown by the mod, one shot each, only where the measuring run makes these shots without their weapon: `telekinetic_blast`, `telekinetic_enemy_grab`.
Known gap: a shot of the same kind that takes the place of one switched off (`active = false`, without `Kill`) in the tick before keeps its variables, unless the maker names the kind.
