# Complete Projectile Ownership

Projectile migration is split across ABI 23 through ABI 27. The boundary is the single projectile
scheduler tick: managed state is imported in bulk, Rust performs gameplay work, ordered host commands are
resumed by C#, and changed compatibility slots are exported once. Individual projectile fields never call
through the ABI.

## ABI 23 — storage and lifecycle

The native store has 1,001 packed slots, generations, the 256-by-1,001 key map, per-projectile NPC/player
immunity, network-skip state, and trail state. It also imports the complete static NPC-immunity table.
Reference-valued compatibility state is represented by stable presence or value tokens; the managed object
remains available to presentation and unported callers.

`PROJECTILE_SHADOW=1` imports and exports the complete store at the deterministic scheduler boundary and
compares it byte-for-byte. The lifecycle laboratory independently covers oldest-slot selection, generated
keys, lookup, allocation, and `ClearAll`, restoring the imported native state after destructive probes.
`PROJECTILE_LIVE=1` is reserved for the atomic lifecycle rewrite and is not considered accepted merely
because the storage round trip passes.

Current ABI 23 evidence includes variable trails through the real 120-entry maximum and a checked-in
generated table for all 1,136 `SetDefaults` types. The six actual randomized defaults are 221, 729, 976,
977, 1001 and 1045 (the initial planning list incorrectly named 978 instead of 977). An exhaustive managed
sweep makes 1,331 defaults comparisons and 7,180 finalization comparisons with zero mismatches. The
defaults artifact regenerates byte-for-byte with `tools/projectile-defaults.sh --verify`.

Native setup now has transactional first-free, randomized reservoir, oldest fallback, pooling, explicit and
generated key, generation-wrap and rollback paths. Nineteen focused projectile tests pass. A fixed-point
foundation rewrite wires lookup, clearing, oldest selection, setup, defaults, transformation, spawn
initialization and finalization in both private trees. A restored laboratory covers five synthetic spawns and
the 600-tick run adds two natural spawns; shadow and `PROJECTILE_LIVE=1` each report zero mismatches and are
byte-identical to `oracle/mybase.txt`, with unchanged saves.

