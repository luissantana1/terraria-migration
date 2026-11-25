# Plan: P23-LAB-004 — the context-ordering audit, and a generic detector for its bug class

> Inserted into `plans/41-projectile-sliced-roadmap.md` **before P23-FINAL-C5**. One row, then stop.
> Paths relative to `/home/luis/games/Terraria-port-decomp/terraria-migration/`.
> **Nothing decompiled is ever committed.** Cite method and line; describe, don't copy.

## The bug class, found twice

| Row | Defect |
|---|---|
| C3 | `Kill` ran the reference **before** packing the snapshot, so Rust selected the reference's own type-1110 spawn |
| C4 | `KillRun` built the pump's context **after** the shadow reference ran, so the reference's own `UseAbility(false)` cleared the flag and shadow and live read different facts |

Same shape: **the harness read the world after a reference had already mutated it, so Rust saw facts
the real game would never present.** Two different pieces of pre-reference data, two separate
discoveries, both found only because a focused pair happened to disagree. There is no reason to think
there is not a third.

**And the consequence reaches backwards:** every focused result from C1, C2, C3 and the P23-0xx rows
was produced under the old ordering. Nothing failed, which suggests most references do not mutate what
the context reads — but that is an inference, not a measurement.

## Part 1 — audit by context field, not by type

**Do not audit ~200 references asking "does this touch anything the context reads".** That is
error-prone and unbounded. Invert it: at LAB-004 the context was a **closed set of 44 fields**
(`KillContext`, `rust/crates/terraria_rs/src/projectile.rs`). P23-FINAL-C5 later extended that closed set
to 52; its eight-field addendum is below. For each field, ask **what writes the state behind it**.
Fifteen or so are plausibly reference-mutable; the rest are world constants.

Likely candidates, to confirm rather than assume:

- `local_player_active`, `local_player_dead`, `local_player_creative_god_mode`,
  `local_player_center_x/y`, `local_player_rect_*`
- `owner_player_center_x/y`, `owner_player_valid`, **`owner_set_apprentice_t3`** (already saved and
  restored by `KillCommonSweep`, so known-mutable), **`owner_mount_ability_active`** (the C4 finding)
- `type80_tile_x/y`, `type80_tile_present/active/is_127` — any reference that places or kills tiles
- `rainbow_npcs`, `rainbow_npc_count` — the rainbow-slime reference mutates NPC colour
- `k23_target_npcs/count`, `k23_target_projectiles/count`, `k23_shield`, `k23_local_player`,
  `k23_town_npcs/count` — the C1–C4 packed snapshots

### Completed 44-field writer table

The managed capture is `csharp/common/PortDiag/ProjectileBridge.cs:200-208` and the conditional packed
captures are at `:562-573`. The preserved reference begins at `server/Terraria/Projectile.cs:78391`;
the service dispatcher relevant to C3/C4 is at `:88444-88639`. “Static” below means that no reachable
preserved `Kill` path assigns the source. “Rerun” names the smallest fixture family that must be
measured with `PROJECTILE_CONTEXT_AUDIT=1`; it does not claim that every type using the value writes it.

