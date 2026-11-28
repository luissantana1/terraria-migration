# Projectile migration: bounded execution roadmap

Every ordinary slice targets 60–90 minutes and ends after recording its evidence. Commit and push only
when the user explicitly requests it. An agent must execute only the active row, record its evidence,
advance the marker, and stop. It must not absorb a
neighboring branch merely because the code is nearby.

## Slice contract

- One related projectile family, one new command category, or at most about 300 decompiled decision
  lines per implementation slice.
- Unfinished types stay outside the Rust-live allow-list. Intermediate native helpers are permitted
  only when production cannot select them yet.
- Each implementation slice adds focused Rust tests, restored laboratory coverage, a server build,
  and focused one-tick shadow/live comparison. Zero calls do not pass.
- Every five implementation slices are followed by two separate checkpoint slices: `A` runs the
  complete tests/builds/fixed-point checks; `B` runs paired 600-tick traces and save verification.
- A failure creates a numbered repair slice and becomes the only active item. Accepted counts do
  not advance until that repair passes.
- Before handoff: no Terraria process may remain, `git diff --check` must pass, and ignored game-derived
  files must remain unstaged. Commit/push is a separate user-directed action.

## ABI 23: storage, lifecycle and complete Kill

| ID | Status | Bounded result | Evidence | Commit | Follow-up |
|---|---|---|---|---|---|
| P23-000 | **PASSED** | Accept type 616 without changing its implementation | 227 Rust tests; both managed builds zero errors; 400 Kill calls; zero unsupported paths/mismatches; shadow/live/baseline traces identical; all save trees unchanged | acceptance commit containing this roadmap | P23-001 |
| P23-001 | **PASSED** | Implement only the native 128/240-pixel geometry and ordered `Damage` decisions for types 715–718; do not admit them | 2 focused native probe tests; exact geometry/ordering for all four types; transactional rejection; Rust/server release builds pass; focused one-tick shadow/live traces identical with 16 Kill calls and zero unsupported paths/mismatches | slice commit containing this record | P23-002 |
| P23-002 | **PASSED** | Add the independently taped `AI_147_Explosion` host service for types 715–718 | 4 focused AI-147 tests; exact Damage→service order and payload; transactional rejection; both private rewrites apply twice then reach zero edits; Rust/server/client release builds pass; focused one-tick traces identical with zero mismatches/unsupported paths and unchanged world hash | slice commit containing this record | P23-003 |
| P23-003 | **PASSED** | Add type 716/718 tile-effect radius/center rules, restored lab cases, and admit types 715–718 | 6 focused AI-147 tests; Rust/server/client builds pass; restored 15×15 arena; 4 AI-147 service calls and nonzero tile commands per arm; 18 Kill calls; zero unsupported paths/mismatches; identical one-tick traces and unchanged world hash | local working tree | P23-004 |
| P23-004 | **PASSED** | Port type 589 color selection, sound, 30-dust recipe and RNG/velocity order | focused selector/payload test; Rust/server/client builds pass; focused pair has 20 Kill calls, zero unsupported paths/mismatches, identical traces and unchanged world hash | local working tree | P23-005 |
| P23-005 | **PASSED** | Port type 502 trail-position rainbow dust presentation only | focused trail/payload test; Rust/server/client builds pass; focused pair has 20 Kill calls, zero unsupported paths/mismatches, identical traces and unchanged world hash | local working tree | CP23-001A |
| CP23-001A | **PASSED** | Full release tests/builds, both managed builds, rewriter fixed points and save pre-hashes | 235 Rust tests; Rust/server/client builds pass; both rewriters at zero edits; complete pre-hashes recorded | local working tree | CP23-001B |
| CP23-001B | **PASSED** | Paired 600-tick shadow/live run, baseline comparison, coverage review and save post-hashes | 408 Kill calls per arm; zero unsupported paths/mismatches; shadow/live/baseline byte-identical after item-lab isolation repair; save trees unchanged | local working tree | P23-006 |
| P23-006 | **PASSED** | Produce the remaining-Kill branch census and queue one dependency-coherent family per numbered row | plan 42 inventories 7,630 lines, 345 type-bearing conditions, 390 explicit references, 200 admitted types and 280 unadmitted explicit references | local working tree | P23-007 |
| P23-007 | **PASSED** | Port the pure dust presentation pair: types 836 and 1092 | focused payload/final-state test; Rust/server/client builds pass; 22 Kill calls, zero unsupported paths/mismatches and identical focused traces | local working tree | P23-007S |
| P23-007S | **PASSED** | Port type 510 spawn burst | focused ordering test; independent service tape; fixed-point rewrite; nonzero command; 20 Kill calls; zero unsupported paths/mismatches; identical traces | local working tree | P23-007W |
| P23-007W | **PASSED** | Port world-randomization deaths 868, 869 and 996 | focused net-mode test; independent service tape; fixed-point rewrite; 3 commands; 26 Kill calls; zero unsupported paths/mismatches; baseline-identical traces | local working tree | P23-008 |
| P23-008 | **PASSED** | Port type 408's presentation-only dust/gore branch | focused payload/state test; all builds pass; 20 Kill calls; zero unsupported paths/mismatches; identical traces | local working tree | P23-008S |
| P23-008S | **PASSED** | Port type 385's owner-local tile search and spawn decision | 2 focused Rust tests; native 100-row tile search; independent spawn tape; fixed-point rewrite; all builds pass; paired run emits one spawn command with 20 Kill calls and zero unsupported paths/mismatches; traces identical and match baseline tick 0 | local working tree | P23-008D |
| P23-008D | **PASSED** | Port types 424-426 centered resize, visuals and Damage | focused order/geometry test; all builds pass; accepted Damage tape; paired runs make 24 Kill calls with zero unsupported paths/mismatches and identical baseline tick 0 | local working tree | P23-008L |
| P23-008L | **PASSED** | Port types 1037/1049 network gate, resize, Damage and wet-dependent visuals | focused dry/wet order test; independent network-update tape and fixed-point rewrite; all builds pass; paired runs make 22 Kill calls and 2 network commands with zero unsupported paths/mismatches and identical baseline tick 0 | local working tree | P23-009 |
| P23-009 | **PASSED** | Port legacy visual family: 399, 323, 378 and 1097 | focused selector/gate test; recipes 84-87; independent child-group tape and fixed-point rewrite; all builds pass; paired runs make 26 Kill calls and 2 child-group commands with zero unsupported paths/mismatches and identical baseline tick 0 | local working tree | P23-010 |
| P23-010 | **PASSED** | Port weapon-death family: 270, 837, 265, 355, 304, 263, 261 and 928 | source audit confirms presentation-only paths; recipes 88-94; focused selector/sound-gate test; all builds pass; paired runs make 34 Kill calls with zero unsupported paths/mismatches and identical baseline tick 0 | local working tree | P23-011 |
| P23-011 | **PASSED** | Port legacy child/effect family: 229, 239, 245, 264, 206, 225, 227 and 120 | recipes 95-99; native velocity/alpha gates; type-229 independent child-group tape and fixed-point rewrite; focused test and all builds pass; paired runs make 34 Kill calls and 1 group command with zero unsupported paths/mismatches and identical baseline tick 0 | local working tree | P23-012 |
| P23-012 | **PASSED** | Port legacy owner-gated family: 181, 189, 566, 178 and 289 | source audit confirms presentation-only paths; recipes 100-102 preserve the exact dense RNG; focused test and all builds pass; paired runs make 28 Kill calls with zero unsupported paths/mismatches and identical baseline tick 0 | local working tree | P23-013 |
| P23-013V | **PASSED** | Port chain visual family: 475, 505, 506, 171, 1124, 166 and 158-161 | recipes 103-106; exact curved-chain float order; focused test and all builds pass; paired runs make 38 Kill calls with zero unsupported paths/mismatches and identical baseline tick 0 | local working tree | P23-013S |
| P23-013S | **PASSED** | Port type 117 owner-local child pair | recipe 107; command-32 independent child tape; fixed-point rewrite; focused test and all builds pass; paired runs make 20 Kill calls and one child-group command with zero unsupported paths/mismatches and identical baseline tick 0 | local working tree | CP23-002A |
| CP23-002A | **PASSED** | Full release suite/build/fixed-point and save pre-hashes | 249 Rust tests; Rust/server/client builds; type-117 rewrite fixed points; pre-hashes recorded | local working tree | CP23-002B |
| CP23-002B | **PASSED** | Paired 600-tick checkpoint and save post-hashes | 500 Kill calls per arm; zero unsupported paths/mismatches; shadow/live/baseline byte identity; all save hashes unchanged | local working tree | P23-014 |
| P23-014V | **PASSED** | Port non-pet visual dispatch entry: 191-194, 1024 and 93 | packed dynamic pet gate; recipes 108-110; focused test and all builds pass; paired runs make 30 Kill calls with zero unsupported paths/mismatches and identical baseline tick 0 | local working tree | P23-014G1 |
| P23-014G1 | **PASSED** | Port non-pet type-99 visual/state roots: 99, 1013, 727, 1021, 1054 and 1055 | recipe 111, network tape, exact velocity mutation and spider ordering; 32 focused Kill calls, 7 network and 2 spider commands, zero unsupported paths/mismatches | local working tree | P23-014G2A |
| P23-014G2A | **PASSED** | Port type 1014 and 1057 item-drop roots | independent command-33 item tape; 22 focused Kill calls, 2 network and 2 item commands, zero unsupported paths/mismatches | local working tree | P23-014G2B |
| P23-014G2B | **PASSED** | Port type 1048 world-spread root | independent command-13 variant 7; 20 focused Kill calls, 1 network and 1 world-spread command, zero unsupported paths/mismatches | local working tree | P23-014G2C |
| P23-014G2C | **PASSED** | Port type 1053 lava-boulder root | resumable command-34 tile scan; 20 focused Kill calls, 45 lava placements and 1 network command, zero unsupported paths/mismatches; identical baseline tick 0 | local working tree | P23-015V |
| P23-015V | **PASSED** | Port presentation/state-only roots 1005 and 763 | recipes 112/113 and exact repeated velocity multiplication; 22 focused Kill calls, zero unsupported paths/mismatches, identical baseline tick 0 | local working tree | P23-015G |
| P23-015G | **PASSED** | Port type 772 geode-drop root | recipe 114 plus independent command-35 geode tape and fixed-point rewrite; 20 Kill calls, 1 geode command, zero unsupported paths/mismatches | local working tree | P23-015R |
| P23-015R | **PASSED** | Port type 1078 randomized item-drop root | command 36, recipes 115/116, exact resize/Damage order and fixed-point rewrite; 20 Kill calls, 1 random-item command, zero unsupported paths/mismatches | local working tree | P23-015S |
| P23-015S | **PASSED** | Port type 655 wet item/NPC root | recipe 117, command 37, isolated NPC laboratory and fixed-point rewrite; 21 Kill calls, 2 wet/dry spawn commands, zero unsupported paths/mismatches | local working tree | CP23-002C |
| CP23-002C | **PASSED** | Full checkpoint after the expanded P23-014/P23-015 slices | 258 Rust tests; Rust/server/client builds pass; rewrite fixed points; 543 Kill calls per arm; zero unsupported paths/mismatches; shadow/live/baseline byte identity; save hashes unchanged; type-1053 lab tile restoration repaired | local working tree | P23-016 |
| P23-016V | **PASSED** | Port presentation-only non-pet roots 728 and 729 | recipes 118/119; focused Rust test and all builds pass; 23 Kill calls per arm, zero unsupported paths/mismatches, identical traces and baseline-identical tick 0 | local working tree | P23-016G |
| P23-016G1 | **PASSED** | Port presentation-only shared roots 724-726, 907 and 1133 | recipe 120; focused Rust test and all builds pass; 29 Kill calls per arm, zero unsupported paths/mismatches, identical traces and baseline-identical tick 0 | local working tree | P23-016G2 |
| P23-016G2 | **PASSED** | Port type 723 | recipe 121 plus independent command-38 item tape and fixed-point rewrite; focused test and all builds pass; 22 Kill calls, one item command, zero unsupported paths/mismatches, identical traces and baseline-identical tick 0 | local working tree | P23-017 |
| P23-017V | **PASSED** | Port legacy magic presentation/state roots 1134, 967, 1026, 969 and 177 | recipes 122-124 plus tracked-sound command; focused test and all builds pass; 30 Kill calls per arm, zero unsupported paths/mismatches, identical traces and baseline-identical tick 0 | local working tree | P23-017S1 |
| P23-017S1 | **PASSED** | Port types 91 and 92 | recipe 125 plus command-39 randomized child tape; guarded fixed-point rewrite; focused test and all builds pass; 26 Kill calls, 2 spawn commands, zero unsupported paths/mismatches, identical traces and baseline-identical tick 0 | local working tree | P23-017S2 |
| P23-017S2 | **PASSED** | Port type 89 | recipe 126 plus extended command-39 two-child tape; guarded fixed-point rewrite; focused tests and all builds pass; 25 Kill calls, 3 total legacy-magic spawn commands, zero unsupported paths/mismatches, identical traces and baseline-identical tick 0 | local working tree | P23-018V |
| P23-018V | **PASSED** | Port presentation roots 118, 119, 128, 359, 309 and 308 | recipes 127-129; focused Rust test and all builds pass; 35 Kill calls per arm, zero unsupported paths/mismatches, identical traces and baseline-identical tick 0 | local working tree | P23-018D |
| P23-018D | **PASSED** | Port type 1120 | recipe 130 plus exact centered resize, immunity rewrite, Damage tape and size restoration; focused Rust test and all builds pass; 25 Kill calls per arm, zero unsupported paths/mismatches, identical traces and baseline-identical tick 0 | local working tree | CP23-003A |
| CP23-003A | **PASSED** | Full release suite/build/fixed-point and save pre-hashes | 266 Rust tests; Rust/server/client builds pass; generalized rewrite is a zero-edit fixed point in both trees; pre-hashes recorded | local working tree | CP23-003B |
| CP23-003B | **PASSED** | Paired 600-tick checkpoint and save post-hashes | 593 Kill calls per arm; zero unsupported paths/mismatches; 600-line shadow/live/baseline byte identity; save hashes unchanged | local working tree | P23-019 |
| P23-019V | **PASSED** | Port presentation roots 731, 1115, 337, 377 and 379 | recipes 131-134; focused Rust test and both builds pass; 33 Kill calls per arm, zero unsupported paths/mismatches, identical traces and baseline-identical tick 0 | local working tree | P23-019G |
| P23-019G | **PASSED** | Port gem staff roots 121-126 and 597 | recipe 135; feature-bit unit matrix; AOE resize/immunity/Damage tape/restoration; 38 Kill calls per arm, zero unsupported paths/mismatches and baseline-identical traces | local working tree | P23-019T |
| P23-019T | **PASSED** | Port type 80 | pre-reference tile facts, recipe 136 and command-40 tile kill; focused unit test and both builds pass; one tile command per arm, zero mismatches, exact restoration and baseline-identical traces | local working tree | P23-020 |
| P23-020V | **PASSED** | Port presentation roots 76-78, 55, 719, 51, 267, 2 and 82 | recipes 137-140; focused Rust test and both builds pass; 43 Kill calls per arm, zero unsupported paths/mismatches and baseline-identical traces | local working tree | P23-020S |
| P23-020S | **PASSED (pre-existing)** | Audit type 478 | existing shared owner-gated spawn core and native test already cover child 480 with exact damage/knockback; duplicate candidate removed | local working tree | P23-020H |
| P23-020H | **PASSED** | Port types 477 and 479 | recipe 141 calls the already migrated Collision.HitTiles host effect; focused test and both builds pass; 29 Kill calls per arm, zero unsupported paths/mismatches, baseline-identical traces | local working tree | P23-021 |
| P23-021 | **PASSED** | Port compact legacy family: 474, 172, 103, 278, 3, 48, 54, 599, 909, 330, 4 and 5 | recipes 142-149; focused Rust test and both builds pass; 49 Kill calls per arm, zero unsupported paths/mismatches and baseline-identical traces | local working tree | P23-022 |
| P23-022V | **PASSED** | Port falling-star roots 9, 12, 503 and 955 | recipe 150 plus exact type-503 velocity mutation; focused test/builds pass; 33 Kill calls per arm, zero unsupported paths/mismatches and baseline-identical traces | local working tree | P23-022D |
| P23-022D | **PASSED** | Port type 281 | recipe 151, centered 128x128 hitbox, conditional hostile flag and Damage tape; focused test/builds pass; 27 Kill calls per arm, zero unsupported paths/mismatches and baseline-identical traces | local working tree | P23-023 |
| P23-023D1 | **PASSED** | Port single-Damage explosions 162 and 240 | recipes 152-153; exact type-162 two-Damage ordering and persistent 144/96 hitboxes; focused Rust test/builds pass; paired traces are baseline-identical with zero unsupported paths/mismatches | local working tree | P23-023V |
| P23-023V | **PASSED** | Port presentation/HitTiles roots 282, 284, 285 and 287 | recipes 154-156; focused Rust test and both builds pass; 33 Kill calls per arm, zero unsupported paths/mismatches and baseline-identical traces | local working tree | P23-023D2 |
| P23-023D2 | **PASSED** | Port types 283 and 286 | recipes 157-158; one/three Damage calls, motion, active restoration and command-41 static-immunity reset; focused test/builds and paired traces pass with two reset commands per arm | local working tree | CP23-004A |
| CP23-004A | **PASSED** | Full release suite/build/fixed-point and save pre-hashes | 277 Rust tests; Rust/server/client builds pass; damage/static-immunity rewrite fixed points in both trees; 10 save hashes captured | local working tree | CP23-004B |
| CP23-004B | **PASSED** | Paired 600-tick checkpoint and save post-hashes | 691 Kill calls per arm; zero unsupported paths/mismatches; shadow/live/baseline byte identity; all save hashes unchanged | local working tree | P23-024 |
| P23-024 | **PASSED** | Port shared visual table family from 14/20 through 968 | reused recipe 156 for 22 additional ordered HitTiles/sound roots; focused test/build passes; 69 Kill calls per arm, zero unsupported paths/mismatches and baseline-identical traces | local working tree | P23-025V |
| P23-025V | **PASSED** | Port visual/particle tails 981, 1006, 660, 712 and 638 | recipes 159-163; focused test/build passes; 35 Kill calls per arm, zero unsupported paths/mismatches and baseline-identical traces | local working tree | P23-025I |
| P23-025I | **PASSED** | Port item-return tails 761 and 762 | recipe 164 plus command-42 owner/no-drop item request; focused test/build/fixed point pass; 27 Kill calls and two item commands per arm, zero mismatches, baseline identity | local working tree | P23-026 |
| P23-026 | **PASSED** | Port compact legacy table: 15, 321, 253, 95, 96, 17, 31, 42 and 411-414 | recipes 165-170; focused test/build passes; 39 Kill calls per arm, zero unsupported paths/mismatches and baseline-identical traces | local working tree | P23-027 |
| P23-027 | **PASSED** | Port compact legacy table: 109, 39, 71, 179, 40, 21, 471, 532, 1111, 583 and 584 | recipes 171-175; focused Rust test and both managed builds pass; 50 Kill calls per arm, zero unsupported paths/mismatches, shadow/live identity and baseline-identical tick 0; sandbox hash unchanged | local working tree | P23-028 |
| P23-028 | **PASSED** | Port compact legacy table: 24, 27, 38, 44, 45 and 41 | recipes 176-180 plus native type-41 owner gate, integer-centered 64x64 resize and Damage ordering; focused Rust test and both managed builds pass; 57 Kill calls per arm, zero unsupported paths/mismatches, shadow/live identity and baseline-identical tick 0; all ten save hashes unchanged | local working tree | CP23-005A |
| CP23-005A | **PASSED** | Full release suite/build/fixed-point and save pre-hashes | 283 Rust tests; Rust/server/client builds pass; lifecycle/foundation and affected Kill rewrite modes are zero-edit fixed points in both trees; ten pre-hashes captured | local working tree | CP23-005B |
| CP23-005B | **PASSED** | Paired 600-tick checkpoint and save post-hashes | 777 Kill calls per arm; zero unsupported paths/mismatches; shadow/live/baseline byte identity; all ten save hashes unchanged | local working tree | P23-029 |
| P23-029 | **PASSED** | Port complex legacy effects: 514, 306, 469 and 183 | recipes 181-183, native type-514 Damage state, and command-43 services for 306/469/183; focused test, both managed builds and rewrite fixed point pass; 65 Kill calls and three complex commands per arm, zero unsupported paths/mismatches, baseline-identical traces, all ten save hashes unchanged | local working tree | P23-030 |
| P23-030 | **PASSED** | Port nested variant family: 167-170 and 415-418 | recipe 184 plus native aiStyle-34 lifetime, integer-centered 192x192 hitbox, penetration and Damage ordering; focused test/build/fixed point pass; 73 Kill calls per arm, zero unsupported paths/mismatches, baseline-identical traces, all ten save hashes unchanged | local working tree | P23-031 |
| P23-031 | **PASSED** | Port final legacy roots: 1023, 312, 246, 69, 70, 621, 114-116, 132, 156, 157, 173, 370, 371 and 936 | recipes 185-190, exact Damage geometry, type-246 child tape, area-buff and post-network world-convert commands; focused test/build/fixed point pass; 89 Kill calls, one child service, three buffs and three conversions per arm, zero unsupported paths/mismatches, baseline identity, unchanged saves | local working tree | P23-032 |
| P23-032 | **PASSED** | Port K01 pre-common special-death roots not already admitted | native web/lightning/buff/Damage ordering; commands 46-49; recipes 191-198 with generated exact C# presentation adapter; 287 Rust tests, both managed builds and rewrite fixed point pass; paired runs make 80 Kill calls, one buff, one web and three lightning prepare/clear services per arm, zero unsupported paths/mismatches, baseline identity and unchanged saves | local working tree | P23-033 |
| P23-033 | **PASSED** | Port K02/K03 remaining world/entity roots not already admitted | recipes 199-231 plus command 50; 39 root types, exact native source-projectile state/Damage order and 11 independently taped entity services; 289 Rust tests, both managed builds and rewrite fixed point pass; paired runs make 95 Kill calls and 11 K02/K03 services per arm, zero unsupported paths/mismatches, baseline identity and unchanged saves | local working tree | P23-034 |
| P23-034 | **PASSED** | Audit ranges, exclusions, dynamic sets and cross-entity type tests; admit any missed roots | reproducible pristine-source census: 438 explicit IDs, six generic families and ten cross-entity tests; zero unreviewed tests; gaps split into bounded repairs | local working tree | P23-035 |
| P23-035 | **PASSED** | Port generic Seraph-arrow death presentation and owner-local bobber reward/reset | commands 51/52; every aiStyle-1 Seraph state and all 19 default bobber types admitted; 291 Rust tests, both managed builds and rewrite fixed points pass; paired runs make 77 Kill calls, one Seraph and 19 bobber commands per arm, with zero unsupported paths/mismatches, baseline identity and unchanged saves | local working tree | P23-036 |
| P23-036 | **PASSED** | Port `Kill_ExplodeTiles` aiStyle-10 placement/drop and 736-738 cracked-brick behavior | commands 53-60; all 20 non-cracked falling defaults plus 736-738 covered; 293 Rust tests, both managed builds and rewrite fixed points pass; paired runs make 85 Kill calls with 20 probes, 19 placements/networks, one slope, one drop and three cracked removals per arm, zero unsupported paths/mismatches, baseline identity and unchanged saves | local working tree | P23-037 |
| P23-037 | **PASSED** | Port remaining `Kill_ExplodeTiles` item-return roots | command 61 owns item, stack, ownership, position, remix, owner and no-drop decisions for 12/155/171/475/505/506/861; 295 Rust tests, all builds and rewrite fixed points pass; paired runs make 80 Kill calls and 12 helper returns per arm with zero unsupported paths/mismatches, baseline identity and unchanged saves; source audit now exits zero | local working tree | P23-038 |
| P23-038 | **PASSED** | Isolate and tape the type-587 NPC-colour mutation, then require all-type native admission | commands 62/63 move full packed-NPC filtering, strict intersection, HSL/lerp colour selection and sound/colour/dust ordering into Rust; 296 Rust tests and both managed builds pass; paired runs make one colour and one dust command per arm with zero unsupported paths/mismatches, baseline identity and unchanged saves; every catalogued cross-entity test is covered | local working tree | P23-FINAL-A |
| P23-FINAL-A | **PASSED** | Fold accepted incremental rewrites into atomic `projectile-lifecycle` mode | transactional fresh-tree transform; reviewed final-state manifest; server/client apply once then zero-edit second pass; partial-manifest rejection; both managed builds pass | local working tree | P23-FINAL-B |
| P23-FINAL-B | **PASSED** | Add and run the visible lifecycle demonstration | disposable shadow/Rust-live client arms; ordinary expiry, child spawn, explosion/Damage ordering and type-80 world effect; four Kill calls and five spawns per arm; identical semantic phases, zero unsupported paths/mismatches, twelve screenshots, exact restoration and unchanged canonical saves | local working tree | P23-FINAL-C |
| P23-FINAL-C1 | **PASSED** | Replace opaque K23 services 2 and 4 with Rust-owned RNG and exact child-spawn decisions | 297 Rust tests; both managed builds; focused arms each make 60 Kill calls, 16 RNG requests and five exact spawns; zero unsupported paths/mismatches; byte-identical traces; ten save hashes unchanged | local working tree | P23-FINAL-C2 |
| P23-FINAL-C2 | **PASSED** | Replace opaque K23 service 3 with packed NPC targeting, shuffle and child-spawn decisions | 298 Rust tests; Rust/server/client builds; source audit and atomic rewrite fixed points; focused arms each make two service-3 calls including one targeted case, 261 shuffle requests, 293 RNG requests and ten exact spawns; zero unsupported paths/mismatches; byte-identical traces; ten save hashes unchanged | handoff commit containing this record | P23-FINAL-C3 |
| P23-FINAL-C3 | **PASSED** | Replace opaque K23 services 5 and 10 with Rust-owned cross-projectile decisions | 304 Rust tests (six new); server and host builds with zero errors; projectile-lifecycle dry run reports zero edits on both trees; focused shadow and live pairs for types 709 and 442 each make 61 Kill calls, with two service-5 and two service-10 calls, two mutation, two RNG, two indexed-spawn, two exact-spawn, two sound and four field commands; zero unsupported paths or mismatches; tick 0 identical to baseline; world 36be1e8e and player f46dbbab unchanged | local working tree | P23-FINAL-C4 |
| P23-LAB-001 | **PASSED** | Systematise the Kill laboratory's isolation with one enumerated storage list, identity-and-value restore around each laboratory Kill, and a fingerprint that fails the run at once on a leak | enumerated inventory in LOG.md before code; `LaboratoryGuard` (gated by PROJECTILE_LAB_GUARD=1) covers projectile, dust, gore, item and NPC slots, the tile window, the projectile key registry, Main.rand, Main primitive statics and player 0; self-test dirties and restores all ten storages; the three historical leaks are reintroduced one at a time and each is caught at the run where it happens (`Kill type=709` for leaks 1 and 3, `Kill type=1053` for leak 2); reverts byte-identical; guarded focused pair identical with 61 Kill calls, zero unsupported paths, zero mismatches and zero leaks; 305 Rust tests with poison-tolerant TEST_LOCK; server, host and library build clean; lifecycle zero-edit fixed points on both trees; named gaps: SoundEngine, Achievements, NetMessage, LifecycleSweep's shallow clone (outside the guard) | local working tree | P23-FINAL-C4 |
| P23-LAB-002 | **PASSED** | Replace LifecycleSweep's shallow Projectile[] clone with the KillCommonSweep disposable swap and bring LifecycleSweep inside LaboratoryGuard (sweep bracket, footprint checked before the guard's restore) | the clone at ProjectileBridge.cs:282 is replaced by a fresh Projectile[] with new objects, restored by array reference; lines 283-284 untouched; the reintroduced clone is caught at the sweep, before any Kill: `LifecycleSweep leaked storage=Main.projectile`, but only with pooling on, because the repaired sweep sets NoPooling=true and then the clone is latent; clean control `footprint=clean`, zero leaks and byte-identical to the LAB-001 guarded output; guarded focused pair shadow and live byte-identical with 61 Kill calls, zero unsupported paths, mismatches and leaks, tick 0 identical to baseline; 305 Rust tests; server, host and library build clean; lifecycle zero-edit fixed points on both trees; save pre-set and post-set identical (9 files, reports/lab002/save-preset.md and save-postset.md) | local working tree | P23-FINAL-C4 |
| P23-LAB-003 | **PASSED** | Extend the laboratory inventory to Main.Achievements and the six tracked-sound sites, with a dirty-and-restore or dirty-and-detect test for each that can be exercised | measured first: the achievement manager is null in the dedicated server (created in ClientInitialize), PlayTrackedSound returns SlotId.Invalid under dedServ; guard sections for achievement state (restore exact only for an achievement incomplete before the run; detect only otherwise) and for achievements.dat (detect only), both null-safe; self-test exercises the logic only against a standalone manager in the sandbox, which is removed afterwards; reproductions: the Main achievement completion throws NullReferenceException (not reachable as state in the server), the tracked-sound call returns Invalid (not reachable), and the standalone completion inside a guarded Kill is detected at the run (in-memory restored, file unrestored); clean control byte-identical to LAB-002; guarded focused pair identical, zero leaks; 305 Rust tests; server, host and library build clean; lifecycle zero-edit fixed points; save pre-set and post-set identical | local working tree | P23-FINAL-C4 |
| P23-FINAL-C4 | **PASSED** | Replace opaque K23 services 1, 6, 7 and 11 with Rust-owned decisions and explicit host effects | probed first in the oracle world: pillar statics 0, no pillar NPC, two real town NPCs that the lab's fresh NPC arrays hide, local player 255 inactive, owner mount ability inactive; fixtures in disposable arrays, each restoring what it touched; calls per service in the guarded focused pair: service 1 three Kill calls and three pillar commands, service 6 one Kill and one mount-ability command, service 7 two Kills and two stop commands, service 11 three Kills with one NPC buff and one player buff; zero unsupported paths, mismatches, leaks and exceptions; shadow and live byte-identical; tick 0 identical to baseline; the pump context is now built before the reference, so shadow reads the state live reads; reintroductions: the restorable pillar decrement is repaired silently (statics back at 5), and the uncovered player-1 mount change persists after the sweep, which is a coverage gap; 311 Rust tests; server, host and library clean; lifecycle zero-edit on both trees; save pre-set and post-set identical | local working tree | P23-FINAL-C5 |
| P23-LAB-004 | **PASSED** | Finish the context writer audit, validate the generic pre-reference detector, widen guard coverage to dynamic owner/local slots, and add fixed per-type coverage | complete 44-field writer table; focused guarded audit; all three deliberate defects detected with exact fact/storage names; guarded shadow/live arms 960 certified Kills + 3 search Kills, fixed coverage 509/509, identical 2/1 cracked search lengths, zero unsupported/mismatch/leak, byte-identical traces and baseline-identical tick 0; 311 Rust tests, three builds, source census and both rewrite fixed points pass; ten save hashes unchanged | local working tree; `reports/projectile-p23-lab-004/` | P23-FINAL-C5 |
| P23-FINAL-C5 | **PASSED** | Replace the final opaque K23 services 8 and 9 with Rust-owned aim, slot-order, lifetime and spawn decisions | command 65 owns type-444 gravity-aware screen/mouse aim and localAI-selected spawn; command 81 owns type-639 next-slot/update-loop lifetime adjustment plus exact type-640 spawn AI; focused shadow/live arms each make three calls per service and three AI-bearing spawns, with zero opaque service commands, unsupported paths or mismatches; traces are byte-identical and baseline-identical at tick 0; 313 Rust tests, three builds, source census, both rewrite fixed points and ten save hashes pass | local working tree; `reports/projectile-p23-final-c5/` | P23-FINAL-C |
| P23-FINAL-C | **PASSED — ABI 23 CLOSED** | Close ABI 23 with full paired validation and documentation | 313 Rust tests and all release builds pass; source census has no missing IDs/unreviewed cross-entity tests; both atomic rewrites are fixed points; default, guarded shadow and guarded Rust-live traces each contain 600 ticks and are byte-identical to `oracle/mybase.txt`; both guarded arms make 966 certified Kills plus 3 search Kills, cover 509/509 types, make zero opaque service calls, and report zero unsupported paths, mismatches or leaks; all ten save hashes unchanged | local working tree; `reports/projectile-p23-final-c/` | P24-000 |

