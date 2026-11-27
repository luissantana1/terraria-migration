# Port-first parity notes for the validation pass

## Style 1 (presentations in ProjectileStyle1.cs)
- First-tick effects are guessed by a per-slot tracker (`Style1Fresh`); Rust should send i1 = first tick instead.
- Phase 31 sends 30000+type, the same id phases 30/32 use for 660/712: give it an i1.
- Kills skip visuals pristine runs first (594, 622, 376, 1097, 645, 710 wet: its rand(2) and dusts).
- 479's split: the five type-170 dusts per child (pristine 58331-58338) have no presentation.
- Type 225's `Main.rand.Next(2)` dust (pristine 56001) is not in the phase-23 early list.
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