The transactional `Kill` pump is now wired through a second fixed-point rewrite and production shadow/live
wrapper. Its caller-owned state supports rollback, ordered cancel-channel, explicit presentation recipes,
player buffs and network-kill commands, and commit only after completion. The reviewed native set now contains 189 active
types: five ordinary arrows, four common-only deaths, twenty presentation-only families, the first three
families where Rust also owns the `velocity = oldVelocity * 0.2f` state mutation, and owned child spawning
for types 237/243/291/295/478 (including exact 75%/80% damage and knockback scaling). Type 249 is the first
multi-command damage path: Rust orders presentation, resize/penetration mutation and host `Damage`, imports
the complete resulting projectile delta, then resumes destruction. Types 818, 710, 856, 608 and 539 extend that pump
to visual-before-damage, damage-before-visual, AI mutation, penetration mutation, 40/128-pixel recentering,
80-pixel damage hitboxes, and armor-shader presentation paths. Types 658/618/620 and
601/625-628/631 add reviewed fragment, portal and presentation-only families. Types
572/581/585/590/671/675/811/814/819 add the adjacent visual-only branch group. Type 676 adds the first
external player mutation: Rust decides the exact active/dead/god-mode/distance gate and orders buff 197 for
900 ticks from packed local-player facts. A disposable client pass proves one player-buff command while the
dedicated server correctly proves the no-command branch. Types 756/961/962/1036/1038/1116 add six
particle-only branches, including their exact RNG-consuming host recipes. Types 949/1084/1098/1123 add
torch/arc presentation branches with their original dust mapping, color and velocity rules. Types
920/921/926/937 add the four radial particle branches and their exact dust counts, colors and RNG order. A
restored laboratory exercises every active type plus the inactive early return; the one-tick shadow/live traces are identical with
388 calls, zero unsupported paths and zero mismatches. Paired 600-tick runs reach 390 Kill calls and are
byte-identical to each other and `oracle/mybase.txt`, with zero RNG, Projectile, or Liquid mismatches.
The pure `PrepareBombToBlow` transition is now native for every resize profile: tile collision, AI, alpha,
center-preserving geometry, damage and knockback mutations are covered exhaustively. A transactional native
export and fixed-point access rewrite drive a restored 75-case C#/Rust differential sweep with zero
mismatches in both harness modes. Types 28/29/30/37/397/470/516/517/519/588/637/1086/1087 now run
the full native bomb sequence: preparation, conditional self-hurt replay, `Damage`, tracked-sound stop,
presentation, networking and host tile explosion. Host commands now receive the staged native record before
execution, fixing live hitbox/state visibility for every command-pump path. Type 588 retains its distinct
RNG-driven dust/gore recipe, while the large-radius family preserves its temporary 200/240/250-pixel visual
geometry and final 10/22-pixel hitbox. Types 779/783/862/863 add the small liquid-bomb branch with its
48-pixel damage geometry, shared liquid-explosion effects and final 22-pixel tile-explosion hitbox. Type 1105
owns the separate non-bomb branch that deliberately reuses those same presentation effects without bomb
state mutation. Type 1020 adds the first achievement host command, with Rust ordering its altitude/owner
gate, tracked-sound shutdown and shared explosion visuals; a disposable client pair exercises exactly one
achievement command with zero Projectile mismatches. Type 164 adds the standard bomb branch whose preparation
preserves the original hitbox before the shared 22-pixel effect/tile phase. Forty-five focused Projectile
tests and all 197 Rust tests pass. Bomb types 75 and 102 add the first two-damage-command paths: Rust preserves
the first prepared hitbox, runs the shared visuals, then requests a second 128-pixel `Damage` pass before
restoring the final 22-pixel tile-explosion hitbox. The damage-tape rewrite now covers both `KillCSharp` and
its bomb helper. Types 108/1002 add original-size large effects followed by a 10-pixel final hitbox. Types
133-138/303/338/339/930 add the medium explosive family with its distinct sound, dust and eight-gore recipe.
Types 139-144/340/341 add the 200-pixel prepared family, with an 80-pixel effect geometry and 10-pixel final
hitbox. Type 1077 adds the first ordered WorldGen spread command (ice, radius 4.2) before tile explosion.
Types 910/911 and 784-792/799-801/805-807/810/903-906 extend that command to dirt, water, lava, honey and
dry spread with their exact recipes and radii. Types 793-798/808/809 add their 50-pixel smoke/fire/ring
presentation and final 10-pixel explosion hitbox. Types 776-778/780-782/803/804 add owner-local ordered
six-child liquid-ring spawning before tile explosion. Type 773 owns snapped scarab-dig direction and its
ordered tunnel command; type 1088 owns acorn presentation, the planting probe result, and plant-versus-drop
selection. Type 1054 orders the spider-boulder NPC service before common destruction, while type 681 owns
the goblin bomb's prepare/damage, 22-pixel visual, restored 80-pixel hitbox and second-damage ordering.
Types 873 and 1012 add their exact RNG-consuming ring/flame presentation. The complete AI-style-48 death
family (255/260/290/294/433) now has Rust-owned delay, authority and payload decisions with one ordered
particle-orchestra command. Type 1085 owns its old-velocity and position mutation plus the strict local-player
broken-mirror penalty decision. Types 662/680/685/686/704 add their exact tracked-sound and RNG-consuming
dust presentation paths. Types 664/666/668/706 own both Apprentice equipment-dependent damage hitboxes and
their exact post-damage effects; type 614 adds its standalone presentation. Types 634/635 preserve their one-
and two-draw pre-damage RNG ordering through an explicit host command, then own the centered 50-pixel damage
hitbox, penetration mutation and exact post-damage effects. Type 644 owns Rainbow Crystal presentation,
the owner gate, friendly-state mutation, temporary damage geometry and exact restoration. Type 645 reads the
native tile grid to choose the solid-tile lighting behavior before issuing its visual recipe. Sixty-four
focused Projectile tests plus one tile-grid integration test and all 218 Rust tests pass. Type 651 adds an
ordered, independently taped wiring/network command with Rust-owned authority, endpoints and tool-mode
payload. Types 661 and 596 add 160- and 60-pixel damage blasts; Rust owns resize order, penetration and
classic/expert damage selection before importing `Damage` and issuing the exact visual recipes. Type 659 adds
its AI-gated centered 80-pixel damage pass and exact post-damage effects. Types 641/643 add Rust-owned owner
gates and ordered cleanup of child types 642/644 through an independently taped host command; the
`projectile-kill-child-tape` rewrite is a fixed point in both trees. All 222 Rust tests pass. The remaining `Kill` branch
families and their RNG/effect command corpus remain the ABI 23 blocker; only after those land is the
foundation folded into the final atomic lifecycle mode and the visible lifecycle test completed.

Types 636, 619 and 617 extend the reviewed set to 192 active types. Rust now owns the Frostburn trail death's
single randomized child request, the cloud burst's packed randomized child group, and the Nebula blast's
damage/visual/keyed-child cleanup/randomized spawn ordering. Four new independently recorded commands preserve
the managed RNG and spawn services without duplicating effects. Their fixed-point rewrites are
`projectile-kill-random-spawn-tape`, `projectile-kill-random-cloud-tape`, and
`projectile-kill-nebula-tape`. The Kill laboratory now swaps in disposable projectile, dust and gore arrays;
this removes the shallow-reference leak discovered when synthetic child spawns changed later gameplay RNG.
The accepted corpus makes 394 targeted calls and 396 paired 600-tick calls with zero unsupported paths and
zero mismatches. Shadow, live and `oracle/mybase.txt` are byte-identical, the canonical world hash is
unchanged, both managed targets build with zero errors, and all 225 Rust tests pass.