The census slice expands the table before further Kill implementation. Each generated row must name
its exact projectile types and external services; “finish the remaining Kill branches” is never a
valid executable row.

## ABI 24: update and movement

The reserved slice order is fixed. Split a row before implementation if its source census exceeds
the slice bound; use suffixes such as `P24-006A` and `P24-006B`.

1. **PASSED — `P24-000`:** ABI 24 layout and update-snapshot extensions. Packed tick-global state plus all
   255 owner-player records round-trip transactionally; 315 Rust tests, three release builds, source census,
   both rewrite fixed points and paired one-tick traces pass with unchanged saves. No update behavior moved.
2. **PASSED — `P24-001`:** native outer-slot iteration skeleton without gameplay authority. Each scheduler
   snapshot emits exactly 1,000 ordered visits for slots 0-999, excludes sentinel slot 1000, and compares
   imported presence/activity/identity facts with `authoritative=0`. Capacity failure is transactional. The
   317-test suite, three builds, audits, paired one-tick traces and save checks pass.
3. **PASSED — `P24-002`:** transactional per-slot plans reproduce missing/inactive/no-substep early returns,
   exact `extraUpdates + 1` pass ordering, `numUpdates` values and type-640 delay decrements. Natural one-tick
   arms visit 1,000 inactive slots; a restored five-slot laboratory covers four scheduled steps, all three
   early-return classes and two delayed steps. All 319 tests, three builds, audits, paired traces and saves pass.
