# Player unit port (ABI 34, buffs / equipment / regen): shared brief

Units 25..36 of the player module (plan 58, ABI 34): buffs A/B/C, buff ops, ResetEffects, equips, armor, equip functions
A/B, set bonuses, luck and regen. Policy: port first, smoke checks only (memory: "port now, validate later"). Parity is
not the gate for this ABI. Aim for the same arithmetic and the same order of random draws anyway, so a later parity
pass is cheap.

Everything in `plans/player-unit-brief.md` (ABI 32) and `plans/player-itemcheck-brief.md` (ABI 33) applies: state, CALL,
services, presentation ids, draw rules, semantics to keep, admitting, tests. This brief adds only what is new here.

## Status (2026-11-28)

Admission is **per entry**, not per unit. `ADMITTED` is false in all twelve units; each unit's `admits(entry)` lists the
entries it has ported, and the dispatch arm for an admitted entry calls the ported function.

| Unit | State | Admitted entries |
|---|---|---|
| u28_buff_ops | partly ported | 9: AddBuff, DelBuff, ClearBuff, FindBuffIndex, CountBuffs, UpdateProjectileCaches, ResetProjectileCaches, UpdateImmunity, AdjustRemainingPotionSickness |
| u29_reset | partly ported | 1: UpdatePermanentBoosters |
| u30_equips | partly ported | 1: IsItemSlotUnlockedAndUsable |
| u34_sets | partly ported | 4: UpdateSnakeBand, UpdateAmmoCycler, UpdateSentryBackpack, CapAttackSpeeds |
| u35_luck | partly ported | 5: RollLuck, RollBadLuck, RollOnlyBadLuck, RollBadLuckExtreme, RollOnlyBadLuckExtreme |
| u36_regen | partly ported | 1: ApplyManaRegenerationDelay |
| u25, u26, u27, u31, u32, u33 | stubs at 2026-11-28; since ported (see the status sections at the end) | 2026-11-30: u31 admits 496; the others none |

Twenty entries are admitted across the six partly ported units (entry 566 is un-admitted; see below). The dispatch arms for them number more than that
because a few arms are continuation plumbing inside ported functions, not entry arms.

## What the census establishes, and what it does not

`PLAYER_CENSUS=1 PLAYER_LIVE=1`, 7,000 ticks, all 40 phases (build `fd6726d7c8a7`, `reports/run-server-547716.log`):

- **13 of the admitted entries (then 21, 566 now un-admitted) are called natively** and the bridge records no failure for them: AddBuff (118),
  DelBuff (1), ClearBuff (6968), FindBuffIndex (6943), UpdateProjectileCaches (6999), ResetProjectileCaches (6999),
  UpdateImmunity (6968), AdjustRemainingPotionSickness (2), UpdatePermanentBoosters (6968), IsItemSlotUnlockedAndUsable
  (338104), CapAttackSpeeds (6968), RollLuck (2539), ApplyManaRegenerationDelay (125).
- **8 of the 21 have zero native calls** and are untested, not verified:
  - CountBuffs: no census phase reaches it. Its managed caller is not traced.
  - UpdateSnakeBand, UpdateAmmoCycler, UpdateSentryBackpack: the census has no item for any of them.
  - RollBadLuck, RollOnlyBadLuck, RollBadLuckExtreme, RollOnlyBadLuckExtreme: they need negative luck. The census only sets
    positive luck (Lucky Horseshoe).
- **What "no failure" means here:** the `failures` counter is what the bridge records. It is not a comparison against the
  managed result for any value, and the census does not hash per entry. A zero failure count shows the entry ran without a
  recorded native error. It does not show the entry is correct in any branch.
- The live-arm hash and the default arm's `mybase` hash are not part of this check.

## Item table (ABI 34 rows)

The table grows from 61 to 101 rows: armor 61..80 (`GetEffectiveArmor` 0..19, which covers armor, accessories and vanity),
dye 81..90, misc equips 91..95, misc dyes 96..100 (`PLAYER_ITEM_ROW_ARMOR`, `_DYE`, `_MISC_EQUIP`, `_MISC_DYE`). An
entry gets 0, 61 or 101 rows, decided by Rust (`trs_player_item_rows`) and cached per entry. An entry whose table does not
reach an equipped object's row runs managed. The C# side is `PlayerItems.cs` (`EquipAt`, `ItemRowArmor` and the rest).

## Failure counter: what "failures" means

`failures` (PlayerBridge.cs, around line 744) counts native refusals and exceptions only. It increments when `RunPump`
returns a non-zero status or throws (caught as status -100), and then the player is rolled back. Nothing compares native
output with managed output. So "0 failures" for an entry means it ran without a native refusal or exception, and nothing
more. Value agreement is not established by any census count in this brief.

## CountBuffs (452): caller trace

`CountBuffs` has one managed caller, `QuickBuff`. `QuickBuff` is called from two places: the radial quickbar branch of
`Player.Update` (pristine Player.cs 25355), and `TriggersSet.CopyInto` (GameInput/TriggersSet.cs 803). The quickbar branch
sits inside `if (i == Main.myPlayer && !isControlledByFilm)` (Player.cs 24957). So `CountBuffs` runs only for the local
player, when the quick-buff input is pressed. It is reached from client input, not from the server update or any census
phase. It is not dead code. A server-side census cannot reach it.

## Unreachable by the census as scoped (547, 548, 549)

`UpdateSnakeBand` (547), `UpdateAmmoCycler` (548) and `UpdateSentryBackpack` (549) run from `Player.Update` (pristine
24758-24760), inside `if (Main.myPlayer == i)` (24750). `ItemUseScope` wraps only `ItemCheckWrapped`, so during the census
the synthetic player is a remote player and these updates never run. Wearing the three items does not help: each body only
decrements a cooldown (`repeatWhipsResetCooldown`, `ammoCyclingCooldown`, `accSentryBackpackGrabCooldown`), and the census
does not run the update that would set the cooldowns. They are reachable by the ABI 35 one-call update, which runs
`Player.Update` through the pump, or by the client player play test. Widening `ItemUseScope` to the whole update would
change every per-entry count and hash already recorded (ABI 32, ABI 33), so it is not done in this ABI. Decision recorded
for the plan owner.

## Census phases

The ABI 34 phases follow the ABI 33 item phases: armor-sets (fourteen armor sets in turn), accessories-1 and accessories-2,
potions, debuffs and regen, in `csharp/server/PortDiag/PlayerCensus.cs`. Each phase clears its buffs at the end, because
buff timers only run down on the owner.

## Verification done

- `cargo test -p terraria_rs`: 1047 passed, 0 failed (before the scaffolding commit and unchanged by it).
- `build-server` and `build-host`: csc exit=0 errors=0.
- The census arm above.

## Not done

- Units 25, 26, 27, 31, 32 and 33 are stubs and need their unit ports (step 3).
- The eight zero-count entries need a census phase that reaches them (for example a snake band, ammo cycler, sentry
  backpack, or a bad-luck condition), or a reason recorded for leaving them unreached.
- No hash comparison, sweep or mutant control is run for any entry. That is parity work and waits until the user asks.

## Comparing the two census arms

Each comparison is a pair of arms, managed (`PLAYER_CENSUS=1`) and live (`PLAYER_CENSUS=1 PLAYER_LIVE=1`), run on the same
build. Each arm's build id is in its `[run-config]` line. The `rng=` column (`Main.rand.inext`) is removed before the
lines are compared. This is the established practice (plan 58 records ABI 33 the same way). Its cost has two halves, and
both matter:

- It makes the comparison robust to the known harness flake, which shows up in the `rng=` column.
- It makes the comparison blind to any genuine draw-count divergence, because that divergence also shows up in the
  `rng=` column.

So a pair that matches without `rng=` shows that the state, not the draw count, agrees. It says nothing about the draws.

## Census result at build `cfe8540b98c6` (8,000 ticks, 41 phases)