Type 587 adds the first Kill service that mutates NPC presentation state. Rust selects the rainbow-slime
death branch and packs its exact position, dimensions, old velocity and HSL input; one independently taped
host command applies the slime/baby-slime rectangle filter, color blend, sound and dust sequence. The
`projectile-kill-rainbow-slime-tape` rewrite is a fixed point in both trees. Its restored laboratory installs
an actual intersecting inactive NPC slot, verifies the alpha mutation, and restores every changed field.
Coverage reaches 193 active types, 396 targeted calls and 398 paired 600-tick calls. All traces remain
byte-identical to `oracle/mybase.txt`, mismatch and unsupported counts are zero, the world hash is unchanged,
both managed targets build without errors, and all 226 Rust tests pass.

Type 616 is accepted as bounded slice P23-000. Rust owns its center-preserving 80x80 damage geometry,
selects visual recipe 70, imports the taped `Damage` result and preserves the original sound, four smoke
dusts, eighty flame dusts, gore and RNG order through the host recipe. The corpus now covers 194 active
types with 398 targeted calls and 400 calls in each paired 600-tick run. Shadow, Rust-live and
`oracle/mybase.txt` are byte-identical, unsupported paths and mismatches are zero, all sandbox and normal
save trees are unchanged, both managed targets build with zero errors, and all 227 Rust tests pass.
Evidence: `reports/projectile-abi23-kill/type616-shadow-600.txt`,
`reports/projectile-abi23-kill/type616-live-600.txt`, `reports/run-server-585429.log`, and
`reports/run-server-36623.log`.

Bounded slice P23-001 stages the shared pre-explosion decision for types 715-718 without admitting those
types to production. A non-production native probe preserves the projectile center while changing types
715/716 to 128x128 and types 717/718 to 240x240, then emits the existing ordered `Damage` command. Two
focused tests verify all four geometries, unchanged combat/lifetime fields, command order, and transactional
rejection of unsupported types or invalid pointers. Rust and the server build successfully; a focused
one-tick type-616 shadow/live regression makes 16 Kill calls per arm with zero unsupported paths or
mismatches and byte-identical traces. Production coverage remains 194 accepted active types until the
independent `AI_147_Explosion` service and the later tile-effect/admission slice are complete.

Bounded slice P23-002 adds ordered command 27 for the independently taped `AI_147_Explosion` host service.
The native payload contains the type, staged position, exact dimensions and AI selector, and focused tests
prove it follows the existing Damage request for all four types. The managed reference records one call and
compares the payload without duplicating effects; live execution invokes the preserved internal service once.
The atomic `projectile-kill-ai147-tape` rewrite applies two edits in each private tree and reaches a zero-edit
fixed point. Rust, server and client release builds pass, and focused one-tick shadow/live traces are
byte-identical with 16 Kill calls, zero unsupported paths, zero mismatches and an unchanged world hash.
Production coverage and the AI-147 command counter remain unchanged until P23-003 admits the family.

P23-003 admits types 715-718. Rust now owns the complete sound, centered 128/240-pixel resize, Damage,
AI-147 service and final tile-effect ordering. Types 716/718 use native radius 3/5 decisions centered on the
resized projectile; 715/717 remain non-destructive. A disposable 15x15 tile arena proves the distinction and
restores the original references. Six focused tests, Rust, server and client builds pass. Focused shadow/live
runs are byte-identical with 18 Kill calls, four AI-147 commands, nonzero tile commands, zero unsupported
paths or mismatches and an unchanged world hash. Coverage advances to 198 accepted active Kill types.

P23-004 admits type 589 with native red/green/purple/gold/white selection from `ai[1]` and exact packed
geometry. Host visual recipe 72 preserves Item27, thirty type-11 dusts, one multiplier draw per dust and the
first ten no-gravity half-velocity operations. P23-005 admits type 502 with native recipe selection while
preserving its complete synchronized trail; host recipe 73 scans entries in order, skips exact zero positions,
adds half the projectile size, and emits one hue-randomized no-gravity type-66 dust per remaining entry.
Focused tests, all builds and paired one-tick runs pass with zero unsupported paths or mismatches, identical
traces and unchanged world hashes. Focused coverage advances to 200 accepted active Kill types pending the
CP23-001 full checkpoint.

P23-008S admits type 385. Rust owns the visual selection, difficulty-dependent spawn parameters and the
owner-local 100-row downward search through the native tile grid. Host recipe 79 preserves the sound and
36 radial dust operations; command 30 is independently taped in shadow mode and spawns type 384 or 386 with
the exact AI values in live mode. Focused shadow/live runs each report one command, 20 Kill calls, zero
unsupported paths and zero mismatches, with byte-identical one-tick traces matching baseline tick 0.

P23-008D admits types 424-426. Rust preserves C# integer-half centering, truncates `128f * scale`, applies
the owner-local `localAI[1]` and penetration changes, and orders host recipes 80/81 around the existing
independent Damage tape. Focused shadow/live runs make 24 Kill calls with zero unsupported paths or
mismatches and produce identical traces matching baseline tick 0.