4. **PASSED — `P24-003`:** a resumable checkpoint preserves inactive exit, DD2 lifetime compensation,
   unchecked lifetime arithmetic, separate time-expiry/penetration Kill ordering, returned Kill state and
   inactive/local/nonlocal continuation. Six restored cases issue three ordered Kill requests in both arms.
   All 321 tests, three builds, audits, paired traces and save checks pass; authority remains disabled.
5. **PASSED — `P24-004`:** detached transactional history updates cover modes 0–5, variable trail storage,
   mode-3 smoothing, mode-4 owner movement and the mode-1 stationary presentation decision. Targeted arms
   cover all modes with zero mismatches; 323 tests and all focused gates pass.
6. **PASSED — `CP24-001A/B`:** 323 tests, three builds, source audit and both rewrite fixed points pass;
   default, shadow, Projectile-live and Rust-live 600-tick traces are byte-identical to the baseline and all
   ten save hashes remain unchanged.
7. **PASSED — `P24-005`:** native-grid liquid contact plus deterministic contact-fed validation owns water,
   lava, honey and shimmer entry/exit state, cooldowns, type-specific destruction/transform decisions and
   ordered splash/Shimmer commands. The 325-test suite, three builds, audits, paired traces and ten save hashes pass.
8. **PASSED — `P24-006`:** phase-separated immunity, pre-AI prefix/minion/world-boundary state,
   post-AI wind/owner gates and non-colliding integration/direction decisions. All 328 tests and focused gates pass.