- **Per-entry, live arm** (`reports/run-server-551978.log`): 13 of the 21 admitted entries are called natively, with no
  recorded failure. The same 13 as before. CountBuffs, the three set-band entries and the four bad-luck entries are zero.
  The new `lucky-coin` phase (negative luck, Tax Collector's Stick of Doom) reports `hitNpc`, but `RollBadLuck` (564) is
  still zero. The entry wrapper is present in the rewritten server source, so the coin branch was not reached, or not in
  the form this phase drives. The cause is not established. 565, 566 and 567 are zero: their managed callers (TryToPoop,
  PlayGuitarChord, natural NPC spawn) are not triggered by any phase, and no caller of 565 was found.
- **Comparison, managed arm vs live arm, same build `cfe8540b98c6`**, `rng=` column removed: the first 3,720 ticks are
  identical. From tick 3721 the state hash differs in one live run and not in the other. See the next section.
- **Repeat live run:** the same build, run again, diverges from managed at tick 3721 (state hash). The first run did not.
  Both runs are on the same build with the same switches.

## Comparing the two census arms: the result

Build `cfe8540b98c6` for both arms (`[run-config]` lines in `reports/run-server-551639.log`, managed, and
`reports/run-server-551978.log`, live). Managed: 8,000 ticks, nativeCalls 0. Live: 8,000 ticks, nativeCalls 782,088.

- With `rng=` removed: the two arms are identical for all 8,000 ticks.
- With `rng=` kept: they differ in the rng column for ticks 3353 to 7320 (measured, first and last differing tick). In that
  window the live arm reads 3 draws behind managed, with occasional wraps, while the state hash stays identical. This is the
  rng-column flake's signature. The state does not diverge, but the draw count does, in that window.
- A repeat live run on the same build differs from managed in the state hash from tick 3721 on. That is the wall-clock
  pattern the validation notes describe at about 3,720 ticks, and it is not yet attributed. It is not reproduced as a
  deterministic result and is not evidence of a port defect. Two live runs of one build already disagree with each other,
  so the live arm is not deterministic at this length.

What the match establishes: one live run of this build agrees with managed on the whole state, for 8,000 ticks, without the
rng column. It is a whole-state claim. It does not attribute correctness to any of the entries. Because the rng column
is removed, the comparison is blind to the draw-count difference in the 3353-7320 window, which is measured above and is
not explained.

## Bad-luck entries: callers of the Player methods (pristine source, all textual occurrences checked)

Only calls that resolve to the Player method count. The NPC class has its own `RollOnlyBadLuck` and `RollBadLuckExtreme`
(NPC.cs 5373 and 5378); the NPC natural-spawn calls (NPC.cs 925, 1578, 2449, 4630, 4635) use those, not the Player entries.

| Entry | Player method | Callers in pristine | Category |
|---|---|---|---|
| 564 RollBadLuck | Player.cs 18856 region | ProcessHitAgainstNPC (Player.cs 44815, Lucky Coin, sItem 3351); GetClosestRollBadLuck, static, which has no caller found | Has a caller. The census hit the coin target and the entry was still zero, so the branch did not run as driven. Cause not established. |
| 565 RollOnlyBadLuck | Player.cs 18312 | CommonDropScalingWithOnlyBadLuck.cs:17 (`info.player.RollOnlyBadLuck`), an item drop rule | Has a caller. Untriggered: it needs an NPC kill whose drop rule uses this rule. Not dead. |
| 566 RollBadLuckExtreme | Player.cs 18317 | **none** in the pristine source | **Dead code by search**: no caller in any pristine file. The NPC's own method is a different entry. |
| 567 RollOnlyBadLuckExtreme | Player.cs 18322 | TryToPoop (Player.cs 19042, seated on a toilet); PlayGuitarChord (Player.cs 47166) | Has callers. Untriggered: needs the toilet seat or a guitar chord. |

Correction to the earlier census note: NPC natural spawn does **not** reach entry 567. Those calls are on the NPC class.

## Determinism control: two managed runs (build `cfe8540b98c6`, 8,000 ticks)

Five runs of one build: managed `m` (run-server-552933), managed `mA` and `mB` (run-server-553373 and its pair), live `l1`
(run-server-551978) and live `l2` (the repeat). First divergence, `rng=` removed (state), and with `rng=` kept (draw count):

| Pair | State (rng-free) first diff | Rng-kept first diff |
|---|---|---|
| m vs l1 | none in 8,000 ticks | 3353 |
| m vs mA | 5801 | 3300 |
| m vs mB | 5801 | 2177 |
| mA vs mB | 7881 | 2177 |
| l1 vs l2 | 3721 | 3464 |
| l2 vs m | 3721 | 3353 |

**Reading.** The managed runs are not stable across runs. Managed `mA` and `mB` diverge from managed `m` in state at tick 5801,
and in draw count at 2177 (the earlier line), before any live-versus-managed difference. So the oracle and harness are
nondeterministic on their own, with the port's native path off. That is the first branch of the control: the nondeterminism
is in the oracle or the harness, not the port. It is not proof that the port adds none on top, because the baseline is
itself noisy. A rng-excluded match, like `m` against `l1`, is one outcome among several. It does not establish reproducible
agreement, and it cannot support an acceptance claim on its own.

Consequence for the ABI 33 and ABI 34 hash claims: they were taken as matches from single pairs of runs. Under this control,
a single match is weaker evidence than it was recorded as.

## Decision for the owner of ABI 34: entry 566 (RollBadLuckExtreme)

Entry 566 is admitted and ported, and nothing in the pristine source calls it. Its Player method has no caller, and the
identically named NPC method is a different entry. So this is not a coverage gap: it is ported code that nothing can reach.
Whoever owns the completion of ABI 34 should decide whether 566 stays admitted at all. Options: keep it admitted, on the
argument that a later source or a mod might call it; or unadmit it, so its dispatch arm returns `PLAYER_ERR_NOT_ADMITTED`
and the port stops claiming a behaviour nothing exercises. This is a decision, not a note, and it is not taken here.

## Determinism of the managed oracle (census off): what is established

Census off, build `cfe8540b98c6`, two managed arms per length:

- **600 ticks: identical** (rng kept). Both arms hash `54776527fc73ef34…`, the same as `oracle/mybase.txt`.
- **2,000 ticks: identical** (rng kept).
- **8,000 ticks: diverge.** The first differing line is tick 2304 (line 2305). At that tick `hash`, `he`, `htile`,
  `guc` and `time` are identical. Only `rng` differs, 55 against 51. The previous line (tick 2303) matches on every
  column, including `rng=45`. So the draw count moves first, and the state has not yet diverged at that tick. The state
  diverges later, at tick 6500 (line 6501).

Both halves matter. The projectile and NPC evidence stands: every one of those arms was 600 ticks, and each reproduced
`mybase`, which this run has confirmed independently. The Player module's 8,000-tick claims do not stand as recorded,
because a single match at a length where the managed arms disagree is one draw from a distribution.

This supersedes the earlier "rng flake" framing. It is not a drift in one column. It is the managed oracle being
nondeterministic beyond some length with the native path off, and the draw count is where it first shows.

## Managed oracle boundary: census off, two managed arms per length (build `cfe8540b98c6`)

| Length | Result | First rng difference | First state difference (rng removed) |
|---|---|---|---|
| 600 | identical; both = `oracle/mybase.txt` | none | none |
| 2,000 | identical (one pair) | none | none |
| 4,000 | diverge | line 2676 (tick 2675): 13 vs 10, all state columns equal | line 3101 (tick 3100): items 32 vs 31 |
| 8,000 | diverge | line 2305 (tick 2304): 55 vs 51, all state columns equal | line 6501 (tick 6500) |

**Ceiling.** Only 600 ticks reproduced across runs. A 2,000-tick match is one pair, and the 4,000- and 8,000-tick pairs
diverge. The onset tick varies between pairs (2304, 2675), so no single length is a sharp boundary. For evidence, treat
600 ticks as the admissible length. Runs beyond it need several pairs to establish agreement, and one match proves nothing.

**Mechanism shape.** The draw count moves first, with every state column equal at that tick. The state then diverges
later, and the first state difference is an item count (items 32 against 31 at tick 3100). So an upstream draw difference
propagates into state. The source of the draw difference is not named.

## RNG thread attribution (diagnostic, managed only, census off, 4,000 ticks)

Audit build `5d2226060420`, instrumented. It is not comparable with the uninstrumented pairs (build `cfe8540b98c6`).
Log `reports/run-server-558519.log`. Counted window: oracle ticks 0 to 3,999, game updates 65,655 to 69,654.

| Thread | Role | Draws | To `Main.rand` | To other generators | Instances | Non-main draws in the window |
|---|---|---|---|---|---|---|
| 1 | main (writes the trace) | 11,109,682 | 10,413,343 | 696,339 | 1,039 | (main) |
| 4 | non-main | 19 | 8 | 11 | 2 | none: all at game update 0 (startup, before tick 0) |
| 10 | non-main | 2,370 | 0 | 2,370 | 3 | none: last at game update 65,640, 15 updates before tick 0 |

Reading. In this run no non-main draw falls inside the counted window. Thread 10 stops before the window opens and never
draws on `Main.rand`. Thread 4 draws on `Main.rand` eight times, but only at startup. The in-window draw-count divergence
(from tick 2304 in census-off pairs) is therefore not explained by a non-main thread in this run.

Two findings remain open:
- Thread 4's eight startup draws on `Main.rand` are unsynchronised with the main thread's startup draws. Whether they
  interleave is not recorded. If they do, the sequence of values the main thread receives is timing-dependent even when the
  count is not. That is a correctness question for shipped code, for the user to decide.
- The `NpcBridge.ReadRng`/`WriteRng` concern (shared generator state across the native boundary) is not checked here.

**Limits.** (1) The audit covers only draws that go through `UnifiedRandomBridge` (Peek, Next, Next(max), Next(min,max),
NextDouble, NextBytes). A thread that draws without the bridge is invisible to this audit, so the thread list is a lower
bound, not a census. (2) One run. Thread 10's draw count was 2,391 in the first audit and 2,370 in this one, so counts vary
between runs.

**Build identity caveat.** The `build=` value in `[run-config]` is a hash of the executable, and it changes on every rebuild
of identical source (`39b3f2c7bca0` and `47cd1a300aff` from the same tree). It identifies a binary, not a source. Earlier
"same build" comparisons were valid only because no rebuild happened between those runs. Source identity should be recorded
by git commit.

## Deliberate un-admission: entry 566 (`RollBadLuckExtreme`)

Entry 566 is un-admitted by decision of the owner of ABI 34. `RollBadLuckExtreme` has no caller anywhere in the pristine
source (every textual occurrence checked), so nothing can reach it, and its admission asserted a status nothing could
exercise. The ported code is retained in `player/u35_luck.rs` with a comment. `admits()` no longer lists 566, so routing
does not reach it, and `player.rs` asserts that it stays un-admitted. This is recorded as a deliberate un-admission, not an
omission. It is reversible: add the entry back to `admits()` and remove the assertion if the owner decides otherwise.
The admitted count for ABI 34 is therefore 20 distinct entries, not 21.

## Unit 31 (`GrantArmorBenefits`, entry 496): phase plan (pristine Player.cs 13201-14050)

**Unconditional writes, identified from source** (every path through the method):
- 13203 `int type = armorPiece.type;`
- 13204 `RefreshInfoAccsFromItemType(type);` and 13205 `RefreshMechanicalAccsFromItemType(type);`: unconditional calls to
  other methods, which write many fields. They are managed CALLs, not ported here.
- 13219 `statDefense += armorPiece.defense;` and 13220 `lifeRegen += armorPiece.lifeRegen;`: unconditional writes.

These land in phase 1, together with the switch that follows them.

**Phase 1 (proposed):** 13201-13224 (prologue, unconditional writes, the 3017/3993 and 5001 tests, the shield test) plus the
switch 13225-13342 (25 cases: 5007, 3797-3808, 3803-3805, 3871-3882). The switch IDs do not recur as type tests elsewhere
in the method, so the phase owns its families completely.

**Remaining phases:** 13343-14050 are about 70 single-type or small-group `if` blocks. Splitting them so that no family is
cut across a boundary needs a pass over each group's IDs (any ID that appears in two places). Not done yet.

**Blocker on the evidence bar.** The peer's bar for a phase is a per-family native count that rises, with the managed count
for the same family matching. The census counts only entry-level calls (`PLAYER_ENTRY_GRANT_ARMOR_BENEFITS`, 3,160 managed,
0 native). Entry 496 is admitted all-or-nothing, so a family can only route native if the entry dispatches per family with a
managed fallback. Counting families needs per-family counters in the bridge. That is an apparatus change, and it is for the
plan owner to decide before phase 1 is admitted. Nothing is admitted by this plan.

## Unit 31: routing mechanics, confirmed before phase 1 is written

- **Per-call routing already exists.** The rewritten wrapper for `GrantArmorBenefits` (server/Terraria/Player.cs 13610-13621)
  calls `RunEntry` for entry 496, and falls back to `GrantArmorBenefitsCSharp` when Rust declines. So Rust's admits answer
  is the only gate, per type, per call. C# keeps no type list.
- **The prologue helpers need no new ids.** `RefreshInfoAccsFromItemType` (484) and `RefreshMechanicalAccsFromItemType` (485)
  are in the reflected table (`PlayerItems.cs:423`), one int argument each. Native code calls them as CALLs with those ids.
- **Counter: not yet written.** It must count per family, native and managed, and reconcile with the entry-level 3,160.
- **Phase 1 Rust: not yet written.** The state is the stub, returning NOT_ADMITTED for every call (`u31_armor.rs`).

## APPARATUS CHANGE (approved by the plan owner): per-family routing and counting for entry 496

**What it adds.** (1) `PLAYER_ERR_DECLINED` (-9, player.rs): a per-call decline. Unit 31 returns it for a call whose item
type is not in family 1, or whose armor row holds no item. (2) `PlayerBridge.RunNative` treats that status as a decline: it
returns false before the failure path, so nothing is rolled back, no failure is counted and `trs_player_native_failed` is not
called. (3) A `_declined` counter per entry, shown in the census as `declined (routed to managed per call, not failures)`.
The counter is additive observation.

**Why per-call routing is safe.** `GrantArmorBenefits` takes one `Item armorPiece`, and every branch keys on
`armorPiece.type`. The one non-type test is `shieldSlot > 0`, a property of the same item. So each invocation is wholly
native or wholly managed. No state is handed over midway, and the two sides never both act within one call. The routing
decision is Rust's (`armor_family`), and C# keeps no type list.

**Failure semantics.** A decline is not a failure. A native failure still rolls back and is counted as before.

**Reconciliation to check.** Per entry: native + managed = total calls, where managed includes declines and failures. The
declined and failure counts are reported separately so both can be read.

**Approved** by the plan owner, on the ground that the alternative was an 850-line port with no evidence until the last family landed.

## Unit 31 phase 1: status (PARTIAL, not done)

**Apparatus addition (approved): the short census mode, `PLAYER_CENSUS_ONLY=<phase name>`.** It keeps one named census phase
and nothing else. Unset, the 42-phase schedule is untouched. It is for **iteration only**: a phase run alone is not the
same as the phase run after 41 others (different inventory, player state and world). Its counts are never phase evidence.
The final per-family figures come from the full 42-phase run. Short-mode counts must not be cited as phase evidence.

**Apparatus addition (approved): per-family counting.** Rust counts native completions per family-1 type
(`u31_armor::NATIVE_BY_TYPE`, read by `trs_player_armor_native_count`). The census lists them and their sum. Counting only.

**Defect 1 (port defect, found by the census).** The prologue helpers were emitted as CALLs to entry ids 484 and 485. Those ids
are in the entry-name table, not the reflected CALL table, so `ExecuteCall` returned unsupported. The call failed loudly
(`status=-101 command=20 executed=0`), 25 failures, and the rollback held. Nothing was silently dropped. Fix: registered
`RefreshInfoAccsFromItemType` and `RefreshMechanicalAccsFromItemType` as reflected CALLs 580 and 581 (`PlayerItems.cs`,
`player.rs`), and unit 31 now calls those.

**Defect 2 (port defect, in the prologue's 5001 branch).** Type 5001 is in family 1 but is not a switch case. `apply_switch`
returned false after the 5001 branch had run, so each call failed with `status=-2 command=20 executed=2`, 25 failures,
rolled back. Fix: the switch runs only for the 25 case types.

Both defects were in the unconditional, prologue region. The census caught both loudly, and the rollback held in each case.
That is the apparatus working as designed: the `_failures` counter plus rollback caught both.

**Final figures, full 42-phase live run, 9,000 ticks, build `d1638a00ebfe`** (`reports/run-server-579096.log`), within one arm:
- Entry 496: native 25, managed 3,160 (all declined per call, not failures), failures 0. Total 3,185 = 25 + 3,160 + 0.
- Per-type native counts sum to 25, the native total.
- Families: 26 types, **25 zero**. Only 5001 is native (25 completions).

**Phase 1 is not done.** The 25 switch types never reach `GrantArmorBenefits` in this census, so they have no native evidence.
Even 5001 has counts only. No value comparison against managed has been made for phase 1, so these counts do not show the native
path produces the same effects. The census's armor-set phase is what reaches the switch's neighbours; the family-1 phase
(`armor-family1`) equips the switch types in nine sets, but only the last set's 5001 calls reach `GrantArmorBenefits`. Why the
earlier sets' items do not reach the call is not established. It is a census coverage question and is open.

## Unit 31 phase 1: per-type differential (the phase's evidence)

**Apparatus addition (approved for this phase): `PLAYER_ARMOR_FIXTURE=1`** (`csharp/server/PortDiag/PlayerArmorFixture.cs`).
It runs once, at census build time, before any tick, on a scratch player. For each family-1 type it equips the item in
armor slot 0, runs the managed body (`GrantArmorBenefitsCSharp`, by reflection, so the wrapper is bypassed), restores the
record, runs the wrapper (native when Rust takes the call), and compares the packed records byte for byte. It also records
whether the managed run changed the record at all, so an equal pair cannot be vacuous. It does not touch the synthetic
player or any tick. Counting and comparison only.

**Result, 2026-11-28, build `6ec6cf4e2001` (short live arm, 60 ticks; `reports/run-server-*`, fixture lines in the log):**
all 26 family-1 types: native ran once, the managed run changed the record, and the native and managed records are
byte-identical (`summary same=26 differ=0 notNative=0 managedChangedNothing=0`).

**Limits of this evidence, stated so nobody reads more into it:**
- One input per type: a default scratch player, one item in armor slot 0, no other equipment, no buffs, no RNG. The effects
  are additive on the record, so one input shows agreement on that input, not on all inputs.
- The comparison's power to fail has not been demonstrated (no mutant control, by the approved scope). A mutated native
  constant has not been shown to produce a difference.
- The fixture does not compare anything the record does not hold: sound, dust and item-table side effects are not compared.
- The census counts (above) remain the routing check. They are not the correctness evidence.

**Open census limitation (recorded, not being debugged):** in the full census the 25 switch types never reach
`GrantArmorBenefits`. The family-1 phase equips them in nine sets, and only the last set's 5001 calls arrive. The cause is not
established. It is a census coverage question, not a port result, and the per-type fixture above is the evidence that covers the
switch types.

**Harness control (one, approved; cited for the whole harness, not per phase).** The native 5001 `move_speed` step was
perturbed by +0.01 (0.25 to 0.26). Rebuilt; the fixture reported `type=5001 recordEqual=no firstDiffByte=2135` and
`summary same=25 differ=1`. So the comparator can fail, and it failed on the type it should. The source was restored from a
saved copy (`cmp` identical, zero markers), the release library rebuilt, and the fixture rerun: `summary same=26 differ=0`.
This control covers the instrument. It is not a control on each port branch.

**Phase 1 status: complete** (routing counts reconciled within one arm; per-type differential 26 of 26 on one input; harness
control passed; the two prologue defects recorded; the census switch-coverage limitation recorded and not debugged).

## Unit 31 phase 2 (pristine Player.cs 13343-14050): the `if` groups

**Structure.** 128 top-level groups, each `if (armorPiece.type ...)` with scalar field updates. No unconditional statement
lies in the range, so phase 2 has no unconditional writes of its own. Four sub-phases, drawn so that no type ID is split
across a boundary (the four recurring clusters are whole): 2.1 groups 0-31 (13343-13509), 2.2 groups 32-63 (13510-13711),
2.3 groups 64-97 (13712-13896; holds clusters 1316-1318 and 2199/2201/2202), 2.4 groups 98-127 (13897-14049; holds clusters
1158-1161 and 2370-2371). Overlapping groups (1159 is matched by three) run in source order, all of them.

**Implementation.** Generated by `tools/`-free script (scratchpad `gen_phase2.py`, kept out of the repo) into
`player/u31_armor.rs` as `apply_phase2`, with `PHASE2_TYPES` (159 types, ranges expanded). The generator keeps the source's
`if` structure. Field names and types were checked against `PlayerRecord`.

**Group 5100 is NOT native**: its body calls `SpawnHallucination(armorPiece)`, a managed spawn. Type 5100 is declined to managed.
It needs a reflected CALL with an Item argument before it can be native; that is open.

**World input added:** `PLAYER_WORLD_TENTH_ANNIVERSARY` (bit 28, `Main.tenthAnniversaryWorld`), in Rust and the C# packing.
It is read from `ctx.input`. The tenth-anniversary branch inside the 238 group therefore has a real input source.

**Harness evidence (phase 2).** Per-type differential (`PLAYER_ARMOR_FIXTURE=1`, unchanged harness, now covering all family
types): `summary same=185 differ=0 notNative=0 managedChangedNothing=0`. The fixture's world flags are not tenth-anniversary,
so the tenth branch's TRUE side has no per-type comparison.

**Routing counts, within one full live arm** (9,000 ticks, build `0def4aae6ac1`, `reports/run-server-584496.log`):
entry 496 native 925, declined 2,260, failures 0; total 3,185. Per-type native counts sum to 925 (the native total). Of the
185 family types, 37 are non-zero and 148 are zero. Zero is not absence of a problem: those types are verified only by the
per-type differential, and a zero count here means the census did not reach them.

**Limits (kept verbatim from the phase 1 bar):** one input per type; no mutant control beyond the harness control already
passed; no sound, dust or item-table comparison; census counts are the routing check only; the tenth-anniversary TRUE side is
not compared; 5100 is managed.

## Blocker fixes for units 32 and 33 (armor special CALLs 590-595)

These are port plumbing, not new validation. The native code emits them where the managed statement is; the C# executor
(`csharp/common/PortDiag/PlayerArmorCalls.cs`, dispatched from `PlayerCalls.cs` above the reflected range) runs the managed
statement on the real Player object with the pristine arguments:
- **590** `DoBootsEffect(DoBootsEffect_PlaceFlowersOnTile)`: unit 31, 3017/3993 branch (pristine 13206-13213). Native must
  test local-player status itself before issuing it.
- **591** `DoBootsEffect(DoBootsEffect_PlaceFlamesOnTile)`: segment B, pristine 15289.
- **592** `portableStoolInfo.SetStats(26, 26, 26)`: segment A, pristine 14651.
- **593** case 5107 light sequence: `MountedCenter.ToTileCoordinates`, `DelegateMethods.v3_1`, two `PlotTileLine` calls with
  `CastLightOpen` (pristine 14664-14667). The `hasMagiluminescence` write stays native.
- **594** item-reference write, for `starCloakItem` and its overrides, `honeyCombItem` and `boneGloveItem`. Args: field index
  and item row, or -1 for null. The native record holds no Item reference. The managed field is set directly, and managed
  readers (outside segments A and B) see it unchanged.
- **595** `SpawnHallucination(Item)` (private in managed code, reached by reflection, pristine 14585). Arg: item row.

**Not verified:** the executors compile and the Rust tests pass, but nothing yet emits these CALLs, so they have not run.
Two things to check when the first unit uses them: that the record the executor reads (for 593, `Center`, `velocity`, `Left`
and `Right`) reflects native writes made earlier in the same call, and that the item row passed in is the same object as the
native `currentItem`.


## Status after units 32 and 33 (smoke pass)

- Units 32 and 33 are ported (`84fa564`, `6652a51`, `05e4505`, `e45ef91`). Both are NOT admitted. Smoke: 1,064 unit tests pass, server and host build clean.
- CALLs 596-601 added: AddLight, PlaySound (166 or 60 only), ammoCyclingMode (written only, no record field), local AddBuff (599, targets Main.player[myPlayer]), GetCurMusic (600), GetMaxMusic (601).
- Item rows: the native item table is repacked after each executed CALL (`5313442`). Before this, reads after an ItemSetDefaults saw stale rows. Census 60 s at build 6f4ad5700e53: failures 0.
- Index 105 (CanBeRecorded) declines with NOT_ADMITTED. Pristine throws there; the managed re-run throws the same way. The decline is counted as a failure. Owner decision pending.
- Rule that is not yet enforced in code: a unit may decline only before its first side-effecting CALL, because a managed re-run after a partial native run repeats the CALL's effect.
- Not verified live: local flower path (590), spawn (595), light (593), music branch (item 576). Needs admission.

## Status after units 25-27 (smoke pass)

- Units 25, 26, 27 ported (`0942111`, `e3bfbef`, `6af48b1`). None is admitted. Entry 400 is admitted only when all three are, so it stays unadmitted. 1,078 unit tests pass, server and host build clean.
- Boundary correction: the loop body ends at 12132. The post-loop epilogue (12133-12154) runs once per UpdateBuffs call, at AFTER_LOOP, not per iteration.
- CALLs 602-612 added (NewProjectile, other-player AddBuff, NPC AddBuff and FindBuffIndex, SendPlayerHurt, UpdateStarvingState, UpdateHungerBuffs, UpdateStormTigerStatus, UpdateAbigailStatus, SolidTile3, TorchGodsFlavor).
- At this point eight stops remained (10055, 10299, 10363, 10405, 10784, 11064, 11745, 11871). All were replaced afterwards; see the next section.
- Not verified live: no census, fixture or live run covers units 25-27.

## Status at `6cd518c` (2026-11-30): units 25-27 have no stops

- The eight stops were replaced by ported code and CALLs: `2056d25` (getters 613-617; buff 7 and buff 94), `84e2610` (11064 reason corrected), `037ca61` (buff 353, UnderworldLayer getter, 11871), `a37719a` (talkNPC setter 618, Inferno buff 116, CALLs 619-629), `7c474ba` (buff 37 at 11064, buff 216 at 10784), `6cd518c` (buff 60 at 11745).
- CALLs 613-629 (executors in `csharp/common/PortDiag/PlayerBuffCalls.cs`, constants and argument docs in `player.rs`): getters 613 wofNPCIndex, 614 UnderworldLayer, 615 talkNPC, 616 DebugOptions.ManaV2, 617 ManaPotionDelay; 618 talkNPC setter (reflected); 619 NPC state, 620 NPC Center, 621 NPC buffImmune; 622 player state, 623 player Center, 624 player buffImmune; 625 projectile state, 626 projectile Kill; 627 player Hurt (ByOther(16), pvp); 628 player FindBuffIndex; 629 projectile originalDamage. 603-606 and 611 are now emitted by ported branches.
- The only `NOT_ADMITTED` left in each of units 25-27 is the default arm for an entry the unit does not own.
- Smoke at `6cd518c`: `cargo test -p terraria_rs` 1,087 passed, 0 failed; server and host csc exit 0, 0 errors.
- Kept as is: the Inferno branch reads NPC state per conjunct (pure reads; same result as pristine). Hoisting them would need a rule that `CanNPCBeHit` never changes NPC state.
- `ADMITTED` is false in units 25, 26, 27, 32, 33. Entry 400 needs 25-27, entry 512 needs 32-33. Not run live; no census, fixture or per-type differential covers them.

### Open owner decisions (ABI 34)

1. **Admission** of entries 400 and 512, with a live census run and a differential.
2. **Decline rule across iterations.** On a decline (`-9`) the bridge returns without any restore; on a failure it restores the record, items, statics and RNG. Neither undoes a CALL that already ran, so a decline or stop after a side-effecting CALL in the same entry makes the managed re-run repeat it. With the 25-27 stops gone, the remaining source in these entries is unit 33's index-105 decline (and the default arms, unreachable for routed entries). Options: count "declined after a CALL" per entry and census (no contract change), or fail loudly instead of re-running managed (contract change).
3. **Index 105 in unit 33**: keep the decline or model the pristine exception.

## Integration gate step I1 (2026-11-30): entries 400, 496, 512 admitted, no declines

- Units 25, 26, 27, 31, 32, 33: `ADMITTED = true`. Entry 400 (`UpdateBuffs`), 496 (`GrantArmorBenefits`) and 512
  (`ApplyEquipFunctional`) run native in the live game. The gate and its remaining steps (I2-I9) are in plan 58,
  "ABI 34 integration gate".
- Unit 31 runs every armor type. `GrantArmorBenefits` branches only on `armorPiece.type` (plus the unconditional
  defense, lifeRegen and shield lines), so a type with no group matches nothing, as in pristine. `armor_family` is now
  counting only.
- CALL 630 `THROW_PRISTINE` replaces the two remaining hand-backs. Unit 33: `MusicID.Sets.CanBeRecorded[105]`
  (pristine `curMusic <= maxMusic` with `maxMusic = 105` reaches index 105 of a 105-entry buffer) throws
  IndexOutOfRangeException. Unit 31: a null `armorPiece` throws NullReferenceException. The pump writes the record,
  items, statics and RNG back before every command, so the managed state at the throw is pristine's. `RunNative`
  catches `PlayerPristineThrow`, does not restore, does not re-run managed, rethrows it while nested and throws the
  pristine exception at the outermost native frame. Counted per entry (`_thrown`), logged once.
- Decline rule: with no declines and no stops in admitted entries, a hand-back after a CALL can only come from a real
  failure (a bug). The failure path still restores and re-runs managed, and the census counts it; the gate requires 0.
- Evidence: live census 7,000 ticks, build `37f9493a872b` (`reports/run-server-203718.log`): 42/42 phases,
  failures 0, declined none, no throw logged; native 400: 6,968, 496: 3,185 (was 925 native + 2,260 declined), 512:
  34,840. 600-tick arms, default and `PLAYER_LIVE=1`, byte-identical to `oracle/mybase.txt`. 1,087 unit tests; server
  and host csc 0 errors.
- Not covered: CALL 630 has not fired in a run (no census input reaches curMusic 105 or a null armor piece); its path
  is covered by unit 33's test `item_576_index_105_throws_like_pristine` only.

## Integration gate step I2 (2026-11-30): unit 28 remainder

- Ported and admitted: 453 `UpdateHungerBuffs`, 454 `TryToResetHungerToNeutral` (UpdateHungerBuffs through its entry
  CALL), 455 `UpdateStarvingState`, 460 `UpdateAbigailStatus`, 461 `UpdateStormTigerStatus` (with
  `FindNewestAI_164Minion` and `GetDesiredStormTigerMinionRank` inline). AddBuff is the native `buffs::add_buff`.
- New CALLs: 631 `EmoteBubble.MakeLocalPlayerEmote`, 632 `SoundEngine.PlaySound(SoundID.Hungry)`, 633
  `Projectile.NewProjectile(Main.projectile[i].GetProjectileSource_FromThis(), ...)` (returns the index), 634
  `Main.projectile[i].localAI[0] = v`. When `FindNewestAI_164Minion` finds nothing, pristine dereferences null: CALL 630
  (NullReferenceException).
- CALL 626 (projectile Kill) now invalidates the context, so the kill loops read the following rows live.
- Evidence: 1,090 unit tests; server and host 0 errors; census 7,000 ticks (build `7026b9899e99`): 42/42 phases,
  failures 0, declined none, 453 native 6,968. 600-tick default and `PLAYER_LIVE=1` arms equal `oracle/mybase.txt`.
- Not reached by the census: 454, 455, 460, 461 (I8 adds phases for them).

## Integration gate step I3 (2026-11-30): unit 29 `ResetEffects` (entry 464) native

- Ported and admitted: 464 `ResetEffects` (unit 29 `ADMITTED = true`, both of its entries native; 465 unchanged). The
  whole method is a phase machine (`player/u29_reset.rs`): phase 0 the head (rapid attack, extra accessory slots, the
  shimmer rise and the sound test), phase 1 the shimmer decay and the fields to `honeyCombItem`, then one phase per CALL,
  phase 11 `ResizeHitbox` (unit 12, native) and the local-player block, phases 12-14 the range check, the minecart
  settings and the mount buff check. Every other statement is a record write, generated from the pristine text and
  checked field by field (465 `r.` writes; the control flow is written out by hand).
- New CALLs (executors in `csharp/common/PortDiag/PlayerResetCalls.cs`, dispatched from `PlayerCalls.cs` before the
  reflected range): 635 `CreativePowerManager...FarPlacementRangePower` check (bool, asked only in Journey for the local
  non-doll player), 636 `SoundEngine.PlaySound(type, x, y, style)` (int-position overload, the shimmer sound 19 at 3),
  637 `portableStoolInfo.Reset()`, 638 `MinecartSettings = Minecart.Customization.Default`, 639 `mount.CheckMountBuff(this)`
  (invalidates the context). The reference nulls (`honeyCombItem`, the star cloak and its four overrides,
  `brainOfConfusionItem`, `boneGloveItem`) reuse CALL 594 with the field index (no executor change); `ammoCyclingMode =
  None` reuses CALL 598.
- No record layout, ABI, bridge contract or rewriter change. `tile_range_x/y` are statics (`PlayerStatics`), written
  back before each command as the others are.
- Tests: 7 in `u29_reset.rs` (the plain call order with 12 CALLs; the shimmer sound and the clamp; extra slots by expert
  or menu; Journey doubling true and false; the doll and other-player skips; the no-aggro and projectile-cache clears;
  a bad resume is `PLAYER_ERR_BAD_STATE`).
- Evidence: 1,096 unit tests; release build clean; server and host `csc exit=0 errors=0`. Census 7,000 ticks (build
  `a1605240200d`, `reports/run-server-219653.log`): 42/42 phases, failures 0, declined none, 464 native 6,968 (managed 0,
  failures 0); no `native entry ... failed` line. 600-tick default and `PLAYER_LIVE=1` arms equal `oracle/mybase.txt`.
- Not checked live: the Journey range check (635) and the display-doll skip. The unit tests cover both branches; the
  census was not inspected for them.

## Integration gate step I4 (2026-11-30): unit 30 `equips` (entries 480-489) native

- Ported and admitted: all ten entries of unit 30 (`player/u30_equips.rs`, `ADMITTED = true`). `UpdateEquips` (480) is a
  phase machine (phases 0..=26; loop indices in `scratch`): the inventory loop, the armor loop (GrantArmorBenefits, entry
  496, as a nested CALL), the ApplyEquipFunctional loop (512, nested), the additive accessory block, the ApplyEquipVanity
  loop (482, nested), the flipper, clock, torch, tile-range and luck blocks, the DPS timer, the eyebrella rain, the rocket
  boots and `mount.UpdateAfterEquips`. The Refresh helpers, `GrantPrefixBenefits` and the stress-ball test are native
  functions; `IsItemSlotUnlockedAndUsable` is shared by the loops.
- `ApplyEquipVanity` (482) is a phase machine (phases 0..=6): ApplyShader (562), the boots flames (591, its guard is
  inside the managed body), ApplyMusicBox (561), UpdateBootVisualEffects (571), UpdateFishingBobber (572), the voice
  override and the glass slipper (573), all existing CALLs.
- `SpawnHallucination` (489): the cooldown clamp and its `Main.rand.Next(20, 101)` draw are native; the candidate search,
  the random pick and the insanity-shadow projectile are CALL 646 (`csharp/common/PortDiag/PlayerEquipCalls.cs`).
- New CALLs (`PlayerEquipCalls.cs`, dispatched from `PlayerCalls.cs` before the reflected range): 640 the team-player
  loop (RefreshInfoAccsFromTeamPlayers; the native check is `netMode == 1 && whoAmI == myPlayer`), 641 the bank4 loop
  (calls the managed `RefreshInfoAccsFromItemTypeCSharp` / `RefreshMechanicalAccsFromItemTypeCSharp` by reflection, so no
  nested pump), 642 `mount.UpdateAfterEquips(this)`, 643 `dpsEnd = DateTime.Now`, 644 `TileID.Sets.Torches[tile]`, 645
  `SceneMetrics.HasClock`, 646 the post-cooldown SpawnHallucination body, 647 `ItemID.Sets.IsAKite[type]` (entry 486 only;
  UpdateEquips reads the row's `PLAYER_ITEM_SET_IS_A_KITE` bit instead).
- CALL 595 (`ArmorCallSpawnHallucination`, used by unit 31) now invokes the managed body `SpawnHallucinationCSharp`
  instead of the wrapper: the wrapper would re-enter the native entry 489, which calls 646 and never 595, but a
  reflected call of the wrapper is a second pump for the same entry. Same semantics as the pristine call (the managed
  body includes the cooldown).
- Rows: UpdateEquips and the other entries read the inventory rows 0..=58 strictly (a missing row is `PLAYER_ERR_TABLE`)
  and the effective armor rows 61..=80 leniently (a row that maps no item reads as air). Unit 30 keeps the 101-row table.
- Shared change: `should_float_in_water` (unit 11) is `pub(super)`. No `PlayerRecord`, bridge or pump change.
- Tests: 5 new in `u30_equips.rs` (the slot test kept; the Refresh helpers and the kite rule; the prefix bonuses; the stress
  ball standing test; the hallucination cooldown and its CALL 646).
- Evidence: 1,100 unit tests; release build clean; server and host `csc exit=0 errors=0`. Census 7,000 ticks
  (`reports/run-server-231345.log`): 42/42 phases, failures 0, declined none, unit 30 native 285,090 / managed 0 / failures
  0; entry 480 native 6,968, 482 native 34,840, 483 native 236,912, 484 and 485 native 3,185 (reached through managed CALL
  581 and the bank4 path), 496 and 512 native (nested). 600-tick default (`reports/run-server-231714.log`) and `PLAYER_LIVE=1`
  (`reports/run-server-231806.log`) arms byte-identical to `oracle/mybase.txt`.
- Not reached by the census (I8 adds phases): 481 `GrantPrefixBenefits` (UpdateEquips inlines it, so the entry itself is
  not called), 486 `RefreshAutoKitingFromItemTypeAndSlot` (inlined in UpdateEquips), 487 `RefreshInfoAccsFromTeamPlayers`
  (inlined; its CALL 640 runs only in netMode 1, the census is a server), 488 `CanUseStressBall` and 489
  `SpawnHallucination` (no stress ball and no hallucination source in the scripted phases). The inlined paths run
  natively on every UpdateEquips, so they are exercised; only the entry counters are zero.

## Integration gate step I5 (2026-11-30): unit 34 `sets` (entries 544, 545, 546, 550, 551) native

- Ported and admitted: unit 34 `ADMITTED = true`. `UpdateArmorSets` (544) is a phase machine: the set bonus effect
  (`ArmorSetBonuses.GetCompleteSet(..)?.Effect(this)`, a managed delegate) is CALL 648; the native `Always_*` methods
  (the beetle orbs with their `Main.rand` draws, solar counter, stardust and chlorophyte buff removal, vortex stealth)
  follow; `ApplyArmorSoundAndDustChanges` is the existing reflected CALL 560.
- `Update_TimerCrit` (545) and `Update_SnappingStone` (546) do the arithmetic natively; the full-charge effects (sound and
  dust burst, CALL 649), and the recharge sound and particle (CALL 650, kind 1/2/3) are managed statements.
- `Update_HarpyCharm` (550): the cooldown is native; `HarpyCharmEffect` is the existing reflected CALL 566 (its body is
  not ported natively in this step).
- `UpdateMaxTurrets` (551): the owner check is native; the turret removal loop is CALL 651.
- New CALLs (`csharp/common/PortDiag/PlayerSetCalls.cs`, dispatched from `PlayerCalls.cs`): 648..651 as above.
- Honest scope note: the set bonus effects themselves (`ArmorSetBonuses.cs` `Effect` bodies and the pristine
  `ApplySetBonus_*` methods they call) run as CALL 648, not as native code. Plain field writes inside them are not ported
  natively in this step. The beetle, solar, stardust, chlorophyte, vortex and timer/snapping/turret arithmetic is native.
- Tests: 3 new in `u34_sets.rs` (armor sets start with CALL 648; timer crit recharge and full charge; snapping stone kind;
  harpy cooldown and CALL 566; turret owner check). 1,102 unit tests in total.
- Evidence: release build clean; server and host `csc exit=0 errors=0`. Census 7,000 ticks (`reports/run-server-241734.log`):
  42/42 phases, failures 0, declined none; unit 34 native 13,938, managed 0, failures 0; entry 544 native 6,968, entry 551
  native 2. 600-tick `PLAYER_LIVE=1` arm equal `oracle/mybase.txt` (`reports/run-server-242179.log`).
- 600-tick default arm: three runs of the same tree; two equal `oracle/mybase.txt` (`reports/run-server-242307.log` and
  `reports/run-server-242411.log`), one (`reports/run-server-242097.log`) first differed at tick 565 (line 566) and did not reproduce. The default
  arm never executes the native pump or the new executors (`PlayerBridge.Wants` is false), so the divergence is recorded
  as run-to-run nondeterminism, not attributed to I5. Needs a look in the oracle harness (flagged to the main session).
- Not reached by the census (I8): 545 (needs `accTimerCrit`), 546 (needs a snapping stone or pyroclast cooldown), 550
  (needs a harpy charm cooldown or the charm equipped).

## Integration gate step I6 (2026-11-30): unit 35 `luck` (entries 560, 561, 562, 568, 569, 570) native

- Ported: `UpdateLuck` (560, phases 0..=5: the factors, the recalculation, the luck sync), `UpdateLuckFactors` (561),
  `RecalculateLuck` (562), `AddCoinLuck` (568) native. The ladybug timer, coin decay (`Math.Pow(0.9999, dayRate)`), the coin
  tiers, `GetLadyBugLuck`, the broken-mirror timer and the luck sum are native; the lanterns flag is the world input.
- `TryRecalculatingTorchLuck` (tile scan) is CALL 652. The sync message `NetMessage.SendData(134, -1, -1, null, whoAmI)` is
  CALL 655.
- `UpdateSunScorch` (569) is native for its owner check; the body (sizzle sound, buffs, frame and achievement) is CALL 654,
  which runs the managed `UpdateSunScorchCSharp`. `UpdateBiomes` (570) is CALL 653 (managed `UpdateBiomesCSharp`): its
  body copies SceneMetrics zone flags and reads tiles, and those flags are not packed into the record or the input. Both are
  managed bodies run as one CALL each, not native statements; listed for step I5b-style follow-up if the owner wants them.
- Unit 35 `ADMITTED` stays false: admitting the unit would admit 566 (`RollBadLuckExtreme`, no caller in pristine). The per-entry
  `admits` list covers 563, 564, 565, 567 (the ported rolls) and 560, 561, 562, 568, 569, 570. 566 is not admitted.
- New CALLs (`csharp/common/PortDiag/PlayerLuckCalls.cs`, dispatched from `PlayerCalls.cs`): 652..655 as above.
- Tests: 1 new in `u35_luck.rs` covering the recalculation arithmetic, the coin tiers, the ladybug timer, AddCoinLuck near and
  far, and the owner's torch CALL. 1,103 unit tests in total.
- Evidence: release build clean; server and host `csc exit=0 errors=0`. Census 7,000 ticks (`reports/run-server-246720.log`):
  42/42, failures 0, declined none; unit 35 native 15,744 / managed 0. Entry 560 native 6,968, 569 native 6,968.
  600-tick default (`reports/run-server-247070.log`) and `PLAYER_LIVE=1` (`reports/run-server-247161.log`) arms equal
  `oracle/mybase.txt`.
- Not reached by an entry count (I8): 561 and 562 (inlined in UpdateLuck), 568 (no coin pickup in the scripted phases),
  570 (UpdateBiomes is not called in the census path). 566 is not admitted (no caller).

## Integration gate step I5b (2026-11-30): the set-bonus effects native (GetCompleteSet and the 64 `Benefits`)

- Replaces the I5 design that ran every effect as CALL 648. CALL 648 is no longer used; its id is reserved.
- **Lookup** (`player/u34_sets.rs`, `complete_set_for`): the set table `SET_ENTRIES` (`player/set_table.rs`, 170 entries in
  `ArmorSetBonuses.All` order: benefit, head, body, legs) and the three-pass `SetsContaining` rule (candidates of an item are
  the Legs list if it is a Legs key, else the Body list, else the Head list). The head item is tried first, then the body.
  The effective armor rows 61..=63 give the types (0 for air).
- **Effects.** 51 of the 64 are plain field writes (`player/set_effects.rs`): flags, `+=`/`-=`/`*=` of the record fields,
  `buffImmune` bits. 13 run in `run_set_effect` (u34_sets.rs): Vortex (flag), Bee (minion damage; the achievement is CALL 660),
  Nebula (counter, flag), Molten (fire walk; the bit 24 test), ObsidianOutlaw (whip use time), the three Chlorophyte effects
  (`AddBuff(60, 5)` native through `add_buff`), Solar (counter, the 170/171 buff removal and the `AddBuff` native; the 16-dust
  burst is CALL 657; then the shield arithmetic native with `ToRotationVector2` as `cos`/`sin` on the f64 of the f32 angle,
  matching `(float)Math.Cos`), Stardust (the 187 buff native; the projectile is CALL 658), Forbidden (flag; the lock and the
  light are CALL 659), BeetleDefense and BeetleDamage (the orb counters, the `DelBuff` loops and the `AddBuff` natively).
- **Phases.** `update_armor_sets`: 0 lookup (scratch[4] = benefit or -1), 10..=13 the effect steps (step n = phase 10 + n;
  a net-send command from `add_buff` (client only) yields and resumes at the next step), 20 the `Always_*` methods, 21 CALL 560.
- **Managed statements that stay CALLs** (the rule: sounds, dust, projectile spawns, achievements, shaders): 657 the solar
  dust burst, 658 the stardust projectile (`GetProjectileSource_SetBonus(7)`, damage 30, knockback 10, `originalDamage` 30),
  659 `UpdateForbiddenSetLock` and `Lighting.AddLight`, 660 `AchievementsHelper.HandleSpecialEvent(player, 3)`. Each is one
  statement (or the pair named), executed on the real objects by `PlayerSetCalls.cs`.
- **Generated code.** `player/set_table.rs` and `player/set_effects.rs` were generated from the pristine text by a script
  kept outside the repo (scratch), then edited by hand for the packed-field borrow (`buff_immune` is copy-modified). The
  generator is not committed; the two files are the source of truth from here on.
- Tests: 2 new in `u34_sets.rs` (the lookup against the pristine order for Shroomite and Solar, incomplete sets, and the
  effect steps for Solar, Stardust and BeetleDamage). The old "UpdateArmorSets yields CALL 648" test now checks CALL 560 for
  the no-set case. 1,105 unit tests in total.
- Evidence: release build clean; server and host `csc exit=0 errors=0`. Census 7,000 ticks (`reports/run-server-253679.log`):
  42/42 phases, failures 0, declined none; unit 34 native 13,938 / managed 0. The census phase `armor-sets` shows 14 set
  names applied (BeetleDamage, Frost, Jungle, MetalTier1, Molten, Nebula, Necro, ShadowScale, Solar, Spooky, Stardust, Titanium,
  Turtle, Wood; native path under `PLAYER_LIVE=1`). 600-tick default (`reports/run-server-253994.log`) and `PLAYER_LIVE=1`
  (`reports/run-server-254074.log`) arms equal `oracle/mybase.txt`.
- Not counted by the census: per-effect CALL counts (657..660) are not in the entry table. Effects not seen in the phase
  (Vortex, Bee, Chlorophyte, Forbidden, ObsidianOutlaw, Beetle orbs, and the rest of the table) are not exercised live; their
  unit tests cover the arithmetic only. Set effects not reached live are listed here as a gap for the census (I8).

## Integration gate step I6b (2026-11-30): `UpdateBiomes` (570) and `UpdateSunScorch` (569) bodies native

- CALLs 653 and 654 (the managed whole bodies) are retired. Both entries run their logic natively; what remains managed is
  listed below.
- **UpdateBiomes** (`u35_luck.rs`, phases 0..=3): CALL 661 reads the scene (`SceneMetrics` zone flags as 35 bits in two
  ints, the town NPC count, the wall of the center tile and `InWorld(point, 1)`, the behind-wall test, Main.UnderworldLayer as
  a float). The record writes (town NPCs, behind-wall, the garden gnome sync, the funkytown cooldown, the dead reset) and the
  achievement list (events 12/13 by wall, 26 seed world, 14 underworld, 15 glowshroom surface, 18 graveyard, with the
  cooldown and the surface test from `worldSurface`) are native. CALL 662 writes the zone flags (`ZoneX` are Player
  `BitsByte` fields, not in the record). CALL 663 runs each `AchievementsHelper.HandleSpecialEvent` in order.
- **UpdateSunScorch** (phases 0..=8): the owner check and `VampireSeedSunlightExposure` (CALL 667, managed; the body keeps its
  particles and dust). `UpdateSunScorchValues` is native (counter clamp, `dead` and the 6/2 decrement, the 0..120 lerp); the
  looping sizzle sound is CALL 664 (managed, the handle is a private `SlotId` read by reflection). The frame and the
  achievement 33 are CALL 665 (`PlayerFrame` with the head/body/legs save and restore; the native code tests `num < 120`).
  The on-fire particle is CALL 666. `buffImmune` clear (`[0u32; 13]`, the whole array: `Array.Clear(buffImmune, 0,
  BuffID.Count)` assumed to cover the full array), the three `AddBuff`s are native (`add_buff`, a net command yields), and
  `mount.TryDismount` is the existing CALL 160.
- New CALLs (`csharp/common/PortDiag/PlayerBiomeCalls.cs`, dispatched from `PlayerCalls.cs`): 661..667 as above. CALL 655
  stays the luck sync (I6).
- Tests: 1 new in `u35_luck.rs` (the phase entries: the scene read first, the non-owner's sun scorch done, the owner's
  exposure CALL 667). 1,106 unit tests in total.
- Evidence: release build clean; server and host `csc exit=0 errors=0`. Census 7,000 ticks (`reports/run-server-260697.log`):
  42/42, failures 0, declined none; unit 35 native 16,335 / managed 0. Entry 569 native 6,968. 600-tick default
  (`reports/run-server-260989.log`) and `PLAYER_LIVE=1` (`reports/run-server-261087.log`) arms equal `oracle/mybase.txt`.
- Not reached by an entry count: 570 `UpdateBiomes` (the census does not call it; I8). Its achievement and zone branches are
  unit-tested only through the phase entry.
- Managed statements that remain (CALLs, listed for the I9 audit): 661 scene read (getter), 662 zone write, 663 achievement
  events, 664 sizzle, 665 frame, 666 on-fire particle, 667 sunlight exposure (managed body of `VampireSeedSunlightExposure`).

## Integration gate step I7 (2026-11-30): unit 36 `regen` (entries 576, 577, 578, 579) native

- Ported and admitted: unit 36 `ADMITTED = true`. `UpdateLifeRegen` (576) is a phase machine (phases 0..=26 and the hurt
  sub-machine 40..=43): the debuffs (poison, venom, chlorophyte spore, fire, frost burn, burns, suffocation, electrified,
  tongued), honey, nebula, the flag (shiny stone), the regeneration time, starving, soul drain, hearty meal, campfire and heart
  lantern, the regeneration number with the rounding (`Math.Round` ties to even), the 120-count loop, the burn and suffocation
  loop (600 steps), the starving loop and the normal damage loop (the reasons 7, 12, 8, 18, 22, 9, 10, 23 as in pristine).
  `UpdateManaRegen` (577) is native too (the nebula mana, the delay, the mana regeneration with ManaV2). `ApplyManaRegenerationDelay`
  (578) is unchanged. `HurtLifeRegen` (579) is the same hurt sub-machine as a standalone entry.
- Scene reads: CALL 668 (bits: `Main.vampireSeed`, `HasCampfire`, `HasHeartLantern`, `ZoneDesert`, `ZoneSnow`,
  `DebugOptions.DrawManaEstimates`, sitting on a toilet). The local-player conditions are native.
- Managed statements (CALLs): 669 `DamageTracker.AddDamage(_debuffsDamageTrackerSource, dmg)` (the tracker is a Player field),
  670 `CombatText.NewText` plus `SetOrRequestSpectating(-1)`, 671 the flag dust, 672 the crimson dust (ten dust), 673 the mana
  star sound and dust. The existing CALLs are reused: 570 `TryToPoop`, 146 `KillMe` (the `kill_me` helper of unit 12, now
  `pub(super)`).
- Not a CALL: the debug mana estimate block (pristine 19583-19627). It only computes locals and discards `f.ToString("F2")`,
  so it has no state effect. `DebugOptions.DrawManaEstimates` is true by default in pristine, so the block runs there every
  tick; it is skipped here on that evidence, not on a flag. The bit 5 of CALL 668 is kept for a later check.
- Helpers made `pub(super)` for the unit: `standing_still` (unit 30) and `kill_me` (unit 12). No record or bridge change.
- Tests: 3 new in `u36_regen.rs` (the entry starts at CALL 668; HurtLifeRegen starts at CALL 669 with the damage; the poison
  and dripping pair). 1,108 unit tests in total.
- Evidence: release build clean; server and host `csc exit=0 errors=0`. Census 7,000 ticks (`reports/run-server-268743.log`):
  42/42 phases, failures 0, declined none; unit 36 native 14,061 / managed 0. Entry 576 native 6,968, 577 native 6,968, 578
  native 125. 600-tick default (`reports/run-server-269077.log`) and `PLAYER_LIVE=1` (`reports/run-server-269179.log`) arms equal
  `oracle/mybase.txt`.
- Not reached by an entry count: 579 `HurtLifeRegen` (its hurt runs inline inside 576; the standalone entry is unit-tested
  only; I8). The census does not reach the burn, suffocation, starving or normal damage loops with a kill; the loops are
  unit-test covered only through the entry start.

## Integration gate step I8 (2026-11-30): census reach for every admitted ABI 34 entry

- Problem. Many admitted entries are called only from native code (inline in their caller's phase machine), so their
  wrapper never runs in the scripted phases and the entry counter stays 0. The unreached set after I7 was: 450, 451, 452,
  454, 455, 460, 461, 481, 486, 487, 488, 489, 545, 546, 547, 548, 549, 550, 561, 562, 564, 565, 567, 568, 570, 579 (566 stays
  un-admitted: no caller in pristine).
- Fix. A census phase `entry-reach` (80 ticks, appended last in `PlayerCensus.cs`, so the earlier phases keep their tick
  offsets). Each tick it calls each unreached wrapper once through reflection on the synthetic player (the wrapper runs the
  native pump under `PLAYER_LIVE=1`): the no-argument methods, `UpdateStarvingState(false)`, `AddCoinLuck(center, 1)` (coin
  luck reset on the last tick), `ClearBuff(0)`, `FindBuffIndex(0)`, `GrantPrefixBenefits(inventory[0])`,
  `RefreshAutoKitingFromItemTypeAndSlot(0, 0)`, `SpawnHallucination(inventory[0])`, `RollBadLuck(25)`, `RollOnlyBadLuck(25)`,
  `RollOnlyBadLuckExtreme(25)` (567), `HurtLifeRegen(0)`. A parameter-count mismatch is logged, not called; any exception is
  logged (never silent).
- Ticks. The census schedule is 43 phases; the run needed no tick change (7,000 ticks cover it).
- The phase makes no change that a later phase sees: it is last.
- Census 7,000 ticks (`reports/run-server-302352.log`): 43/43 phases, failures 0, declined none; the reach entries 450 to
  579 each show 80 native calls (the reach phase), managed 0. The first attempt (`run-server-269945.log`) crashed at
  `entry-reach` with `TargetParameterCountException` (a method with one parameter called with none); the reflection
  parameter check fixed it. A second attempt (`run-server-301438.log`) logged the one-parameter `UpdateStarvingState`
  (now called with `false`).
- Entry 566 (RollBadLuckExtreme) stays un-admitted; unit 35 `ADMITTED` stays false for the same reason (see I6).
- Also in this step (found by the I9 audit, listed there): the native paths that replaced whole-body CALLs in units 25-32
  (AddBuff 93, DelBuff 94 in units 25-27 and 32), unit 31's refresh calls (580, 581 now native) and its SpawnHallucination
  (595 now the nested native entry 489), the buff status entries (607-610 now nested native entries 453, 455, 460, 461),
  the forbidden lock (native; CALL 659 is the light), and HarpyCharmEffect (native; CALLs 675 FindTargetWithLineOfSight and 676
  ApplyHarpyCharm). The projectile peer gained an arrow flag (bit 3, `PLAYER_PROJ_ARROW`, packed in `PackProjectile`).
- Tests: 1,108 unit tests; five buff tests now assert the state change instead of the removed CALL; the harpy test asserts the
  no-charm DONE. Release build clean; server and host `csc exit=0 errors=0`.
- 600-tick default (`reports/run-server-302743.log`) and `PLAYER_LIVE=1` (`reports/run-server-302835.log`) arms equal
  `oracle/mybase.txt`.

## ABI 34 integration gate: final (I9, 2026-11-30): admission, audit, and the open items

**Status: the gate is NOT closed.** Five whole-body or logic-bearing managed CALLs remain in units 25-36 (open items below).

- **Admission.** `ADMITTED = true` in units 25, 26, 27, 28, 29, 30, 31, 32, 33, 34 and 36. Unit 35 stays `ADMITTED = false`
  because admitting it would admit 566 (`RollBadLuckExtreme`, no caller in pristine); its per-entry `admits` list covers
  563, 564, 565, 567 and 560, 561, 562, 568, 569, 570.
- **Entries.** Every admitted ABI 34 entry has a native census count > 0 (census 43/43, `entry-reach` phase; see I8). 566 is the
  only un-admitted entry and stays so.
- **Audit.** The question: which CALLs in units 25-36 run a whole Player method body (or a logic block) in managed code, rather
  than a side effect (sound, dust, netcode, spawn, a managed object's own state)? Result:

  | CALL | What runs managed | Result |
  |---|---|---|
  | 93 `AddBuff`, 94 `DelBuff` (units 25, 26, 27, 32) | whole body | **ported**: `add_buff` / `del_buff` (native, buffs.rs); a net command still yields |
  | 580, 581 (unit 31) | `RefreshInfoAccs` / `RefreshMechanical` | **ported**: unit 30's native helpers |
  | 595 (unit 31) | `SpawnHallucination` | **ported**: nested native entry 489 (CALL 1489) |
  | 607-610 (units 25-27) | `UpdateStarvingState`, `UpdateHungerBuffs`, `UpdateStormTigerStatus`, `UpdateAbigailStatus` | **ported**: nested native entries 455, 453, 461, 460 |
  | 574 `UpdateForbiddenSetLock` (unit 34, via the Forbidden effect) | whole body (projectile scan) | **ported**: native over the projectile rows; CALL 659 is now the light only |
  | 566 `HarpyCharmEffect` (unit 34) | whole body | **ported**: native loop; CALLs 675 (`FindTargetWithLineOfSight`) and 676 (`ApplyHarpyCharm`) |
  | 641 bank4 loop (unit 30) | the loop called managed copies of 484/485 | **ported**: getters 677 (count) and 641 (type, void-bag flag); the refresh helpers are native |
  | 565 `FindItem` (unit 26) | whole body (inventory scan) | **ported** (gate I9 decision 4): native over the item rows 0..=57 (entry 400 already has the 101-row table; the earlier note that it had none was wrong) |
  | 652 `TryRecalculatingTorchLuck` (unit 35) | whole body (tile scan, `TorchAttack`, `UpdateTorchLuck_ConsumeCountersAndCalculate`, about 250 lines) | **OPEN**: tile reads and the torch-god logic are managed; a native port needs per-tile getters and the torch-god block |
  | 612 `TorchGodsFlavor` (unit 26) | whole body (tile search, then a projectile spawn) | **OPEN (partly)**: the spawn is a side effect and stays managed; the tile search is logic and is not ported |
  | 627 `PlayerHurt` (unit 25) | whole body (`Hurt`) | **OPEN, deferred to ABI 35**: the Hurt unit (ABI 35, unit 37) ports it |
  | 640 team-player loop (unit 30) | managed loop over other players' fields | **OPEN**: needs the other players' records; not in the packed rows |
  | 646 `SpawnHallucination` body | candidate search and projectile spawn | kept: spawn (side effect) |
  | 651 `UpdateMaxTurrets` body | projectile kill loop | kept: kills other entities (side effect) |
  | 530, 568, 569, 633 | projectile kills and spawns (`RemoveAllGrapplingHooks`, `SporeSac`, `VolatileGelatin`, NewProjectile) | kept: spawn or kill (side effect) |
  | 560, 561, 562, 571, 572, 573, 576, 590, 591, 593, 596, 597, 649, 650, 655, 657-660, 664-667, 669-673 | sounds, dust, particles, combat text, achievements, netcode | kept: side effects by rule |
  | 599, 603, 604, 605, 606, 135, 136, 160, 180, 639, 642, 153, 637, 618 | other entities (other players, NPCs, mounts, items, stool, talk NPC) | kept: not this player's state |
  | 592, 594, 598, 638 | object or field writes the record does not hold (stool, item reference, ammo cycling mode, minecart settings) | kept: not packed |
  | 611, 613-617, 620-626, 628, 629, 634, 614, 600, 601, 645, 647, 644, 668 | getters and setters of world or object state | kept: reads and writes outside the record (the getter pattern) |
  | 630 `ThrowPristine` | the resume arm for a pristine throw | kept by rule |

- **Open items for the owner.** 565 and 652 are logic bodies that need data the packed rows do not carry (inventory items for
  the buff entries; world tiles for the torch luck). 612's tile search and 640's other-player loop need the same kind of data.
  627 is ABI 35 work. The gate closes when these are ported or the owner accepts the managed bodies with a stated reason.
- **Evidence (this step).** Census 7,000 ticks (`reports/run-server-306811.log`): 43/43 phases, failures 0, declined none,
  native 698,228, managed 0. 600-tick default (`reports/run-server-307136.log`) and `PLAYER_LIVE=1` (`reports/run-server-307219.log`)
  arms equal `oracle/mybase.txt`.

**Decisions after I9 (2026-11-30).** 565 ported natively (above). Still open: 652 (TryRecalculatingTorchLuck with TorchAttack
and the torch-luck block), 612 (the tile search of TorchGodsFlavor; its spawn stays a CALL), 640 (the other-player team loop),
and 627 (PlayerHurt, an ABI 35 dependency; it becomes a nested native entry when Hurt is ported). 566 stays the one documented
exception to unit 35's admission (no pristine caller).

## ABI 34 gate I9 decision 1 (2026-11-30): TryRecalculatingTorchLuck and the torch god's event native

- Ported: `rust/crates/terraria_rs/src/player/torch.rs` (new): `TryRecalculatingTorchLuck` (one row of the nearby-torch scan
  per tick), `UpdateTorchLuck_ConsumeCountersAndCalculate` (the zone-dependent luck, the happy-fun trigger), `TorchAttack`
  (the 20-tick timer, the candidate pick through `Main.rand`, the unlit list, the timer at -180), `RelightTorches` and
  `EndOngoingTorchGodEvent`. All counters, the record writes (`nearby_torch` bitset, `torch_luck`, the unlit arrays,
  `next_torch_luck_check_center`) and the arithmetic are native. The luck chain (unit 35 `UpdateLuckFactors`, phase 0)
  runs it natively and returns to its phase 1 (the sync check). CALL 652 is retired.
- Tile reads and zone reads are getters, and the writes are CALLs: 694 (the zone bits and `WorldGen.oceanDepths`), 695 (one
  row of torch tiles: count, frame-group bits, dry coral, null flag), 696 (the 201 x 201 candidate scan, at most 400, kept in
  the managed static list `_torchPosX/Y` as in pristine), 697 (candidate k, if still an unlit torch), 698 (the fire: frame
  + 66, the tile square, the projectile), 699 (relight one torch), 700 (the happy-fun netcode message), 701 (the torch god's
  item request). The C# executors are `csharp/common/PortDiag/PlayerTorchCalls.cs`.
- Order kept: the row's counts are applied before a null tile returns (pristine). `Utils.Clamp` is the two-sided test
  (no panic when max < min).
- Tests: 2 new in `torch.rs` (the null tile returns to the chain after counting; the clamp). 1,110 unit tests.
- Evidence: release build clean; server and host `csc exit=0 errors=0`. Census 7,000 ticks (`reports/run-server-322180.log`):
  43/43, failures 0, declined none. The happy-fun branch (100+ nearby torches) is not reached by the scripted phases; its
  arithmetic is covered by the unit test only (open for the census owner). 600-tick `PLAYER_LIVE=1` arm equal
  (`reports/run-server-322565.log`). The default arm diverged at tick 495 in one run (`reports/run-server-322481.log`) and
  equalled `oracle/mybase.txt` on rerun (`reports/run-server-322685.log`): the known harness flake (plans/player-validation-notes.md).

## ABI 34 gate I9 decision 2 (2026-11-30): TorchGodsFlavor native (the tile search and the draws)

- `TorchGodsFlavor` (unit 26, buff 376 path, pristine 40589-40630) is native: `torch.rs` `flavor_step` (phases 2000..=2006,
  returning to the buffs segment's phase 1133 through `extra[9]`). The owner check and the 1-in-10 draw, the flavor
  projectile check over the projectile rows, the scan box, the 1000 random tile draws (two per tile, `Main.rand`), the
  in-world test, the vectors (`Vector2.Normalize` as FNA's reciprocal, the two `Next(400, 401)` draws) are native.
- `BiomeTorchPlaceStyle(ref type, ref style, true)` is the native entry 338, called nested (CALL 1338).
- Managed statements: CALL 702 (the tile probe: the torch type, the dungeon wall test, the biome torch frame group other than
  the style; answer frame group + 1, or 0) and CALL 703 (the projectile spawn). The old reflected CALL 612 is no longer emitted.
- Tests: 2 new in `torch.rs` (`flavor_step` returns at once for a player that is not mine; `normalize`). 1,112 unit tests.
- Evidence: release build clean; server and host `csc exit=0 errors=0`. Census 7,000 ticks (`reports/run-server-332174.log`):
  43/43, failures 0, declined none. The flavor branch (buff 376, owner, the 1-in-10 draw) is not reached by the scripted
  phases; its arithmetic is unit-tested only. 600-tick default (`reports/run-server-332486.log`) and `PLAYER_LIVE=1`
  (`reports/run-server-332576.log`) arms equal `oracle/mybase.txt`.

## ABI 34 gate I9 decision 3 (2026-11-30): RefreshInfoAccsFromTeamPlayers (the team loop) native

- The team loop (unit 30, `u30_equips.rs` `team_loop`) is native in UpdateEquips (phase 18) and in entry 487. It runs only for
  a client (`netMode == 1` and `whoAmI == myPlayer`); the native check is the pristine one.
- The packed `NpcPlayer` rows do not carry the accessory flags, so each other player is read through CALL 704 (the teammate
  answer: candidate test, accWatch, accCompass, accDepthMeter, the flag bits, the centre). The distance test (< 800), the
  maxima and the flags are native. CALL 640 is retired.
- Tests: 1 new in `u30_equips.rs` (`team_tests`: a teammate in range raises the values; a far one does not). The unit 30
  tests from HEAD are unchanged. 1,113 unit tests.
- Evidence: release build clean; server and host `csc exit=0 errors=0`. Census 7,000 ticks (`reports/run-server-341822.log`):
  43/43, failures 0, declined none. The census is a server, so the team loop is not reached live (`netMode` 2); the unit test
  covers its arithmetic. 600-tick default (`reports/run-server-342118.log`) and `PLAYER_LIVE=1` (`reports/run-server-342205.log`)
  arms equal `oracle/mybase.txt`.

## ABI 34 gate I9: closed (2026-11-30), with the documented exceptions

- Decisions 1-4 are done (the torch luck, TorchGodsFlavor, the team loop, FindItem). Decision 5: 627 `PlayerHurt` is an ABI 35
  dependency (the Hurt unit); when Hurt is native it becomes a nested native entry from unit 25. Decision 6: 566
  (`RollBadLuckExtreme`, no pristine caller) keeps unit 35 `ADMITTED = false`; its per-entry admits cover every other entry.
- Remaining managed CALLs in units 25-36 are the side effects and the other-object calls listed in the audit table above, each
  with its reason; none is a whole Player body that the pristine code runs for its logic.
- Gate evidence in the census: 43/43 phases, failures 0, declined none; each admitted entry has a native census count (I8).