| # | `KillContext` field | Managed source | Possible writer during reference | Reachable / clearance |
|---:|---|---|---|---|
| 1 | `MyPlayer` | `Main.myPlayer` | laboratory scaffolding only | Static in a single reference; main-static guard; analysis |
| 2 | `NetMode` | `Main.netMode` | laboratory scaffolding only | Static in a single reference; main-static guard; analysis |
| 3 | `DontCancelChannel` | `ProjectileID.Sets.DontCancelChannelOnKill[type]` | immutable ID rule table | No reference writer; analysis |
| 4 | `LocalPlayerActive` | `Main.player[Main.myPlayer].active` | player/entity host effects | Plausible through service 11; rerun 669 |
| 5 | `LocalPlayerDead` | same player `.dead` | player damage/death host effects | Plausible through player effects; rerun 669 |
| 6 | `LocalPlayerCreativeGodMode` | same player `.creativeGodMode` | no Kill assignment found | Analysis; rerun 669 confirms stable packed player |
| 7 | `GetGoodWorld` | `Main.getGoodWorld` | no Kill assignment | Static; analysis |
| 8 | `RocketsSkipDamageForPlayers` | projectile ID rule table | immutable ID rule table | No reference writer; analysis |
| 9 | `LocalPlayerCenterX` | local player center | position-changing host effects | Plausible player mutation; rerun 669 |
| 10 | `LocalPlayerCenterY` | local player center | position-changing host effects | Plausible player mutation; rerun 669 |
| 11 | `OwnerPlayerCenterX` | owner player center | owner host effects | Plausible owner mutation; rerun 453, 441, 664 |
| 12 | `OwnerPlayerCenterY` | owner player center | owner host effects | Plausible owner mutation; rerun 453, 441, 664 |
| 13 | `OwnerPlayerValid` | owner bounds/null test | array-slot replacement only | Guarded identity; rerun owner fixtures |
| 14 | `OwnerSetApprenticeT3` | owner `.setApprenticeT3` | laboratory toggles it around type 664 | Known mutable fixture input, not reference output; rerun 664 |
| 15 | `LocalPlayerRectValid` | local player bounds/null test | array-slot replacement only | Guarded identity; rerun 669 |
| 16 | `LocalPlayerRectX` | local player rectangle | player position mutation | Plausible; rerun 669 |
| 17 | `LocalPlayerRectY` | local player rectangle | player position mutation | Plausible; rerun 669 |
| 18 | `LocalPlayerRectWidth` | local player rectangle | player size mutation | Plausible; rerun 669 |
| 19 | `LocalPlayerRectHeight` | local player rectangle | player size mutation | Plausible; rerun 669 |
| 20 | `WireToolMode` | `WiresUI.Settings.ToolMode` | UI/tool state, no Kill writer | Static; analysis |
| 21 | `ExpertMode` | `Main.expertMode` | no Kill assignment | Static; analysis |
| 22 | `ProjectileIsPet` | `Main.projPet[type]` | immutable projectile rule table | No reference writer; analysis |
| 23 | `GameUpdateCount` | `Main.GameUpdateCount` | outer game clock only | Cannot advance inside synchronous reference; analysis |
| 24 | `Type80TileX` | pre-Kill projectile position | projectile record, captured before reference | Reference can move/destroy projectile, but coordinate is from `before`; analysis |
| 25 | `Type80TileY` | pre-Kill projectile position | same as above | Same clearance; analysis |
| 26 | `Type80TilePresent` | `Main.tile[x,y]` | type-80 reference kills its tile | Reachable and reference-mutable; rerun 80 |
| 27 | `Type80TileActive` | tile `.active()` | type-80 reference kills its tile | Reachable and reference-mutable; rerun 80 |
| 28 | `Type80TileIs127` | tile type | WorldGen tile mutation | Reachable with type 80; rerun 80 |
| 29 | `OwnerMountAbilityActive` | owner mount ability flag | service 6 calls `UseAbility(false)` (`Projectile.cs:88593`) | Known historical mutation; rerun 453 and negative proof |
| 30 | `ItemIdCount` | `ItemID.Count` | compile-time content registry | No runtime writer; analysis |
| 31 | `RemixWorld` | `Main.remixWorld` | world mode fixed after load | No Kill assignment; analysis |
| 32 | `RainbowNpcs` | packed `Main.npc` records | type 587 changes target colour | Reachable and reference-mutable; rerun 587 |
| 33 | `RainbowNpcCount` | `Main.maxNPCs` | fixed process capacity | Static; analysis (buffer contents rerun 587) |
| 34 | `K23TargetNpcs` | packed NPC eligibility/geometry | type 483 chooses a target and spawns 484 | No NPC mutation in service 3; rerun 483 |
| 35 | `K23TargetNpcCount` | `Main.maxNPCs` | fixed process capacity | Static; analysis (buffer contents rerun 483) |
| 36 | `K23TargetProjectiles` | packed projectile slots | services 5/10 mutate matching projectiles | Known historical mutation; rerun 709 and 442; C3 negative proof |
| 37 | `K23TargetProjectileCount` | fixed 1000-slot scan | no writer | Static; analysis |
| 38 | `K23Shield` | pillar NPC plus four shield statics | service 1 decrements shield and mutates pillar | Reachable and reference-mutable; rerun 629 |
| 39 | `K23LocalPlayer` | packed local player state/rect | service 11 buffs local player | Reachable player mutation; rerun 669 |
| 40 | `K23TownNpcs` | packed town-NPC state/rect | service 11 buffs overlapping NPCs | Reachable NPC mutation; rerun 669 |
| 41 | `K23TownNpcCount` | `Main.maxNPCs` | fixed process capacity | Static; analysis (buffer contents rerun 669) |
| 42 | `MaxTilesX` | `Main.maxTilesX` | world allocation only | No Kill writer; analysis |
| 43 | `MaxTilesY` | `Main.maxTilesY` | world allocation only | No Kill writer; analysis |
| 44 | `LetProjectilesAimAtTargetDummies` | debug option | operator/debug configuration only | No reference writer; analysis |