9. **PASSED — `P24-007D3`:** A/B and the pure D1/D2 subsets are implemented: collision setup,
   platform fall-through, ordinary/wet/high-speed native-grid motion, final position/slope correction,
   ordered tile-cut/cracked candidate scanning, toy-break decisions, and the context-free response
   families. The typed resumable D3 pump now covers all remaining context-dependent response families with
   exact payloads for targeting, LOS, RNG, spawned projectiles, portals, cross-projectile mutation, acorn
   queries, impacts and presentation. Fourteen restored fixtures cover every D3 family bit (`0x3FFF`) and
   issue 39 ordered commands with zero mismatches. The 344-test suite, three builds, source audit, paired
   focused traces and save checks pass. P24-007 is complete and is integrated by accepted P24-009.
10. **PASSED — `P24-008`:** owner throttling, `netUpdate`/`netUpdate2`, `netSpam`
   and ordered skipped-client section reconciliation are native and transactionally tested. Four managed
   fixtures and two Rust tests pass; P24-009 now integrates these decisions.
11. **PASSED — `P24-009`:** the detached resumable scheduler now composes common state, liquid transitions,
   trails, native movement/collision responses, temporary AI and Damage services, lifetime/Kill ordering and
   network reconciliation. Packed state preserves up to 256 ordered network commands. Failures before the
   first host effect remain recoverable; a host failure after an effect returns an explicit fatal state and
   cannot replay the tick. The restored fixture issues AI, acorn query, Kill and Damage in order, and the
   separate fault injection proves the fatal boundary. All 346 tests, three builds, source audit, paired
   focused traces and save checks pass; authority remains disabled.
