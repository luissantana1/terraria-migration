# Plan 62: mod-readiness audit (PLATFORM_ARCHITECTURE step 0b)

Written 2026-12-03, before any 0b change. Scope: the Rust crate `rust/crates/terraria_rs/src` (~303,000 lines; in scope
NPC ~69,600, projectile ~23,400, player ~67,000, item ~30,000 without its generated table, tile / collision / liquid
~11,500). The rules are PLATFORM_ARCHITECTURE §10 ("Rules the port follows now"). Method: searches per rule, then a
read of each hit. Counts are from the code at `336ad96`.

## Summary

| Rule | State | Work |
|---|---|---|
| 1. No compile-time content counts | ~25 places: 1 count constant, 2 content-sized record arrays, ~20 hand-copied `*.Sets` | small to medium |
| 2. Content data as tables | done where vanilla sets plain fields (item defaults, recipes, drops, shops, mounts, tracks are generated tables) | none found |
| 3. One dispatch point per type-switched behaviour | NPC AI: one dispatcher, already a clean `style => module` switch; projectile AI: three dispatchers with bodies inline; per-type behaviour switches in buffs, equipment, shooting, NPC death, set bonuses, spawn selection | **the bulk of 0b** |
| 4. Named, separate subsystems | holds for what is ported (NPC spawning is its own units; biomes, music, UI, generation are not ported yet) | spawn selection is also a rule 3 item |
| 5. Extension slot on every record | item and mount have one; **player, NPC, projectile do not**; tile entities and the world have no native record yet | medium (layout change, ABI bump each) |
| 6. Changes through ordered commands | holds: native code never holds mutable access to another entity; changes go out as commands | none |
| 7. Names in saves and the network | Rust writes no files; saves and the network are pristine C# (numeric ids), 124 NET_SEND sites | belongs to step 13 (netcode rewrite) and the save port, not 0b |

## Rule 1: compile-time content counts

Count constants and content-sized arrays:

- `player/u2_body_b.rs:62` `BUFF_ID_COUNT: i32 = 401`.
- `player/record.rs:2000` `owned_projectile_counts: [i32; 1136]` (ProjectileID.Count baked into the PlayerRecord layout;
  also `player/u28_buff_ops.rs:634, 655` test arrays). Needs a side table sized from the registry.
- `npc.rs:29` `NPC_BUFF_IMMUNE_WORDS = 16` (NPC.buffImmune as a 512-bit set in the NpcRecord: a 512-buff cap).
- `npc/update/u3_collision.rs:437` `SANDSHARK_IGNORED: [u8; 1024]` (a tile set sized past TileID.Count).
- Not violations: `VOODOO_NPC_WORDS` (NPC slots, §4.4 keeps slot caps), `snapshot.rs SLOTS = 401` (Main.item slots).

Hand-copied `*.Sets` (vanilla sets written as literals in Rust; mods extend these, so they must come from a registry):

| Set | Copies |
|---|---|
| `MountID.Sets.Cart` | `player/mount.rs` (`is_cart_type`), `player/u7_jump.rs:81` (`MOUNT_CART_SET`), `player/u10_grapple.rs` |
| `MountID.Sets.DontDismountWhenCCed` / `DontHoldItems` / `IsRollerSkates` / `CanUseHooks` | `player/mount.rs`, `player/u15_styles.rs`, `player/u33_equip_func_b.rs`, `player/u10_grapple.rs` |
| `ArmorIDs.Wing.Sets.AlwaysAnimated` | `player/mount.rs` (`wing_always_animated`) |
| `ProjectileID.Sets.DismountsPlayersOnHit` | `player/u37_hurt.rs` (877..=879) |
| `NPCID.Sets.CritterThatCanTurnOnPlayers` | `npc/ai_003/util.rs`, `npc/update/u8_contact.rs`, `player/u42_onhit_contact.rs:46` |
| `NPCID.Sets.CountsAsCritter` | `player/u42_onhit_contact.rs` (`COUNTS_AS_CRITTER`) |
| `NPCID.Sets.BoundTownNPCs` | `npc/ai_000.rs:27` |
| `NPCID.Sets.SlimeCanContainItems` | `player/u41_status.rs` |
| `TileID.Sets.ForAdvancedCollision` (sandshark, sand) | `npc/update/u3_collision.rs`, `npc/ai_103.rs`, `player/u12_tiles.rs` |
| other tile sets in `player/u12_tiles.rs` (3), `npc/ai_068.rs`, `npc/update/u8_contact.rs` | one each |
| `Main.tileRope` | `player/u10_grapple.rs` (`tile_rope`) |
| `TileID.Sets.Platforms` | `item/recipe_table.rs` (`PLATFORM_TILES`) |