The conservative reference-mutable candidate rerun set is therefore **11 unique projectile types**:
`80, 441, 442, 453, 483, 587, 629, 664, 669, 709, 1080`. Type 1080 is included because its
fixture deliberately changes the local-player rectangle around the reference even though the body
does not retain that change. The remaining 498 fixed-denominator types are cleared by the writer
analysis plus the generic before/after detector.

### C5 extension: eight additional scalar fields

P23-FINAL-C5 extends the closed context from 44 to 52 fields. The same pre-reference scalar detector
automatically covers them; no pointed buffer was added.

| # | `KillContext` field | Managed source | Possible writer during reference | Clearance |
|---:|---|---|---|---|
| 45 | `ScreenPositionX` | `Main.screenPosition.X` | presentation/camera state only | service-8 fixture, type 444; stable |
| 46 | `ScreenPositionY` | `Main.screenPosition.Y` | presentation/camera state only | service-8 fixture, type 444; stable |
| 47 | `OwnerGravityDirection` | owner player `.gravDir` | player host effects could change it | both service-8 gravity fixtures; stable and guarded owner slot |
| 48 | `MouseX` | `Main.mouseX` | input loop only | synchronous service-8 reference cannot advance input; fixture stable |
| 49 | `MouseY` | `Main.mouseY` | input loop only | same clearance |
| 50 | `ScreenHeight` | `Main.screenHeight` | renderer/window resize only | synchronous service-8 reference cannot resize; fixture stable |
| 51 | `ProjectileUpdateLoopIndex` | `Main.ProjectileUpdateLoopIndex` | outer projectile scheduler only | service-9 fixtures cover `-1` and an active loop index; stable |
| 52 | `NextProjectileSlot` | `Projectile.GetNextSlot()` before reference | service-9 reference spawns a projectile and would change it | captured before reference; both slot-order branches compare exactly |

The service-9 field is another instance of the audited bug class: packing `NextProjectileSlot` after the
reference would observe the child the reference just created. C5 therefore keeps `MakeKillContext` before
the reference and validates the exact lifetime result against the independent spawn tape.

The guarded audit measured actual changes for type 587 (`RainbowNpcs`), 709/442
(`K23TargetProjectiles`), 629 (`K23Shield`), 453 (`OwnerMountAbilityActive`), and 80
(`Type80TileActive`, `Type80TileIs127`). The other candidate fixtures were stable. Thus eight
context/buffer facts across five type families were cleared dynamically, while the remaining rows were
cleared by the writer audit and the same generic detector running throughout the final corpus.