12. **PASSED — `CP24-002A/B`:** 346 tests, three builds, source census and both lifecycle fixed points pass.
   Default, shadow, Projectile-live and full Rust-live each record 600 ticks byte-identical to the baseline.
   The disposable two-pass Projectile demo has identical phases, 12 screenshots and exact restoration; all
   canonical save hashes are unchanged and no process survives.
13. **PASSED — `P24-FINAL`; ABI 24 CLOSED:** Rust owns the fixed 0–999 outer walk, complete substep order,
   common state, trails, liquids, wind, movement/collision, lifetime and network decisions. Uncommon bounce,
   NPC release, particle and presentation effects, tile cutting/cracked blocks, toy breaking and mode-4
   switch checks are explicit ordered host commands. `Main.UpdateWorld_Projectiles` enters one resumable bulk
   scheduler; inactive slots require no ABI crossing, active slots are captured immediately before use, and
   state-changing services refresh later slots before Rust resumes. `PROJECTILE_LIVE=1` and `RUST_LIVE=1`
   select this path; the preserved C# scheduler remains the default reference. The atomic rewrite is a
   zero-edit fixed point in both trees. A strengthened client gate found and repaired the ordinary
   advance-then-Kill collision fallback plus first-class Kill/Damage/portal command routing. All 354 release
   tests and three builds pass. Default, shadow,
   Projectile-live and full Rust-live 600-tick traces have SHA-256
   `54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`, exactly the baseline; live runs
   report 718 authoritative bulk transactions, zero Projectile mismatches/unsupported Kill paths, and
   unchanged saves. The optimized Projectile-live run is 76 s versus 72 s shadow. The final two-pass client
   demonstration now includes ordinary moving-projectile collision and has identical phases, five paired
   Kill calls, six paired spawns, 120 live scheduler transactions, zero mismatches/unsupported paths, exact
   restoration and unchanged canonical saves. Historical successor: `P25-000`, the complete AI dispatch census.