P23-008L admits types 1037/1049. Command 31 independently tapes their early message-27 network update;
recipe 82 preserves the pre-resize sound and recipe 83 preserves post-Damage visuals including the exact wet
gate. Rust owns both resize stages and the owner-local combat-state changes. Focused paired runs report two
network commands, 22 Kill calls, zero unsupported paths or mismatches and identical baseline tick 0.

P23-009 admits types 399, 323, 378 and 1097 through recipes 84-87. Rust owns each recipe choice plus the
owner and `ai[1]` gates for randomized child groups. Command 32 independently records the full type, combat,
center and velocity input before the host consumes the original RNG and spawn order. Paired runs make 26
Kill calls and two child-group commands with zero unsupported paths or mismatches and identical traces.

P23-010 admits types 270, 837, 265, 355, 304, 263, 261 and 928 through presentation recipes 88-94. Rust
owns the type-837 `penetrate != maxPenetrate` sound decision; no gameplay host service is present in the
preserved branches. Focused paired runs make 34 Kill calls with zero unsupported paths or mismatches and
identical baseline tick 0.

P23-011 admits types 229, 239, 245, 264, 206, 225, 227 and 120. Rust owns the falling-velocity and alpha
gates and selects recipes 95-99. Type 229 reuses command 32; its independently rewritten host service
preserves the two ordered sixteen-projectile RNG groups. Paired runs make 34 Kill calls and one group command
with zero unsupported paths or mismatches and identical baseline tick 0.

P23-012 admits types 181, 189, 566, 178 and 289. Recipes 100-102 preserve the simple six-dust path and the
two dense randomized dust/gore paths with their exact host RNG order. These branches have no gameplay state
or external mutation service. Paired runs make 28 Kill calls with zero unsupported paths or mismatches and
identical baseline tick 0.

P23-013V admits types 475, 505, 506, 171, 1124, 166 and 158-161 through recipes 103-106. Rust owns the
branch and gate decisions while the host preserves presentation allocation and the original curved-chain
single-precision operation order. Paired runs make 38 Kill calls with zero unsupported paths or mismatches.
Type 117 remains isolated in P23-013S because it spawns gameplay projectiles.

P23-013S admits type 117 through recipe 107 followed by owner-local command 32. Its dedicated independent
rewrite records and replays the two randomized type-1124 children without duplicating effects. Paired runs
make 20 Kill calls and one child-group command with zero unsupported paths or mismatches.

CP23-002 accepts the accumulated P23-007 through P23-013 work. All 249 Rust tests and all release builds
pass. The paired 600-tick runs make 500 Kill calls each with zero unsupported paths or mismatches, and both
traces are byte-identical to `oracle/mybase.txt`. Normal and sandbox save hashes remain unchanged.

P23-014V adds the runtime projectile-pet fact to the packed Kill context. Rust preserves the source ordering:
types 191-194 always use recipe 108, while types 1024/93 use recipes 109/110 only when the dynamic pet gate is
open. Paired runs make 30 Kill calls with zero unsupported paths or mismatches.

P23-014G1 through P23-014G2C complete the type-99 continuation group. Rust owns the exact state and branch
ordering while independent host tapes cover projectile network updates, randomized item drops, the type-1048
world-spread mutation and type-1053's resumable 9x9 lava-placement scan. The accepted type-1053 pair makes
20 Kill calls and 45 lava commands with zero unsupported paths or mismatches and baseline-identical tick 0.

P23-015V assigns recipes 112/113 to types 1005/763. Rust performs the repeated velocity multiplications in
the original loop order; the host retains presentation allocation. The focused pair makes 22 Kill calls with
zero unsupported paths or mismatches.

P23-015G assigns recipe 114 to type 772 and uses command 35 for the owner-local two-item geode drop. The
private source rewrite records the request independently and reaches a zero-edit fixed point in both trees.

P23-015R uses command 36 before recipes 115/116 so type 1078's item RNG remains ahead of tracked-sound RNG,
resize, Damage and wet-dependent visual RNG. Rust owns the exact state and command ordering.

P23-015S assigns recipe 117 and command 37 to type 655. Rust owns the repeated velocity updates and wet/dry
decision; the host executes the ordered item or NPC service. The synthetic laboratory uses a disposable NPC
array so spawned entities cannot leak into the measured tick.

CP23-002C closes this expanded group with 258 passing Rust tests and successful Rust/server/client builds.
Both 600-tick arms make 543 Kill calls with zero unsupported paths or mismatches and match each other and the
stored baseline byte-for-byte. The checkpoint also made the type-1053 laboratory transactional by restoring
the 16x16 tile area changed by its 45 lava-placement commands; all save hashes remain unchanged.

P23-016V assigns recipes 118/119 to types 728/729. Rust owns the dispatch decision; the host retains their
sound, dust, screen-dependent gore and presentation RNG. Neither type changes gameplay state in `Kill`.

