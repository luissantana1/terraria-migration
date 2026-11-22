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
| P23-FINAL-C3 | **NEXT** | Replace opaque K23 services 5 and 10 with Rust-owned cross-projectile decisions | pending | pending | P23-FINAL-C4 |
| P23-FINAL-C4 | **PENDING** | Replace opaque K23 services 1, 6, 7 and 11 with packed entity decisions and explicit host effects | pending | pending | P23-FINAL-C5 |
| P23-FINAL-C5 | **PENDING** | Replace opaque K23 services 8 and 9 with packed input/scheduler decisions | pending | pending | P23-FINAL-C |
| P23-FINAL-C | **PENDING** | Close ABI 23 with full paired validation and documentation | zero unsupported Kill paths and mismatches, no opaque gameplay-decision services | pending | P24-000 |

The census slice expands the table before further Kill implementation. Each generated row must name
its exact projectile types and external services; “finish the remaining Kill branches” is never a
valid executable row.

## ABI 24: update and movement

The reserved slice order is fixed. Split a row before implementation if its source census exceeds
the slice bound; use suffixes such as `P24-006A` and `P24-006B`.

1. `P24-000`: ABI layout and update snapshot extensions only.
2. `P24-001`: native outer-slot iteration skeleton without gameplay authority.
3. `P24-002`: extra-update ordering and per-slot early-return state.
4. `P24-003`: lifetime, active-state and Kill ordering.
5. `P24-004`: old-position/rotation trail advancement.
6. `CP24-001A/B`: first five-slice build and runtime checkpoints.
7. `P24-005`: wet, honey and shimmer state transitions.
8. `P24-006`: wind and basic position integration.
9. `P24-007`: tile-collision composition through the internal Rust collision core.
10. `P24-008`: section and network-update decisions.
11. `P24-009`: resumable update host-command pump.
12. `CP24-002A/B`: second checkpoint pair.
13. `P24-FINAL`: atomic scheduler rewrite and ABI 24 acceptance.

## ABI 25: AI dispatch

1. `P25-000` inventories every dispatched AI style and all type-specific branches.
2. IDs `P25-AI-001` through `P25-AI-210` are reserved for one AI style each; absent styles are
   marked `not present`, never silently skipped.
3. A style over the slice bound is divided by state-machine phase (`A`, `B`, `C`) before coding.
4. A new external service gets its own `CMD` slice before the style can be admitted.
5. Every five completed implementation slices receive `CP25-NNN-A/B` build/runtime checkpoints.
6. `P25-FINAL` differentially sweeps every present AI style and closes ABI 25.

## ABI 26: damage and interactions

The fixed sequence is hitbox selection, PvE eligibility, PvE target iteration, PvP, local immunity,
static immunity, penetration/knockback/critical decisions, whips and melee extensions, lasers, tile
cutting/powders, and on-hit spawning. These are numbered `P26-001` through `P26-011`, with suffix
splits where required and checkpoint pairs after slices 005 and 010. `P26-FINAL` closes the ABI with
server-owned and client-owned hit demonstrations.

## ABI 27: remaining gameplay and scheduler completion

The fixed sequence is fishing context, fishing rolls, bobber delivery, reflection, shimmer behavior,
golf, targeting utilities, interruption, remaining special gameplay helpers, compatibility-view
reconciliation, and the one-call `Main.UpdateProjectiles` replacement. These are numbered `P27-001`
through `P27-011`, with checkpoint pairs after slices 005 and 010. `P27-FINAL` runs the complete
projectile demonstration and marks gameplay ownership complete; presentation-only adapters remain C#.