## ABI 25: AI dispatch

1. **PASSED — `P25-000`:** `tools/audit-projectile-ai.py` inventories every dispatched AI style and all
   type-specific branches without copying private bodies. All styles 1–210 are present, 147 reachable AI helpers
   are identified, style 99's two dispatch branches are grouped, and every row records source range, helper,
   type-family and host-service metadata. Source SHA-256 is
   `537bdb6aeda382c06398531ffc77c374760bb040357cad22f15bf1ee3f279973`. Historical successor: `P25-AI-001`.
2. **IN PROGRESS — native style admission:** 151/210 styles are admitted, style 2 the 151st (2026-11-25). Style 1's detached A-G
   continuation remains blocked on exact presentation recipes; all other admitted styles use native state
   decisions and explicit typed services. Fifty-nine styles remain.
3. **PASSED — `CP25-150`:** styles 54, 12, 8 and 4 close the post-146 batch. The 389-test Rust suite,
   release library, both managed builds, complete census and both lifecycle rewrite fixed points pass.
   Default, shadow, Projectile-live and full Rust-live each record 600 ticks byte-identical to
   `oracle/mybase.txt`; all ten save hashes remain unchanged and no process survives.
4. IDs through `P25-AI-210` stay reserved for one AI style each; absent styles are marked `not present`, never
   silently skipped. A style over the slice bound is divided at exact state-machine boundaries.