For each field: name the writers, and say whether any is reachable from a reference. Then **re-run only
the types whose references can reach a field that is actually read for them.** Record the count of
types re-run and the count cleared by analysis — if the answer is "none needed re-running", that is a
result worth having, stated as a measurement rather than an assumption.

## Part 2 — the generic detector, which is the real deliverable

Fixing the ordering twice by hand will not stop a third instance. **Assert the invariant instead of
arranging it**, and the mechanism already exists: `LaboratoryGuard` fingerprints storages before and
after a sweep. Do the same to the context.

1. Build the context.
2. Run the reference.
3. **Re-build the context and compare it to the first.** Any difference means a reference mutated a
   fact Rust reads — fail the run and name the field.

That is one detector for the entire bug class, it reuses a proven pattern, and it converts "we
remembered to order this correctly" into "an incorrect order announces itself". Gate it behind the
existing `PROJECTILE_LAB_GUARD=1` if the second capture is expensive.

**Acceptance for part 2 is the same standard as LAB-001: reintroduce both historical defects and
confirm the detector catches each.** Put the context build back after the reference and confirm it
reports `owner_mount_ability_active`; do the equivalent for the C3 snapshot ordering. Revert both and
verify byte-identically.

And carry the LAB-002/C4 lesson: **a silent detector has three meanings** — uncovered, unreachable, or
repaired-by-restore. Establish which before concluding, and say so.

## Part 3 — close the guard's player bound

`c4-uncovered-mount` persisted silently because **only player 0 is under the guard**, while services 6
and 7 act on `Main.player[owner]` where owner is an index. Extend the guard's player section to the
owner slot at minimum, and state the new bound.

## Acceptance

Per part: the field-by-field writer table and the re-run list with counts; the detector plus both
reintroductions caught and reverted; the widened player coverage. Plus the standing bar — focused
guarded pair byte-identical to baseline tick 0 with zero unsupported paths, mismatches and leaks; full
Rust suite; three builds at zero errors; `projectile-lifecycle` a zero-edit fixed point in both trees;
save pre-set captured first and compared.

## Acceptance evidence (2026-11-23)

- `context-after-reference`, filtered to type 453, reported exactly `OwnerMountAbilityActive`.
- `c3-snapshot-after-reference`, filtered to type 709, reported
  `K23TargetProjectiles[slot 0]`.
- `owner-mount-unrestored`, filtered to type 441, reported exactly `Main.player[1].mount` as both
  leaked and unrestored. Clean execution restored it silently.
- The guard now captures valid distinct slots in `{0, projectile.owner, Main.myPlayer}` before the
  body and protects both the player object and its mount. Invalid/sentinel indices are ignored.
- The checked-in sorted denominator contains 509 unique Kill types. Both clean guarded arms reported
  `expected=509 compared=509 missing= unexpected=`. Filtered diagnostics reported `fixed=disabled`.
- Clean guarded shadow/live arms completed in 591/604 seconds with 960 certified Kills, 3 search
  Kills, zero unsupported paths, mismatches, or leaks. Their traces are byte-identical and both equal
  baseline tick 0. All six cracked-brick searches retained the same 2/1 candidate lengths.
- All 311 release Rust tests passed; Rust library, server, client, and rewriter built with zero errors;
  the source census reported no missing explicit IDs or unreviewed cross-entity tests; both private
  `projectile-lifecycle` checks reported zero edits. All ten normal/sandbox hashes remained identical.

P23-LAB-004 is accepted. ABI remains 23; P23-FINAL-C5 is next.

## Do not

- Begin C5.
- Re-run every type blindly. The audit exists to make the re-run list small and justified.
- Weaken `KillCommonSweep`, the LAB-001 guard or the LAB-002 repair.
- Commit, unless the operator asks.

## ABI 25 AI context: fields added by P25-AI-002

