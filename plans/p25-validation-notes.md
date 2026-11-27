# Port-first parity notes for the validation pass

## Style 1 (presentations in ProjectileStyle1.cs)
- First-tick effects are guessed by a per-slot tracker (`Style1Fresh`); Rust should send i1 = first tick instead.
- Phase 31 sends 30000+type, the same id phases 30/32 use for 660/712: give it an i1.
- Kills skip visuals pristine runs first (594, 622, 376, 1097, 645, 710 wet: its rand(2) and dusts).
- (fixed) 479's split: the five type-170 dusts per child now run as presentation 60479 after each spawn.
- (fixed) Type 225's rand(2) dust now runs as presentation 10225.
- 357/207 dust alpha, 594 dust count, 299 burst, 645 dust box, 706 ring are reconstructed from post-update state.
- 634/635 spiral reset read as localAI[0]==0 after the increment.

## Style 26
- Segment A: the 1094/1113 Pal held block (pristine 60032-60119) runs as a lifted C# block (host command 130,
  `Style26APalHeld`); it must be ported before P25-FINAL like style 75's weapon branches.
- Segment D2: `(int)` of a NaN velocity gives 0 in Rust, int.MinValue in C#.
- Smoke 210b: style 1 still diverges on 467, 468 (player homing) and 706 (sound handle / frames), and type 437's
  kill checkpoint differs (sweep-type-437-tick-19); style 26 had 0 divergences.
- Segment C: `SolidTileAllowBottomSlope` goes through `trs_worldgen_solid_tile` predicate 5; command 151 (spider peer
  push) does not refresh the `_aiContextPeers` snapshot.

## Validation pass (2026-11-27)
- validation-1 (full checkpoint on the port-first build): default/shadow/plive/rlive all hash `mybase`, 0 MISMATCH.
  Full sweep 1,083 types, 161,078 ticks: divergences in styles 1 (467, 468, 706), 67 (758, 1093, 1112, 1118) and 108
  (579, 813: npcSnapshotStale, 0 field diffs, harness); boundary failures 1 (467, 468, 1124), 62 (407), 100 (535, the
  known noise floor); kill-checkpoint lines 437 (style 1) and 600/611 (style 75's lifted block); skips: style 117
  (fixture lacked command 13) and type 456 (style 85, IndexOutOfRange in the fixture).
- Fixed: 706's sound slot returned as a value (the sweep's reference is already advanced, so a packed delta doubled
  alpha and frameCounter); 467/468 rotate with double cos/sin like `RotatedBy`; 437 adds its alpha after Kill; 225's
  dust and 479's split dust; FNA `Vector2 / float` is `x * (1.0 / d)` in double (`fna_div`), applied to the
  port-first sites (styles 67, 62, 16, 169, 206, 26 C/D2); the sweep fixture now runs command 13 on a staged copy.
- Open: 407's boundary failure looks like a harness artifact (native separation sees ~3 more same-owner 407 peers than
  the managed fixture array); 1124's frame at boundary 3; 456's fixture exception.

**Method change (user, 2026-11-27):** the precision validation pass is deferred to the parity phases. Until then only
smoke runs gate the work (filtered sweep for crashes/skips/hangs plus the default arm hashing `mybase`). Items above
stay open here for that phase.

## P25-FINAL notes (2026-11-27)
- The census spawns type 242 through `NewProjectile` and logs `MISMATCH tick -1 SetDefaults type=242 recordByte=163` (a
  SetDefaults difference, not AI; only the census spawns 242).
- Type 482 (style 87): the sweep fixture lacks command 11 when owned by player 255.
- A crashed oracle server hangs on the crash dialog (zenity, no display) until ORACLE_WAIT_CAP; the census wrapper kills
  it on the "Server crash" line.

## ABI 26 open coverage gaps
- PvP and enemy-vs-player hits (P26-005) run in Rust but are untested in game: the oracle is a dedicated server (no local
  player, so EvP never runs; PvP needs a hostile client player). Only Rust unit tests cover them. A client-side play test
  is the first real exercise.
- P26-004's hit path is not compared against the managed Inner; the hashes only show normal play is unchanged.