5. A new external service gets its own `CMD` slice before the style can be admitted.
6. Every five completed implementation slices receive `CP25-NNN-A/B` build/runtime checkpoints.
7. `P25-FINAL` differentially sweeps every present AI style and closes ABI 25.

`CP25-150` evidence is under ignored `reports/projectile-abi25/checkpoint-150/`. Styles 54, 12, 8 and 4
respectively own peer separation/return/targeting; lava bounce and falling state; lava reflection and final
motion; and fade/child selection. Focused logs are `run-server-498848.log`, `run-server-502772.log`,
`run-server-505522.log` and `run-server-507296.log`. The accepted traces all hash to
`54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`; live mode completes 718
authoritative scheduler transactions and the shadow laboratory makes 978 Kill calls with zero mismatches,
unsupported paths or fatal failures. The shared Rust test stores now use one consistent projectile-then-grid
lock order, so the 389-test suite also passes under its normal parallel harness.

Remaining styles, in admission order, are: 1, 3, 5, 6, 7, 9, 10, 14, 15, 16, 19, 22, 25, 26, 29,
35, 39, 45, 53, 60, 61, 62, 66, 67, 75, 79, 81, 84, 88, 92, 99, 100, 102, 108, 112, 113, 117,
118, 120, 121, 124, 140, 142, 144, 147, 150, 155, 156, 158, 160, 163, 165, 169, 177, 190, 197,
204, 205 and 206. Style 1 remains open for exact presentation recipes and its final production differential.
**Stack defect: CLOSED by `P25-STACK-001`.** The debug `cargo test` needs no environment variable; `RUST_MIN_STACK` is not set anywhere and is not needed. All 434 tests pass on the default 2 MiB test thread, checked one process per test. The attribution in the old note was wrong and is corrected in the row below: no style 2 or style 3 test ever overflowed.

**Style 3 (`P25-AI-003`) admitted on fixture and control evidence (`LOG.md`, admission entry). `P25-STACK-001` PASSED (see the row below). NEXT: `P25-AI-005`.** Then styles 6 and 7, then `CP25-155`.

**`CP25-155` PASSED (2026-11-27).** Styles 5, 6 and 7 admitted (155 of 210). Full AI-only sweep: 425 types, 63,191 ticks,
0 divergences; update sweep: only the type 535 noise floor; the four guarded arms hash `mybase` with 0 mismatches and 718
authoritative transactions in both live arms; host build 0 errors; lifecycle passes; saves unchanged. Evidence
`reports/projectile-abi25/checkpoint-155/`. The remaining 55 styles are taken smallest-first; `CP25-160` follows the next
five.

**`CP25-160` PASSED (2026-11-27).** Styles 39, 160, 156, 35 and 79 admitted (160 of 210). Full AI-only sweep: 457 types,
64,476 ticks, 0 divergences; update sweep: only the type 535 noise floor; the four guarded arms hash `mybase` with 0
mismatches and 718 authoritative transactions in both live arms; host build 0 errors; lifecycle passes; saves unchanged.
Evidence `reports/projectile-abi25/checkpoint-160/`. 50 styles remain, smallest-first; `CP25-165` follows the next five.

**P25-STACK-001: PASSED (2026-11-25). Continuation state is passed by `&mut`.** The row's stated premise was wrong and the
measurements are recorded here, because the wrong premise would have produced a change that fixed nothing.