The AI context (`ProjectileAiContextInput`, mirrored as `NativeProjectileAiContextInput`) is a separate
struct from the ABI 23 `KillContext` above. Its fields are packed at the start of each style's context
call by `BuildContextAiInput` (`csharp/common/PortDiag/ProjectileBridge.cs`), before the native pump runs.

| # | AI context field | Managed source | Possible writer during reference | Clearance |
|---:|---|---|---|---|
| A1 | `wind_speed_current` (`WindSpeedCurrent`) | `Main.windSpeedCurrent` | world-level only: `WorldGen`, `Cloud`, `Netplay`, `MessageBuffer`, `WorldFile`, and the main-loop wind update | No writer inside `Projectile.AI()` or its helpers; read-only in the reference. Fixture `style-2-968-wind` and `style-2-wind-default` compare the result with wind on. |
| A2 | `wind_physics_strength` (`WindPhysicsStrength`) | `Main.windPhysicsStrength` | configuration constant (`Main.cs:1351`) | No writer inside the AI path; same fixtures. |
| A3 | `wind_physics` (`WindPhysics`, 0/1) | `Main.windPhysics` | configuration flag (`Main.cs:1349`) | No writer inside the AI path; same fixtures. |

The fields are appended to the end of both structs, so the existing fields keep their offsets. The layout
check (`trs_projectile_ai_context_layout`) covers the new size on both sides. A stale cdylib that has not
been rebuilt still reports the old size and fails that check at startup, as described in
`MACHINE_REPLICATION_GUIDE.md`.

## ABI 25 AI context: fields added by P25-AI-003 (style 3)

Packed by `PackAiPhaseFacts` (`csharp/common/PortDiag/ProjectileBridge.cs`) at context build, before the reference or
the native continuation runs. The three phaseblade and phase-colour values come from the live host's own tables. No table
is copied into tracked source.

| # | AI context field | Managed source | Possible writer during reference | Clearance |
|---:|---|---|---|---|
| A4 | `self_phaseblade` (`SelfPhaseblade`, 0/1) | `ProjectileID.Sets.IsAPhaseblade[type]` | immutable ID rule table; no writer | Read at build from the live table. Phase A fixtures `style-3-phaseblade-*` use a phaseblade type found from the same table. |
| A5 | `held_shoot_phaseblade` (`HeldShootPhaseblade`, 0/1) | `ProjectileID.Sets.IsAPhaseblade[Main.player[owner].HeldItem.shoot]` | player inventory (host); the reference does not write it | Read at build. Fixture `style-3-phaseblade-held-control` installs a real item whose shoot type is a phaseblade, found from the item data, and restores the inventory. |
| A6–A8 | `phase_color_r`, `phase_color_g`, `phase_color_b` (`PhaseColorR/G/B`) | channels of `Item.GetPhaseColor(type) * 0.5f` | immutable colour table; no writer | Read at build from the live host; the native code divides by 255 as the reference does. |
| A9 | NPC `can_be_chased` (`Chaseable`, one per NPC slot) | `NPC.CanBeChasedBy(projectile)` (NPC.cs:91304): active, chaseable, `lifeMax > 5`, not `dontTakeDamage`, not friendly, and `DebugOptions.LetProjectilesAimAtTargetDummies` or not immortal | reads only; the style 3 managed run writes none of the six inputs (checked after every lab run) | Evaluated host-side in `PackAiContext`, before the managed run. The dummy option is consumed there, so it needs no context field of its own. Staleness check: after each managed run the live predicate is compared with the snapshot, and a difference fails the case. Control `style-3-b3-182-stale-snapshot-control` flips the packed value and must fail. |

Existing fields reused, not added: `max_tiles_x` and `max_tiles_y` (the bounds of `WorldGen.InWorld`, which is a native
bounds check and not a typed command), `my_player`, and the player snapshot (`active`, `dead`, `control_use_item`,
`position`, `width`, `height`).