The projectile module does this right already: its sets (`wall_allows_wind`, `tree_trunk`, `cracked_brick`, ...) are
tables the host pushes at start-up, sized by the managed arrays. The fix for the list above is the same: a set table per
`*.Sets` entry, filled from the registry (vanilla rows first), and one lookup function used by every copy.

Not rule 1: the ~240 `matches!(t, a | b | ...)` with literal ids are mostly pristine's own inline `type == A || ...`
behaviour checks; they belong to rule 3 where they decide per-type behaviour, and stay where they are inside one style.

## Rule 3: dispatch points

Already a single dispatch point:

- NPC AI: `npc.rs:1319` (`npc_ai_admitted`) and `npc.rs:1460` (`dispatch`), 129 styles each, `style => ai_NNN::...`.
  Turning it into a registered table is mechanical (a `static` of function pointers built from the style modules, the
  registry adding modded styles after vanilla's).
- Mounts: `UpdateFrame` / `UpdateEffects` / abilities switch on `_type` (unit 55 files): one function each; becomes a
  per-hook table (`update_effects`, `update_frame`, `use_ability`) as plan 61's mod-readiness section says.

Needs restructuring:

- **Projectile AI**, three dispatchers with the style bodies inline: `projectile.rs:1542` `projectile_ai_pure`,
  `projectile.rs:1606` `projectile_ai_simple_advance_with_context` (a `match (ai_style, phase)` of ~150 style-phase arms,
  plus routing `matches!` at 1604), `projectile.rs:7075` `projectile_ai_context_advance` (an `if ai_style == N` chain of
  10 styles, then another `match (ai_style, phase)`), plus `projectile/ai26_*`. The C# ProjectileBridge also routes by
  style. 0b: one table `style -> (kind, advance fn)`; the inline bodies move into per-style functions unchanged.
- **Per-type behaviour inside player units** (pristine `switch (type)` translated as phase machines): buffs
  (`u25_buffs_a.rs`, `u26_buffs_b.rs`, `u27_buffs_c.rs`, 219-320 arms each), equipment effects (`u32_equip_func_a.rs`,
  `u33_equip_func_b.rs`), armor (`u31_armor.rs:167`), set bonuses (`set_effects.rs:11`, 52 arms), shooting
  (`u18_shoot_b.rs:525`, `u19_shoot_c.rs:692`), item use (`u13_use.rs:977`).
- **Per-type behaviour in NPC units**: NPC buff effects (`npc/update/u2_buffs.rs:212`), death (`npc/update/u7_death.rs:661`,
  35 arms), spawn selection (`npc/update/u11_select_a.rs` .. `u14_select_d.rs`, ~4,100 lines of pristine's spawn chain:
  modded NPCs need a spawn pool).
- **Item**: drop conditions (`item/drop_rules.rs:506`): a closed `Cond` enum evaluated by one `match` (59 arms), so
  already one dispatch point; mods need it as a registry of condition functions.

Order of value for mods (tModLoader's most used hooks first): NPC AI, projectile AI, buffs, item use / shoot,
equipment, spawn pool, death / loot, set bonuses, mounts.

## Rule 5: extension slots

| Record | Slot |
|---|---|
| `ItemRecord` (`item_record.rs:223`) | `ext: u32` |
| `MountRecord` (`player/mount_record.rs`) | `ext: u32` |
| `PlayerRecord` (`player/record.rs`, generated) | missing |
| `NpcRecord` (`npc.rs`) | missing |
| `ProjectileRecord` (`projectile.rs`) | missing |
| tile entities, world | no native record yet (gets the slot when ported) |

Each addition changes a record layout: the generator (player) or the hand mirror (NPC, projectile), the C# struct, the
layout check, and a state version bump.

## Rules 4, 6, 7

- Rule 4: NPC spawning is separate units (spawn flow, spawn tile, selection A-D), called by the update. Biome detection
  (`UpdateBiomes`), music, UI and generation are still managed. Nothing ported inlines one subsystem into another.
- Rule 6: no `&mut` access to another entity's table anywhere in the crate; strikes, spawns, buffs on others and tile
  edits go out as commands.
- Rule 7: no file I/O in Rust. Saves are pristine C#; the network is pristine `NetMessage.SendData` (124 NET_SEND sites).
  Content names in saves and packets come with the save port and the netcode rewrite (§11 step 13).

## Proposed 0b work, in order

1. Rule 5: `ext` on PlayerRecord, NpcRecord, ProjectileRecord (one ABI bump each; gates as usual).
2. Rule 1: a set registry (`*.Sets` tables pushed or generated, sized by the registry) replacing the ~20 hand copies;
   `BUFF_ID_COUNT` from the buff table; `owned_projectile_counts` and the NPC buff-immunity set out of the fixed record
   arrays into registry-sized side storage.
3. Rule 3: NPC AI and mount hooks as registered tables (mechanical); projectile AI to one table with per-style
   functions (the largest change: moving inline bodies); then the per-type player and NPC behaviours, starting with
   buffs and item use, ending with the spawn pool.

Gate for each step, as for every port step: 600-tick arms equal `mybase`, the census with 0 managed / 0 failures, the
world hash unchanged; no behaviour change.

## Progress

### 0b step 1 (2026-12-03): extension slots (rule 5)

- `PlayerRecord`: `tools/gen-player-record.py` appends `ext: u32` as a native-only field (kind `native`, as the item and
  mount generators: no managed field, Pack / Apply leave it alone, the round trip does not compare it;
  `PlayerBridge.FirstDifference` skips it). 1,044 fields, 10,017 bytes; `PLAYER_STATE_VERSION` 43.
- `NpcRecord` (`npc.rs`, mirror `NativeNpcRecord`): `ext` last; 2,490 bytes; `NPC_AI_STATE_VERSION` 2.
- `ProjectileRecord` (`projectile.rs`, mirror `NativeProjectileRecord`): `ext` last; 277 bytes. The generated defaults
  blob `projectile_defaults.bin` regenerated with `tools/projectile-defaults.sh --write`: every record byte-identical to
  the old one plus four zero bytes, the aux block unchanged. (A release library built before the blob was regenerated
  failed native SetDefaults, status -2: rebuild after regenerating.)
- Evidence: cargo test 1,476 passed. 600-tick arms equal `mybase` (`3c845d60b2ea`): default (`run-server-549993`),
  PLAYER_LIVE + UPDATE_ALL (`550078`), NPC_LIVE (`550184`; NPC ai 4,278 / 0 / 0, update 193,582 / 0 / 0),
  PROJECTILE_LIVE (`551192`; 0 MISMATCH, the known 25 harness invariant lines of LOG.md 8202), RUST_LIVE +
  PROJECTILE_LIVE + every item flag (`551527`). 7,000-tick player gate (`550550`): 50/50 phases, 715,472 native, 0
  managed, 0 failures, declined none; world md5 unchanged. Layout lines: player record 10,017, NPC record 2,490.

### 0b step 2 (2026-12-03): content sets (rule 1)

- `tools/gen-content-sets.py` → `src/content_sets.rs`: the `*.Sets` of NPCID, ProjectileID, MountID, TileID (with its
  nested classes), BuffID, ArmorIDs.Wing and AmmoID, plus `Main.tileRope` / `Main.tileBouncy`, as sparse `IdSet`s (the
  item module's type: a default and the ids that differ, binary-searched; nothing sized by a content count); also
  `AmmoID.Sets.SpecificLauncherAmmoProjectileMatches` as a launcher → (ammo, projectile) table. 286 sets; left out: the
  forms that are not literal `CreateBoolSet` / `CreateIntSet` (23, listed with -v), and sets pristine writes at load
  (`TileID.Sets.BlockMergesWithMergeAllBlock`). `--check` fixed point. `by_name` / `NAMES` for the sweep.
- Replaced every hand copy found by the audit and the follow-up search with a lookup (each copy compared with its
  generated set first: all identical): NPCID BirdThatCanPoop, CritterThatCanTurnOnPlayers (3 copies), CountsAsCritter,
  BelongsToInvasionOldOnesArmy, Skeletons, BoundTownNPCs, SlimeCanContainItems; MountID Cart (3 copies), CanUseHooks,
  DontDismountWhenCCed, DontHoldItems, DoesNotOverrideWings; ArmorIDs.Wing AlwaysAnimated; ProjectileID
  DismountsPlayersOnHit; TileID CrackedBricks, IceSkateSlippery, TouchDamageDestroyTile, Conversion Sand / Sandstone /
  HardenedSand (2 copies), ForAdvancedCollision.ForSandshark (its byte table is now built from the set over every
  `ushort` tile type); AmmoID IsArrow, IsBullet, IsSpecialist, SpecificLauncherAmmoProjectileMatches; Main.tileRope,
  Main.tileBouncy. `BUFF_ID_COUNT` is gone (the buffImmune clear zeroes the record's whole bit set).
- Kept, with the reason: `item/recipe_table.rs` `PLATFORM_TILES` (generated from TileID.Sets.Platforms by the recipe
  generator, not a hand copy). The record arrays sized by vanilla counts (`owned_projectile_counts[1136]`, the player's
  and the NPC's buff-immunity bits, `npcTypeNoAggro`): they stay vanilla-sized and hold vanilla ids; modded ids get
  their slots in the per-mod side storage the extension slot (step 1) indexes, which the loader adds at step 14.
- `CONTENT_SETS_SWEEP=1` (`ContentSetsSweep.cs`): every generated set against the managed array of the same name, id by
  id, and the launcher dictionary pair by pair.
- Evidence: cargo test 1,477 passed. `CONTENT_SETS_SWEEP` (`run-server-566910`): 286 sets, 230,411 values (the launcher
  dictionary included), 0 mismatches; before the at-load rule it flagged `BlockMergesWithMergeAllBlock` (177 values),
  which the generator now leaves out. 600-tick arms equal `mybase`: default (`562911`), PLAYER_LIVE + UPDATE_ALL
  (`567019`), RUST_LIVE + PROJECTILE_LIVE + every item flag (`567135`; NPC 4,278 / 193,582 native, 0 managed / failures,
  the 25 harness invariant lines); NPC_LIVE (`563088`) differs only in the `rng=` column from tick 497 (the known flake:
  the file without that column equals `mybase` without it). 7,000-tick player gate (`567307`): 50/50 phases, 715,472
  native, 0 managed, 0 failures, declined none; item 2,882,431 / 0 / 0; world md5 unchanged.

### 0b step 3, part 1 (2026-12-03): NPC AI and mount dispatch (rule 3)

- NPC AI (`npc.rs`): the two 128-arm switches (`npc_ai_admitted`, `dispatch`) are one registry of `NpcAiStyleEntry
  { style, admitted, advance }`, indexed by style, vanilla's 128 rows registered first (`VANILLA_NPC_AI_STYLES`, each
  style module's own `ADMITTED` and `advance`). `register_npc_ai_style` adds or replaces a style (the loader, step 14);
  the self-test style -1 stays outside. Dispatch: the registered step, or not admitted.
- Mounts (`player/mount.rs`): `MountHooks { update_frame, update_effects, use_ability }` registered per mount type
  (`register_mount_hooks`). A registered hook runs instead of that type's case of vanilla's `switch (_type)` (UpdateFrame's
  type switch, UpdateEffects' switch, UseAbility's switch); a type without one runs vanilla's case. Vanilla's cases stay
  in their switches rather than being split into one function each: a mod reaches every type either way (add a type,
  or replace a vanilla one), and the vanilla code is unchanged.
- Tests: the registry holds the 128 vanilla styles with their admissions; a registered style is dispatched and a second
  registration replaces it; a registered mount hook replaces the type's vanilla case (1,479 passed).
- Evidence: 600-tick arms equal `mybase` (`3c845d60b2ea`): default (`run-server-571510`), NPC_LIVE (`571602`; ai 4,278,
  update 193,582 native, 0 managed / failures), PLAYER_LIVE + UPDATE_ALL (`571707`), RUST_LIVE + PROJECTILE_LIVE + every
  item flag (`571831`; the 25 harness invariant lines). 7,000-tick player gate (`572040`): 50/50 phases, 715,473 native,
  0 managed, 0 failures, declined none; item 2,886,085 / 0 / 0; world md5 unchanged.
- Next (part 2): projectile AI to one table (the three dispatchers `projectile_ai_pure`, `..._simple_advance_with_context`,
  `..._context_advance` with their style bodies inline, plus the C# routing by style).

### 0b step 3, part 2 (2026-12-03): projectile AI (rule 3)

- One registry of `ProjectileAiStyleEntry { style, route, pure, simple, context, context_raw }` (`projectile.rs`), vanilla's
  210 rows first (`VANILLA_PROJECTILE_AI_STYLES`), `register_projectile_ai_style` adds or replaces one. The three pumps read
  it: `projectile_ai_pure`, `projectile_ai_simple_advance_with_context` and `projectile_ai_context_advance` keep their
  preambles (validation, the host answer, the context pump's player extension and its redirect of styles 51/55/... to the
  simple pump) and then call the style's registered step.
- The steps are the pumps' former code, text-for-text, by a one-off transformation (parser checked by rebuilding both
  match bodies exactly): the simple pump's inline `match (ai_style, phase)` arms → 72 `simple_ai_style_N` (each its own
  `loop { match phase }` with the pump's default `Err(-4)`; multi-style terminal arms split per style, arm order kept);
  the context pump's 40 inline styles → `context_ai_style_N` the same way, its 96 `if ai_style == N { return .. }` calls →
  `context_ai_style_N` adapters, style 1 (which reads the host answer before the pump parses it) → `context_raw_ai_style_1`;
  `projectile_ai_pure`'s 7 arms → `pure_ai_style_N`.
- The route (which pump runs a style) moved from the C# `SchedulerAiRoute` if-chain to the registry: C# now reads
  `trs_projectile_ai_route(style)` once per style (0 without the native library). The table was evaluated from the C#
  function's own text and checked equal to it for every style 0..1023 before the C# chain was removed (814 managed, 138
  context, 63 simple, 7 pure, 145 and 192 their own pumps).
- Evidence: cargo test 1,480 passed (a new test: 210 vanilla rows, the known routes, every routed style has its step, a
  registered pure style runs and a second registration replaces it). 600-tick arms equal `mybase` with 0 MISMATCH:
  default (`run-server-582322`), PROJECTILE_LIVE (`582482`), PROJECTILE_SHADOW (native and managed side by side,
  `582776`), RUST_LIVE + PROJECTILE_LIVE + every item flag (`582953`); the 25 harness invariant lines and
  `killUnsupported=9` as recorded in LOG.md. `PROJECTILE_AI_CENSUS` in a live arm (`586175`): 1,129 types spawned, 208
  styles, 22,653 native AI calls, 0 managed, the same 7 styles without a call as in every earlier census (22,653 is one of
  the run-to-run values seen before). 7,000-tick player gate (`583393`): 50/50 phases, 715,472 native, 0 managed, 0
  failures; world md5 unchanged.

### 0b step 3, part 3 (2026-12-03): per-type player and NPC behaviours (rule 3)

- One shared registry type, `crate::hooks` (`src/hooks.rs`): `TypeHooks<H>` keyed by content type (register replaces
  and returns the old hook, `unregister`, `get`) and `HookList<H>` for hooks not keyed by one type. While a table is
  empty, `get` reads one atomic and takes no lock, so vanilla runs pay nothing. The mount hooks of part 1 moved onto it.
- Player (`player/hooks.rs`): every hook is a resumable step function of the same shape as a ported segment
  (`PlayerStepHook`). The dispatch point calls it at `HOOK_PHASE` (9000; it may resume at phases up to 9999, which no
  vanilla segment uses), and it yields through `hook_yield` or ends with `hook_done`. The key it was found by is kept in
  `locals[HOOK_KEY]` (31), so a hook that changes its own type is still found when it resumes.
  - `BUFF_HOOKS` (by buff type): `UpdateBuffs` segment A, after `buffTime[j]--`. The hook replaces the type's branch,
    then the loop goes on with `j++` (`buffs::enter_hook`, `buffs_chain`).
  - `EQUIP_HOOKS` (by item type): replaces all of `ApplyEquipFunctional` for that item (`equip_chain`).
  - `SHOOT_HOOKS` (by item type): replaces all of `ItemCheck_Shoot` for that item (`shoot_chain`).
  - `ARMOR_SET_HOOKS` (a list of `{head, body, legs, effect}`; 0 means that part is not needed): tried before vanilla's
    `GetCompleteSet`. The effect replaces the set bonus, and the `Always_*` part still runs (`u34_sets`).
- NPC (`npc/hooks.rs`):
  - `NPC_BUFF_HOOKS`: `UpdateNPC_BuffSetFlags`, after the time is lowered. Replaces the type's flag case; it may return
    one command, after which the next slot runs.
  - `NPC_DEATH_HOOKS`: `DoDeathEvents`' `switch (type)`. Replaces the case; one command, then the boss block runs.
  - `NPC_SPAWN_POOL`: weighted entries, as in tModLoader's `ChooseSpawn`. Vanilla's chain has weight 1. A registered
    entry that wins the roll spawns through `spawn_natural` instead of the chain (`select_chain`, phase 9000, then
    DONE). With no entry of positive weight there is no draw, so vanilla's random stream does not change.
- Tests (1,492 passed): registry basics; each dispatch point with a registered hook (buff, equip, shoot, armor set,
  NPC buff, NPC death, spawn pool). Tests that register use content types no other test uses, because the tables are
  process-wide.
- Evidence: the 600-tick arms equal `mybase` (`3c845d60b2ea`):
  - default (`run-server-591079`);
  - PLAYER_LIVE + UPDATE_ALL (`591213`);
  - NPC_LIVE (`591347`; ai 4,278 native, update 193,582 native, 0 managed, 0 failures);
  - PROJECTILE_LIVE (`591494`);
  - RUST_LIVE + every item flag (`591649`).
- 7,000-tick player gate (`591921`): 50/50 phases, 715,473 native calls, 0 managed, 0 failures, nothing declined.
  Item: 2,882,819 native, 0 managed, 0 failures. The world md5 is unchanged.
- Left for the loader (step 14):
  - Modded buff types need rows in the pushed buff table: `buff_info` is read before the hook point (the
    `TimeLeftDoesNotDecrease` test).

### 0b step 3, part 4 (2026-12-03): item use, armor pieces, drop conditions (rule 3)

- `USE_HOOKS` (`player::hooks`, by `sItem.type`): `ItemCheck` (entry 209) at the use effects (`IC_EFFECTS`). The hook
  replaces the whole block: hair dye, heal, buff, the 678 potion and the per-type uses from mirrors to the gender
  potion. Vanilla's tail then runs (`IC_LAST_VIS`: last-visualized item, wand, consumption).
  - `ItemCheck` keeps its working state in `scratch` / `extra[0..4]` / `scratch_f`. `save_frame` / `restore_frame`
    copy these to `locals[0..12]` / `locals_f[0..8]` and back, so the hook may use `scratch` freely.
- `ARMOR_PIECE_HOOKS` (by `armorPiece.type`): `GrantArmorBenefits` (entry 496), after the info and mechanical
  refresh.
  - The unconditional lines (defense, `lifeRegen`, shield) still run; they are now one helper, `unconditional`.
  - The hook replaces the type's own statements (flower boots, the 25-case switch, the `if` groups, 5100), then
    DONE.
- Drop conditions (`item/drop_rules.rs`): `Cond::Custom(id)`.
  - `register_drop_condition(fn(&DropContext, &mut UnifiedRandom) -> Result<bool, DropError>)` returns the `Cond` to
    put in rules.
  - An unregistered id is `DropError::UnknownCondition`, which the host sees as `FAULT_BAD_RULE`.
- Tests (1,495 passed):
  - a use hook replaces the heal and the tail still runs;
  - an armor piece hook runs after the defense lines;
  - a registered condition is evaluated, and an unknown id is an error.
- Evidence: the 600-tick runs equal `mybase` (`3c845d60b2ea`):
  - default (`run-server-596843`);
  - PLAYER_LIVE + UPDATE_ALL (`596946`);
  - NPC_LIVE (`597051`; ai 4,278, update 193,582 native, 0 managed / failures);
  - PROJECTILE_LIVE (`597193`);
  - RUST_LIVE + every item flag (`597322`).
- 7,000-tick player gate (`597503`): 50/50 phases, 715,473 native, 0 managed, 0 failures, nothing declined. Item:
  2,882,620 native, 0 managed, 0 failures. The world md5 is unchanged.
- With this, every dispatch point the rule 3 audit listed has a registry or a hook.