P23-016G1 assigns recipe 120 to presentation-only types 724-726, 907 and 1133. Rust owns exact dispatch;
managed presentation preserves type 907's reduced dust/gore velocities and type 1133's alternate dust type.

P23-016G2 assigns recipe 121 and command 38 to type 723. Rust owns the owner/AI gate and ordered request for
item 4143; shadow mode consumes the independently recorded `RequestNewItem` payload, while live executes it
once against the disposable item array.

P23-017V assigns recipes 122-124 to types 967/1026/177, reuses the tracked-sound command for type 969, and
admits type 1134's intentional no-op branch. All five retain gameplay state exactly.

P23-018V assigns recipes 127-129 to presentation-only types 118/119/128/359/309/308. P23-018D adds recipe
130 for type 1120 while Rust owns its centered 112x112 resize, penetration and local-immunity rewrite,
ordered Damage request, and restoration to 22x22. The independent Damage tape matches the intermediate
state before restoration.

## Later checkpoints

- ABI 24: outer update loop, movement, collision/liquid composition, trails, lifetime, and resumable host
  commands.
- ABI 25: every AI style and type-specific dispatch group, differentially swept from synthetic states.
- ABI 26: PvE/PvP damage, immunity, penetration, whips, lasers, tile cutting, and on-hit effects.
- ABI 27: fishing, reflection, shimmer, golf, targeting, interruption, remaining gameplay helpers, and the
  one-call `Main.UpdateProjectiles` scheduler replacement.

Presentation-only texture, color, localization, and drawing helpers remain managed until rendering moves.
The old Rust attempt may supply arithmetic and rule ideas, but its scheduling and simplified gameplay are
not accepted without comparison against the preserved decompiled implementation.

## Current ABI 23 handoff

P23-023 through P23-026 add recipes 152-170. Rust owns the dense elemental damage/state branches, the
shared HitTiles table, visual tails, returned-item decisions, and compact legacy dispatch. Command 41
replays static-immunity reset after types 283/286; command 42 replays the owner/no-drop item request for
types 761/762. CP23-004 accepted this boundary with 277 Rust tests and 691 paired 600-tick Kill calls per
arm; focused validation then accepted P23-024 through P23-026. ABI remains 23.

P23-027 adds recipes 171-175 for compact legacy types 109/39/71/179/40/21/471/532/1111/583/584. Rust
owns exact dispatch while the managed presentation service preserves sound, dust scaling and the distinct
type-583/type-584 color payloads. Focused paired validation makes 50 Kill calls per arm with zero unsupported
paths or mismatches. P23-028 is next.

P23-028 adds recipes 176-180 for types 24/27/38/44/45/41. Type 41 is not presentation-only: Rust owns its
owner gate, penetration mutation, C# integer-division centering into a persistent 64x64 hitbox, and ordered
Damage command after the visual recipe. Focused paired validation makes 57 Kill calls per arm with zero
unsupported paths or mismatches. CP23-005A is next.

CP23-005A/B accepts the recipes 152-180 boundary with 283 passing Rust tests, successful Rust/server/client
builds and zero-edit relevant rewrite modes in both private trees. Both 600-tick arms make 777 Kill calls,
report zero unsupported paths and mismatches, and match `oracle/mybase.txt` byte-for-byte. All ten save
hashes remain unchanged. P23-029 is next.

P23-029 adds visual recipes 181-183 and the independently taped complex legacy spawn service. Rust owns
type 514's owner-local penetration, integer-centered 112x112 hitbox, AI mutation and Damage ordering. The
managed service reproduces the RNG and child-spawn effects for types 306, 469 and 183 while Rust selects
the branch and supplies its state. Focused paired validation makes 65 Kill calls and three complex service
commands per arm with zero unsupported paths or mismatches; both traces match baseline tick 0 and all ten
save hashes remain unchanged. P23-030 is next.

P23-030 adds recipe 184 for the exact type-specific presentation paths of 167-170 and 415-418. Rust owns
the shared `aiStyle == 34` decision, non-owner `timeLeft = 60` rule, C# integer-division centering into the
192x192 damage hitbox, penetration mutation and Damage ordering. Focused paired validation makes 73 Kill
calls per arm with zero unsupported paths or mismatches; both traces match baseline tick 0 and all ten save
hashes remain unchanged. P23-031 is next.

P23-031 adds recipes 185-190 for the final legacy roots. Rust owns the staged 1023/312/246 hitbox geometry
and Damage ordering, type-246 child-spawn decision, 370/371/936 area-buff selection, and the owner-local
69/70/621 world conversion after network notification. The child group reuses command 32; commands 44 and
45 provide independently taped aggregate area-buff and conversion services. Focused paired validation makes
89 Kill calls, one child service, three area buffs and three conversions per arm with zero unsupported paths
or mismatches. Both traces match baseline tick 0 and all ten save hashes remain unchanged. P23-032 is next.

