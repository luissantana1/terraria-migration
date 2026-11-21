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