**What the premise said:** the debug overflow was "in some style 2 tests", caused by by-value moves of `ProjectileAiContextState`
through "every arm of styles 2 and 3", and the fix was scoped to those arms plus `projectile_ai_context_advance`.

**What was measured.** With no variable, 142 of 434 tests overflowed a 2 MiB thread (134 in `projectile::tests`, 8 in
`projectile::k23_group_tests`); **0 were style 2 or style 3 tests.** Styles 2 and 3 never overflowed because their drivers
already ran on a 64 MiB scoped thread. A gdb backtrace at the fault showed the overflow is a **single frame**, three frames
into the crate: `kill_step` (ABI 23, `projectile.rs:6434`, 3,115 lines) had a debug frame of **2,430,104 bytes**, larger than
the whole thread on its own. The cause is 266 by-value `Ok((state, command))` return sites, each a non-reused debug stack slot
of 4,474 bytes. `KillPumpState` was already passed by `&mut`; it was the *return* type that cost the stack.

**Measured debug frames before, and who owned them:** `ai001_prelude_advance` 10,590,584 (style 1); `kill_step` 2,430,104
(ABI 23); `projectile_ai_simple_advance_with_context` 1,669,608; `projectile_ai_context_advance` 1,295,560; `ai3_advance`
966,616; `scheduler_advance` 657,240 (ABI 24); `ai2_advance_chain` 510,776. Styles 2 and 3 were ~1.5 MB of ~18 MB and sat on
no overflowing path, so the scope as written would have left all 142 tests overflowing.

**Scope actually converted** (decided by the plan owner, 2026-11-25, on these measurements): `kill_step`,
`scheduler_emit_queued` and `scheduler_advance`, `ai001_prelude_advance`, `projectile_ai_simple_advance`/`_with_context`,
`projectile_ai_context_advance` and all 73 `ProjectileAiContextState` continuations (styles 2 and 3 included). Each now takes
`&mut` state and returns `Result<KillCommand, i32>` (or `Option<KillCommand>`); 991 by-value return sites were rewritten with
balanced-paren matching, never by line regex. The `repr(C, packed)` layouts and every FFI signature are unchanged, so there is
no ABI change.

**Transactional semantics preserved deliberately.** `trs_projectile_ai001_resume` must leave the stored state untouched when a
resume fails, so it advances a copy and publishes it only on success; the same for `trs_projectile_kill_*`, the scheduler FFI
entries and the batch-slot path, each of which left its output untouched on `Err` before and still does.

**Evidence.** (1) `cargo test -p terraria_rs` is **434/434 green with no environment variable**, and **0 of 434** tests
overflow at 2 MiB checked one process per test (was 142). `cargo test --release` is 434/434. The `RUST_MIN_STACK` note is
removed from `MACHINE_REPLICATION_GUIDE.md`, `plans/48` and this row. (2) A guarded 600-tick arm is byte-identical to
`oracle/mybase.txt` (see the row's log entry). (3) Release frames re-measured: the FFI entries
`trs_projectile_ai_context_start`/`resume` and `trs_projectile_kill_begin`/`resume` are **4,096 bytes** each, down from about
12,800; the largest frame anywhere in the release cdylib is 4,096 bytes. Largest debug frame is now about 615 KB, against
2,430,104 before.

**Both test-harness accommodations retired.** `RUST_MIN_STACK` is gone, and `on_big_stack` (the 64 MiB scoped thread) is
deleted, with the drivers calling their inner functions directly.

**The row's scheduling rationale did not survive the measurement, and this is recorded so it is not reused.** The row was
scheduled now because "its cost scales with the number of admitted styles: two styles today, sixty if deferred". The cost was
in fact concentrated in `kill_step` (266 sites) and `ai001_prelude_advance` (58), both fixed in size and independent of how
many styles are admitted. What scales is the per-style arms, at 11-16 sites each: the cheap part. Doing the row now was still
right, because the dispatcher it also converts does grow per style, but the urgency argument as written was not supported.
regression evidence (`LOG.md`, 2026-11-25). Its production exercise is deferred to `P25-FINAL`; nothing in its row
shows it running end to end in production. ABI 26 remained forbidden until all 210 styles and `P25-FINAL` passed; both happened on 2026-11-27 (ABI 25 closed, exported ABI 25).

## ABI 26: damage and interactions

**Closed 2026-11-27 (smoke checks only, user decision).** Done as P26-001 (gate, hitbox), P26-002/003 (multiplier,
PvE iteration, gates, Colliding), P26-004 (the PvE hit), P26-005 (CutTiles, powders, PvP, EvP) and P26-FINAL; whips,
melee extensions and lasers were folded into the Colliding and hit slices. See LOG.md.

The fixed sequence is hitbox selection, PvE eligibility, PvE target iteration, PvP, local immunity,
static immunity, penetration/knockback/critical decisions, whips and melee extensions, lasers, tile
cutting/powders, and on-hit spawning. These are numbered `P26-001` through `P26-011`, with suffix
splits where required and checkpoint pairs after slices 005 and 010. `P26-FINAL` closes the ABI with
server-owned and client-owned hit demonstrations.

## ABI 27: remaining gameplay and scheduler completion

**Closed 2026-11-28 (smoke checks only).** P27-001..003 fishing, P27-004..006 reflection/shimmer/golf, P27-007..009
interruption and targeting helpers (audit: plan 53), P27-010 plan 53's managed decisions, P27-011 the one-call update
(plan 54), P27-FINAL. See LOG.md.

The fixed sequence is fishing context, fishing rolls, bobber delivery, reflection, shimmer behavior,
golf, targeting utilities, interruption, remaining special gameplay helpers, compatibility-view
reconciliation, and the one-call `Main.UpdateProjectiles` replacement. These are numbered `P27-001`
through `P27-011`, with checkpoint pairs after slices 005 and 010. `P27-FINAL` runs the complete
projectile demonstration and marks gameplay ownership complete; presentation-only adapters remain C#.

**Checkpoint rule (P23-LAB-002):** `PROJECTILE_LAB_GUARD=1` is mandatory for every `CP`-prefixed row and every 600-tick paired run. It is optional in ordinary slices. Current measurements put a guarded full laboratory arm at roughly 530-610 seconds versus 52-59 seconds unguarded, so budget about 10x wall time. A checkpoint that runs without the guard is not a checkpoint.