P23-032 completes the remaining K01 gameplay roots. Rust selects type-472 web creation; owns the
1122/1091/1117 lightning prepare, Damage, optional self-hurt, cleanup and tree-child order; owns type 1080's
strict local-player intersection, buff and early return; and stages the 79/16/34 damage hitboxes. Commands
46-49 isolate host-only web and procedural-lightning work. Recipes 191-198 call an idempotently generated
managed adapter containing the exact original trail/dust presentation bodies. The 287-test suite, three
builds and rewrite fixed points pass. Focused shadow/live runs make 80 Kill calls, one buff, one web and
three lightning prepare/clear services per arm with zero unsupported paths or mismatches; traces match
baseline tick 0 and all save hashes remain unchanged. P23-033 is next.

P23-033 completes the remaining K02/K03 root batch. Rust admits 39 root types, maps their exact managed
presentation to recipes 199-231, and owns every persistent source-projectile geometry, penetration,
immunity and Damage-order decision. Command 50 carries eleven independently recorded host-service
categories covering tower shields, randomized/targeted child spawning, projectile-group updates, mounts
and area buffs. Presentation runs against a temporary compatibility record and is restored immediately,
so it cannot become authoritative gameplay state. The complete suite passes 289 Rust tests; both managed
builds and the atomic K02/K03 rewrite fixed point pass. Focused shadow/live runs each make 95 Kill calls
and 11 command-50 crossings with zero unsupported paths or mismatches, baseline-identical tick 0 and
unchanged saves. P23-034 is next.

P23-034 replaces the previous inference from admitted IDs and focused call counts with an executable
source census. `tools/audit-projectile-kill.py` hashes the pristine `Kill` and `Kill_ExplodeTiles` methods,
expands 438 explicit projectile IDs, derives five aiStyle families plus all 19 bobber defaults, and
classifies all ten cross-entity type tests. No source test is unreviewed. The audit also disproves ABI-23
completion at this point: generic Seraph/bobber behavior, 13 helper-only IDs, aiStyle-10/cracked-brick
effects, helper item returns and type-587 NPC colour mutation remain. P23-035 through P23-038 are the
bounded repair slices; P23-035 was the first repair.

P23-035 closes both state-driven generic gaps. Rust recognizes the Seraph feature bit for every default
aiStyle-1 projectile and emits ordered command 51 for the preserved particle service. It recognizes every
default bobber through the packed flag, validates the sonar item against the runtime item count, emits
command 52 only for the local owner, and resets `ai[1]` only after the service resumes. The generated C#
helpers contain presentation/player-item services only; shadow mode records their exact inputs. The release
suite passes 291 tests, both managed builds have zero errors, and the rewrite is a zero-edit fixed point in
both private trees. Paired focused runs make 77 Kill calls, one Seraph command and 19 bobber commands per
arm with zero unsupported paths or mismatches. Their traces equal baseline tick 0 at SHA-256
`1f8a0b7c730fdbc7dedd93dc8226ccf8ff2fc3bf9d5ebc76ae873af8525e1a6a`; all ten save hashes are unchanged.
P23-036 is next.

P23-036 migrates the complete `Kill_ExplodeTiles` falling-tile and cracked-brick helper decisions. Rust's
static payload table covers all 20 ordinary aiStyle-10 defaults, while commands 56-60 isolate the original
tile probe, forced placement, support-shape correction, placement network message and blocked item drop.
Commands 53-55 preserve cracked-brick presentation, the exact eligible `Next(2)` request and ordered tile
kill/network service for types 736-738. The host returns observed storage results before Rust resumes; it
does not choose the gameplay branch. The release suite passes 293 tests, both managed targets build with
zero errors, and `projectile-kill-tile-helper-tape` is a zero-edit fixed point in both trees. Paired focused
runs make 85 Kill calls and cover every new service category with zero unsupported paths or mismatches.
Their traces equal baseline tick 0 at SHA-256 `1f8a0b7c730fdbc7dedd93dc8226ccf8ff2fc3bf9d5ebc76ae873af8525e1a6a`;
all ten save hashes are unchanged. P23-037 is next.

P23-037 migrates every remaining item-return branch in `Kill_ExplodeTiles`. Command 61 carries the Rust-
selected item, stack, ownership, owner and position; the packed Kill context now includes `Main.remixWorld`
so type 12's world gate is native rather than inferred by the host. Types 171/475/505/506 preserve both
`ai[1] == 0` and truncated `10 - ai[1]` branches, while 155 and 861 preserve their ownership, offset and
stack rules. The generated rewrite wraps all eleven source service sites without changing their conditions.
The 295-test suite and all builds pass, both private trees reach zero edits on a second pass, and paired
runs make 80 Kill calls plus 12 command-61 services per arm with zero unsupported paths or mismatches.
Traces equal baseline tick 0 at SHA-256 `1f8a0b7c730fdbc7dedd93dc8226ccf8ff2fc3bf9d5ebc76ae873af8525e1a6a`;
all ten save hashes are unchanged. P23-038 closes the final catalogued semantic repair: commands 62/63
carry Rust-selected type-587 NPC colours and preserve sound/colour/dust ordering from a packed pre-reference
NPC snapshot. The release suite passes 296 tests, both managed builds pass, focused shadow/live runs have
one colour and one dust command per arm with zero unsupported paths or mismatches, their traces match the
baseline, and all ten save hashes are unchanged. The source admission audit now marks every cross-entity
test covered. P23-FINAL-A consolidates the accepted lifecycle and Kill rewrites into a single transactional
`projectile-lifecycle` mode. A scratch clean source applies once and is unchanged on its second pass; both
private trees likewise apply the atomic certification once and then reach zero edits. An intentionally broken
final manifest is rejected with no write, and both managed targets still build. P23-FINAL-B adds a disposable
visible client demonstration. Both arms pass ordinary expiry, child spawn, explosion/Damage and type-80 tile
effect phases with four Kill calls, five spawns, zero unsupported paths/mismatches, identical semantic hashes,
twelve screenshots, exact restoration and unchanged canonical saves. P23-FINAL-C is next.

The closure audit subsequently proved command 50 was still too broad: its K23 services retained RNG,
targeting and spawn decisions in C#. P23-FINAL-C1 removes services 2 and 4 from that opaque boundary.
Rust now requests each RNG draw and emits exact child spawn payloads for types 567, 568 and 521; the host
only supplies random values and creates the already-decided child. Focused shadow/live evidence is exact
with 16 draws and five children per arm. Services 1, 3 and 5-11 remain explicit ABI-23 blockers.

P23-FINAL-C2 removes service 3 from that blocker set. The ABI now carries packed NPC eligibility and hitbox
facts, while Rust owns type 483's distance/line-of-sight selection, exact rejection shuffle, RNG sequence and
type-484 spawn payloads. Focused validation covers both zero-target and targeted states with two calls, 261
shuffle requests, 293 total RNG requests and ten exact spawns per arm. All 298 Rust tests, three builds,
source audit, rewrite fixed points, trace comparison and save hashes pass.

P23-FINAL-C3 and C4 subsequently remove services 5/10 and 1/6/7/11. Rust now owns their packed
cross-projectile selection, mutations, RNG and spawn decisions, pillar shield arithmetic, mount decisions,
and local-player/town-NPC buff selection. The current release suite has 311 passing tests, and the accepted
guarded pairs, managed builds, rewrite fixed points, baseline comparisons and save checks pass.

P23-LAB-004 is accepted. Its 44-field writer table, generic pre-reference detector, three negative proofs,
dynamic owner/local player guard, transactional tile restore, deterministic cracked-brick outcome search,
and fixed 509-type denominator all pass. The clean guarded shadow/live arms each report 960 certified Kills,
3 search Kills, 509/509 coverage and zero unsupported paths, mismatches or leaks; traces and saves are exact.
P23-FINAL-C5 is accepted. Rust now owns service 8's gravity-aware screen/mouse aim and type selected by
`localAI[0]`, plus service 9's next-free-slot/update-loop lifetime adjustment and the full type-640 spawn
payload including `ai[0..1]`. Focused paired evidence has three calls per service, no opaque command-50
work, zero unsupported paths/mismatches, exact traces and unchanged saves. The release suite has 313 tests.
P23-FINAL-C closes ABI 23. Default, guarded shadow and guarded Rust-live 600-tick traces are identical to
each other and the stored baseline. Both guarded arms cover 509/509 types with 966 certified Kills, 3 search
Kills, zero opaque K23 service calls, zero unsupported paths, mismatches or leaks. The 313-test suite, all
builds/audits/fixed points and all ten save hashes pass. P24-000 is accepted: ABI 24 now imports and exactly
round-trips the packed tick-global update context and 255 owner-player records, with transactional validation
and no update-loop authority. The 315-test suite, three builds, source audit, rewrite fixed points, paired
one-tick traces and save checks pass. P24-001 is accepted: Rust emits the fixed 0-999 slot walk, excludes the
sentinel, and compares imported presence/activity/identity without making a gameplay decision. Both focused
arms report one iteration, 1,000 visits and `authoritative=0`; 317 tests, builds, audits, traces and saves pass.
P24-002 is accepted. Rust transactionally plans every slot's missing/inactive/no-substep result, exact
`extraUpdates + 1` pass sequence, `numUpdates` state and type-640 delay decrements without mutating gameplay.
Natural one-tick shadow/live arms each observe 1,000 inactive slots; the restored targeted probe covers four
scheduled steps, three early returns and two delayed steps. All 319 tests, three builds, audits, trace
comparisons and save checks pass.
P24-003 is accepted. Its resumable checkpoint owns the end-of-substep lifetime ordering: inactive exit,
DD2 compensation, wrapping decrement, independent time-expiry and penetration Kill requests, returned Kill
state, and inactive/local/nonlocal continuation. Six restored cases produce three ordered requests in both
arms with zero mismatches. All 321 tests, three builds, audits, trace and save checks pass. P24-004 is now
the sole active row: old-position/rotation trail advancement only.
P24-004 and CP24-001 are accepted. Rust owns modes 0–5 history updates, mode-3 smoothing, mode-4 owner
movement and the mode-1 stationary presentation decision in detached transactional storage. The 323-test
suite and all builds/audits pass; four 600-tick modes match the baseline and saves are unchanged. P24-005 is
the sole active row: wet, honey and shimmer state transitions only.
P24-005 is accepted. Rust now reads contacts through the native tile grid in production and owns water,
lava, honey and shimmer entry/exit flags, wet cooldowns, type-155 exit velocity, water destruction, type-2
transform, type-34/type-80 exceptions and ordered presentation/Shimmer commands. A separate contact-fed
validation seam covers every transition without world mutation. All 325 tests, three builds, audits,
paired one-tick traces and all ten save hashes pass. P24-006 is the sole active row.

P24-006 is accepted. Subsequent focused work completes P24-007 setup, native-grid movement, final slope
correction, tile-effect candidate scans and all collision responses, and implements P24-008 network
decisions. The D3 pump covers every context-dependent family through typed resumable host requests; its
14 fixtures issue 39 ordered commands and cover family mask `0x3FFF` with zero mismatches. All per-type
update rules are imported for P24-009. The full suite is 346 tests and the focused shadow/live traces match.
P24-009 is accepted. Its detached scheduler pump composes the verified phases, carries ordered host work,
supports the full 256-command network ceiling and makes post-effect failure fatal instead of replaying the
tick. CP24-002 passes its complete four-mode server and two-pass client gate. P24-FINAL is next; ABI 24
authority is therefore still disabled.

P24-FINAL is accepted and ABI 24 is closed. Rust now owns the fixed 0–999 update walk, complete extra-update
loop, type-640 delays, common state, trails, liquid transitions, wind, movement/collision, lifetime and network
decisions. All collision presentations and effects, tile cutting/cracked blocks, toy breaking and pressure
switch checks are represented as ordered host commands. `Main.UpdateWorld_Projectiles` enters one resumable
bulk boundary; inactive slots do not cross the ABI, while active slot capture and later-slot refresh preserve
managed mutations made by AI, Damage, Kill and other services. Ordinary `PROJECTILE_LIVE=1` and `RUST_LIVE=1`
now select native authority; default execution remains the preserved C# reference.

The strengthened client gate initially exposed one ordinary aiStyle-1 collision omission: Rust reached the
generic response without advancing the collided position or requesting Kill, and the queued D2 Kill path was
not routed as a first-class scheduler command. The final repair implements the preserved advance-then-Kill
fallback, skips it for correct-slope projectiles, and routes collision Kill, Damage and portal effects through
their explicit commands.

All 354 release tests, the native build and both managed builds pass. The source census is clean and the
atomic update rewrite is a zero-edit fixed point in both private trees. All four 600-tick modes match
`oracle/mybase.txt` byte-for-byte, live arms report 718 authoritative bulk transactions with zero Projectile
mismatches or unsupported Kill paths, and saves are unchanged. Projectile-live measures 76 seconds versus
72 seconds shadow after removing inactive-slot crossings. The strengthened final two-pass client demonstration
exercises ordinary movement/collision as well as lifecycle effects; it reports five Kill calls, six spawns,
120 authoritative client scheduler transactions, identical phases and exact restoration. P25-000, the AI
dispatch census, is next.

### ABI-25 CP150 handoff (historical; 152/210 styles are admitted as of 2026-11-25)

CP150 accepts 150 of 210 AI styles while keeping the exported ABI at 24. The post-146 routes are style 54
(peer separation, return and targeting), style 12 (lava bounce and falling variants), style 8 (lava reflection
and final motion), and style 4 (fade state and child selection). Rust owns their gameplay decisions; managed
code executes only the ordered presentation, audio and spawn services selected by the native continuation.

The normal parallel release suite passes all 389 tests. Tests using the process-global Projectile and tile
stores now take one projectile-then-grid lock order, removing a test-only shared-state race. Rust, server and
client builds pass with zero managed errors; the 210-style census and both lifecycle rewrite fixed points pass.
Default, shadow, Projectile-live and full Rust-live produce four 600-tick traces identical to the baseline
hash `54776527fc73ef349426378432d0de691aa8287a333304927994c4e6eacc2a71`. Live mode completes 718
authoritative scheduler transactions, shadow records 978 Kill calls, all mismatch/unsupported/fatal counts are
zero, all ten save hashes are unchanged and no process survives. Evidence is ignored under
`reports/projectile-abi25/checkpoint-150/`. `P25-AI-002` was the next row at that point.

**Since CP150:** styles 2 and 3 are admitted, taking the dispatcher to **152/210** with 58 remaining, and
`P25-STACK-001` is closed, taking the suite to 434 tests green under the default `cargo test`. The active row
is `P25-AI-005`. ABI 26 remains out of scope until `P25-FINAL` passes.
