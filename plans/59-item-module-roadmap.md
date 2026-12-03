# Item and Recipe module: roadmap (module 7 of PORT_PLAN §5)

Started 2026-12-01 after the Player module's ABI 35 gate (D1-D4). Template: `plans/58-player-module-roadmap.md`. Tier B
(PORT_PLAN §5: "Inventory and crafting. Sweeps plus play-testing").

**Quiet mode (2026-12-01).** The user is play-testing the Player module on this machine. Until the main session lifts
it, no oracle run, no server or host build, no rewriter apply, no game launch. Work in this module is Rust-only and
test-only (`cargo test`), and each commit is marked "live checks pending (quiet mode)". The list of deferred live checks
is at the end of this file ("Pending live checks").

## Status

| Step | State | Evidence |
|---|---|---|
| 1. This roadmap | done (this commit) | docs only |
| 2. Item defaults table from pristine `SetDefaults` | done (this commit, I36-001, I36-003 partly; quiet mode) | `tools/gen-item-defaults.py --check` current; `item/defaults_table.rs` generated; `item/defaults.rs` interpreter; 7 item tests; cargo test 1166 passed |
| 3. Prefixes, value/rarity, stack/merge (I36-005) | done (`item/prefix.rs`, `item/value.rs`, `item/stacking.rs`) | see the step 3 and step 4 sections |
| 4. Recipe table and availability | done: table (5a, 5b), reverse recipes and quick lookups (5c-1), availability (5c-2), shimmer (5c-3) | `tools/gen-recipes.py`; `item/recipe_table.rs`; `item/recipe*.rs` |
| 5. Drop-rule database as data | ABI 40 part 1 done (model, generator, native resolver, tests); part 2a done (commit 6d9b758); part 2b done (dea0025, 6eaf64f); part 2c: prefix roll (27513ca) and variant removal exclusions (bd65e64) committed, tenth-anniversary test (db18cf7); sweep 0/27432 mismatches after the comparison fix (d1f5ab7; 600 ticks, log reports/run-server-425057.log); gate G1-G6 pass (below); ABI 40 closed; ReportDroprates is a presentation exception for step 1 | D7 approved 2026-12-01 |
| 6. Native entries, Rust side, not routed | ABIs 36-41 Rust side done (quiet mode); the integration is pending (C#), see "Rust side: status and integration checklist" | no C# hook until quiet mode lifts |

## Size

Measured 2026-12-01 with a brace-matching scan of the one-tab-deep members (the same method as plan 58), on the
pristine tree (`terraria-reference/decompiled-pristine/Terraria`, read only). Each member is counted once.

**`Item.cs`: 49,971 lines**, 112 members in 49,420 lines; 551 lines are fields, static tables and blank lines.

| Bucket | Lines | Pristine ranges | Kind |
|---|---|---|---|
| `SetDefaults1` .. `SetDefaults5` (the five type switches, 5,112 `case` labels) | 46,335 | 1388-12930, 12932-21379, 21381-27650, 27660-35443, 35463-47752 | data (see below) |
| Defaults dispatcher and helpers: `SetDefaults` 264, `netDefaults` 157, `ResetStats` 108, `SetFoodDefaults` 363, about 40 `DefaultTo*` helpers, `SetShopValues`, `SetWeaponValues`, `MakeUsableWithChlorophyteExtractinator` | ~1,312 | 47647-48662 (helpers), 48673-48936 (dispatcher), 48954-49061 (`ResetStats`), 1212-1368 (`netDefaults`) | code: one dispatch point per helper |
| Prefixes, rarity and popup colour: `Prefix` 115, `TryGetPrefixStatMultipliersForItem` 372, `GetRollablePrefixes` 37, `RollAPrefix`, `CanRollPrefix`, `BestPrefixValue`, `GetPopupRarityColor` 56 | 982 | 505-619, 653-708, 710-1081, 1083-1158 | code, pure except colour (presentation) |
| Stacking, merging, ammo, equip: `TryAddStack` 30, `CanPassivelyStackInWorld` 21, `CanStack`, `IsConsideredSameItemAsType` 84, `FitsAmmoSlot`, `CanFillEmptyAmmoSlot`, `CanBeEquipped` 16, `GetFlexibleTileWand` 36 | 369 | 1160-1175, 47852-47935, 49554-49605, 49517-49552 and others | code, pure |
| Spawning and caches: `NewItem` 119, `DropCache` 21, `MechSpawn` 31, `PickAnItemSlotToSpawnItemOn` 62, caches | 272 | 457-477, 49666-49784 | code, services (world item spawn) |
| Serialize, net state, refresh, store, purchase: `Serialize`, `DeserializeFrom`, `IsNetStateDifferent`, `GetStoreValue`, `OnPurchase`, `Refresh`, `RebuildTooltip` callers | 94 | 49868-49970 | code and netcode (stays managed for netcode) |
| Presentation: `GetAlpha` 173, `GetColor` 40, `GetPhaseColor(Direct)` 116, `GetDrawHitbox` 38, `GetHoverName` 9 | ~380 | 49063-49353, 49355-49394, 49607-49644, 439-447 | presentation, managed |
| Other members | 56 | | |

**`Recipe.cs`: 16,846 lines**, 79 members in 16,650 lines.

| Bucket | Lines | Pristine ranges | Kind |
|---|---|---|---|
| `SetupRecipes` (2,764 `AddRecipe()` blocks, 6,544 `SetDefaults` calls, 627 `SetIngredients`, 608 `SetCraftingStation`, 297 `RequireGroup`) | 14,557 | 604-15160 | data |
| Furniture set helpers (`AddLesionFurniture` ... `AddFallenStarFurniture`, fourteen methods) | ~1,327 | 15 members, same form as `SetupRecipes` | data |
| Availability and crafting: `UpdateRecipeList`, `UpdateWhichItemsAreCrafted`, `UpdateWhichItemsAreMaterials`, `HowManyTimesCanRecipeBeCrafted`, `CollectItemsFromChests`, `PlayerMeetsEnvironmentConditions`, `GetIngredientCraftingDiscount`, `TryRefocusingRecipe`, quick lookups | ~430 | | code, pure over the inventory |
| Groups, reverse recipes, shimmer results, tile inheritance: `SetupRecipeGroups` 37, `CreateReversePlatformRecipes` 23, `CreateReverseWallRecipes` 23, `AddCustomShimmerResult` 12, `SetupTileInheritance` 13 | ~140 | | data and code |
| Text and UI: `ToString` 24, `ProcessGroupsForText` 18, `CollectGuideRecipes` | ~70 | | presentation, managed |

**Related files.** `WorldItem.cs` 1,897 lines (1,754 in members) is the world item (`WorldItem : Entity`): `UpdateItem` 116,
`MoveInWorld` 302, `UpdateShimmer` 92, `GetShimmered` 164, `FindOwner` 89, `GetPickedUpByMonsters_Money` 90, `DespawnIfMeetingConditions`
41, `VoodooDollLavaDeath` 56, `TryCombiningIntoNearbyItems` 30, `ApplySpawnOwnership` 33 (physics and ownership: simulation);
`UpdateItem_VisualEffects` 461 (dust, sound, presentation: managed). `ItemDropRules/` 4,464 lines (`ItemDropDatabase` 1,209).
`Chest.cs` 3,675 (chest contents, `SetupShop` switch). `GameContent/Items/` 856 (`ItemVariants`, `ItemVariant`, conditions).
`ID/ItemID.cs` 14,721 (6,196 item IDs, `ItemID.Sets`). The Player module's loot CALLs: `OpenFishingCrate` 1,285,
`OpenBossBag` 702 (`Player.cs` 7206 and 8052), and `DropItems` (CALL 752) and the `GetItem` inventory-58 write (CALL 761).

**Data versus simulation versus presentation (the split this module follows).**

- Data (tables, port as data, §10 rule 2): the 5,112 defaults cases, the 2,764 recipes and 14 furniture helpers, the
  drop rules, the variant table, the set of `ItemID.Sets`. About 62,000 lines, most of the module by size.
- Simulation (ported as native code): prefix rolls and multipliers, value and rarity, stacking and merging, ammo rules,
  recipe availability, world item physics and ownership, loot-bag and crate rolls, buy/sell arithmetic.
- Presentation and services (managed, §10 "UI, drawing, audio"): tooltips, `RebuildTooltip`, colours, dust and sounds,
  `UpdateItem_VisualEffects`, `Chest` and shop UI, `ItemSlot`, `Main.DrawInventory`, `GameShaders` dye registry lookups
  (read as a service until the registry exists), netcode sends (plan 58 decision 2).

### Step 2 status (2026-12-01, quiet mode)

- Generator: `tools/gen-item-defaults.py` (pristine source only, no oracle). It parses `SetDefaults1..5` with their nested
  `switch`/`if` blocks into an op tree: `Set` (literal field assignments), `Helper` (literal-argument `DefaultTo*` and
  `SetWeaponValues`/`SetShopValues`/`SetFoodDefaults` calls), `Switch`, `If` (`type == N` and `type >= A && type <= B`),
  `Return`, and `Raw` (text kept, refused by the strict interpreter).
- Counts: 25,812 Set ops, 540 Helper ops, 4,156 Raw statements, 90 switches, 76 expressible ifs, 38 raw ifs, 1,370 returns.
  Raw breakdown: 1,603 `sellPrice`/`buyPrice` values, 624 `ItemRarityColor.*`, 590 `SoundID.*`, 884 `DefaultToPlaceableTile`
  with non-literal (tile/ammo ID) arguments, 762 `SetShopValues` with a computed rarity or price, 18 `Variant` checks, and
  about 1,300 other expressions (`AmmoID.*`, `Color`, `shadowOrbPrice`, `this.type = type`).
- Next for the table (step 2b): resolve enum and ID constants (`ItemRarityColor`, `SoundID`, `AmmoID`, `TileID`) from
  pristine as literals, and port `sellPrice`/`buyPrice` as native `Expr` ops. Until then strict runs refuse those types.
- Interpreter: `item::defaults` picks the one `SetDefaultsN` by id range (as pristine does), refuses food types
  (`ItemID.Sets.IsFood` is not in the table yet), and refuses Raw/Helper ops in strict mode. Tests check the literal fields
  of types 1, 2 and 1367 against pristine.
- Not done in step 2: the post-steps of `SetDefaults` (dye from `GameShaders`, bait rarity, `projHook` use time, drill
  scaling, food hold style, the 1803-1807 recursion, `RebuildTooltip`, deprecated types), `ResetStats`, and I36-002
  (the `ItemRecord` extension slot, pending, quiet mode).

### I36-005 status (2026-12-01, quiet mode)

- Done in `item/stacking.rs`, pure over explicit inputs: `IsAir`, `PaintOrCoating`, `IsConsideredSameItemAsType` (every
  group of pristine's switch), `CanStack`, `Utils.Clamp`, `TryAddStack` (the air slot takes `SetDefaults`' max stack as
  an input), `OnlyNeedOneInInventory`, `CanBeEquipped`, `CanPassivelyStackInWorld`. 9 tests.
- Not done: the prefix family. `CanRollPrefix`, `GetRollablePrefixes`, `RollAPrefix`, `BestPrefixValue` read the
  `PrefixLegacy.ItemSets` membership flags and `PrefixLegacy.Prefixes` arrays (pristine `PrefixLegacy.cs`, not yet
  extracted), so they need a generated set table first. `Prefix` and `TryGetPrefixStatMultipliersForItem` (372 lines) need
  the stat multipliers as data. Value and rarity (`sellPrice`/`buyPrice`) are the other half of I36-005; they feed step 2b.

### Step 2b status (2026-12-01, quiet mode)

- Generator v2 (`tools/gen-item-defaults.py`): typed expressions (C# int and float arithmetic, comparisons, `&&`/`||`/`!`,
  casts, `.ToInt()`), record fields, `type`, locals, `ItemID`/`TileID`/`AmmoID`/`ProjectileID`/`ItemRarityColor` constants
  (8,168 names from pristine), the readonly price fields (`shadowOrbPrice`, ...), `sellPrice`/`buyPrice`, compound
  assignment and `++`, chained assignment, `UseSound = SoundID.X` kept by name, and inlining of Item's helper methods
  (`DefaultToPlaceableTile`, `SetShopValues`, `SetWeaponValues`, ...) with defaults, named arguments and overloads.
- Raw statements: 4,156 -> 92. Remaining: 50 `SetDefaultsN(N)` calls with a non-`type` argument (need a nested
  `SetDefaults`), about 30 `ItemVariants` checks (D8, the user decides), 10 `Color` assignments and 4 `Main.player[...]`
  colours (presentation), `Main.infectedSeed`, one `goto case`.
- Interpreter (`item/defaults.rs`): `Val` (I, F, B), `Expr` with C# int rules (wrapping, truncating division,
  DivideByZero), `Set` with the assignment conversion, `Sound`/`SoundNone` as outputs, strict and literal runs.
- Coverage (measured by `strict_coverage_over_all_item_types`, types 1..=6195): strict accepts 5,443; refuses 752 with
  Raw. Food is not known to the table, so food types are counted as accepted here; the true count is lower by the number
  of food types, which is measured when `ItemID.Sets.IsFood` is ported.
- Tests: 17 item tests pass (stacking 9, defaults 8) plus the coverage measurement.
- Not done: the SetDefaults post-steps, `ResetStats`, the food branch (step 2, next).

### Step 2 (post-steps, ResetStats, food) status (2026-12-01, quiet mode)

- The generator now emits the whole `SetDefaults(int Type, ItemVariant variant)` body as `ITEM_DEFAULTS_TOP`: the
  `ResetStats` body inlined, the id-range dispatch (`SubCall` into the five `SetDefaultsN` tables, which end at their own
  `return;`), the food branch (`ItemID.Sets.IsFood`, `SetFoodDefaults` inlined), the post-steps, `TurnToAir` and the
  1803-1807 recursion (`Recurse`, depth limit 4).
- `item/id_sets.rs` (generated): the 103 `ItemID.Sets` bool and int sets that have literal members, as default plus
  sorted entries with binary-search lookup (no content-count sizing), and `VARIANT_TYPES`, the 25 ids that
  `ItemVariants` registers. One set (`KillsToBanner`) is skipped: its default is the constant `DefaultKillsForBannerNeeded`.
- Environment inputs (`DefaultsEnv`): the item count (`ItemID.Count`), `Main.projHook[id]`, and the two `GameShaders` dye
  lookups. Tests use a fixed environment (count 6196, no hooks, no dye); the engine supplies the real one later.
- Variants (D8, user decision): `Variant` checks and the variant prelude are not evaluated. A type with no `AddVariant`
  has no variant, so they are exact for it; a variant-eligible type is refused (`DefaultsError::Variant`).
- Locals: `float num`, `int`, `double`, `bool` declarations and their mutation are slots in the run (`SetLocal`,
  `Expr::Local`), converted to the declared type on store. `goto case N` resolves in its switch; `c ? a : b` is an
  expression; `(double)` arithmetic is f64 (`Val::D`), so `(int)((double)x * 0.6)` truncates a double product.
- Presentation and reference resets (`color = default`, `BestiaryNotes = null`, `shopCustomPrice = null`) are no-op
  `ClearRef` ops: the record holds neither. `RebuildTooltip()` is a `Presentation` no-op.
- Coverage (`strict_coverage_over_all_item_types`, types 1..=6195, food included): strict accepts 6,151; 25 variant-eligible
  refused; 19 refused as Raw: 18 presentation colours (`color = new Color(...)`, `color = Main.player[...]`, documented
  Raw) and 1 `Main.infectedSeed` (a world flag, not yet an input).
- Tests: 21 item tests pass, including food (1919), the 1803 recursion (leaves type 1533), the `ResetStats` baseline and a
  post-step (2015). Full suite: 1180 passed.
- Not done: the `KillsToBanner` default constant; Item's other `SetDefaults` callers (the record's `type` change).

### Step 3 status (prefixes, 2026-12-01, quiet mode)

- `item/prefix_table.rs` (generated from pristine `GameContent/Prefixes/PrefixLegacy.cs` and `ID/PrefixID.cs`): the 7
  `PrefixLegacy.ItemSets` groups and the `PrefixID` reduced-chance set as sorted entries (no content-count sizing), the 8
  `PrefixLegacy.Prefixes` lists, and the 78 rows of `TryGetPrefixStatMultipliersForItem`'s switch (defaults applied, the
  case's assignments in order).
- `item/prefix.rs`: `rollable_prefixes` (the group order of `GetRollablePrefixes`), `is_a_prefixable_accessory`,
  `can_have_prefixes`, `can_roll_prefix`, `roll_a_prefix` (one `Next(length)` draw), `try_get_prefix_stat_multipliers`
  (the switch rows, then the value product in pristine's f32 order, the four tier factors, and the `Math.Round` refusals
  with ties-to-even), `best_prefix_value`, and `prefix_item` (`Item.Prefix(want, out top)`) over an `ItemRecord`, with the
  RNG passed in (the caller picks `WorldGen.genRand` or `Main.rand`).
- Tests: 27 item tests pass (prefix: group order, list literals, membership, the row checks, the full prefix application
  with rounding, the roll draw). Full suite: 1186 passed.
- Not done: the `-1`/`-2` best-value path is ported but only the `want == 5` path is tested; `Item.Prefix(int)` with
  `prefixWeWant == -3` (the no-op) is covered.

### Step 4 status (value and rarity, 2026-12-01, quiet mode)

- `item/value.rs`: `buy_price` and `sell_price` (the table's `CallFn`s now call them), `store_value` (`GetStoreValue`; the
  nullable `shopCustomPrice` is an input), and `prefix_rarity` (the rarity step of `Item.Prefix` and its clamp; `prefix_item`
  uses it). The rarity and value tests pin the float-versus-double comparisons (`1.05f` and `0.8f` are not on the double
  literals, so pristine takes the lower step).
- Not ported: `GetPopupRarityColor`, `GetPhaseColor` (presentation, managed); `FindDecraftAmount` (needs the recipe list,
  step 5); `OnPurchase` clears `shopCustomPrice`, a field the record does not hold (the caller's state).
- Tests: 1189 passed in the full suite.

### Step 5 design notes (recipes, 2026-12-01, not started in code)

Measured in pristine `Recipe.cs` (read only):

- The builder: `currentRecipe` (static) gets `createItem.SetDefaults(id)` + `.stack`, `requiredItem[i].SetDefaults(id)` +
  `.stack`, `requiredTile = N` (or `SetCraftingStation(N)`), `RequireGroup(RecipeGroups.X)` (appends the group's
  `RegisteredId` to `acceptedGroups`), `SetIngredients(id, stack, ...)` (pairs; a single id means stack 1), boolean flags
  (`needWater`, `needHoney`, `needLava`, `needGraveyardBiome`, `needSnowBiome`, `needTorchGodsFavor`, `needMechdusa`,
  `notDecraftable`, `crimson`, `corruption`), and `AddCustomShimmerResult(type, stack)`. `AddRecipe()` appends
  (`alchemy` if `requiredTile == 13`; `TileUsedInRecipes[tile] = true`).
- Counts in `SetupRecipes` (604-15160): 2,475 `AddRecipe()`, 2,455 `createItem.SetDefaults`, 3,738 `requiredItem[i].SetDefaults`,
  1,820 `requiredTile =`, 627 `SetIngredients`, 608 `SetCraftingStation`, 297 `RequireGroup`, 22 `AddCritterStatueRecipe`,
  about 30 furniture helper calls, and 7 loops over id ranges (`for (int i = 3665; i <= 3704; i++)` and similar, one over a
  local array `array.GetLength(0)`, one `foreach` over groups). `SetupRecipeGroups` (497-535) registers 34 groups in order;
  `RegisteredId` is the registration index, which the table must keep.
- `SetupRecipes` ends with the post-processing methods (`CreateReverseWallRecipes`, `CreateReversePlatformRecipes`,
  `CreateRequiredItemQuickLookups`, `UpdateWhichItemsAreMaterials`, `UpdateWhichItemsAreCrafted`,
  `UpdateInheritedTilesUsedInRecipes`, `UpdateMaterialFieldForAllRecipes`, `SetupTileInheritance`,
  `ShimmerTransforms.UpdateRecipeSets`). Reverse recipes are added rows, so they belong in the generated table too.
- Generator plan (`tools/gen-recipes.py`): a Python simulator of the builder API over the parsed statements (locals as
  Python values, the `for` loops over literal ranges, helper methods inlined with bound parameters, the post-processing
  methods simulated the same way). Any statement the simulator does not know is an error, not a Raw row: recipes are
  either exact or not generated. The output: `item/recipe_table.rs` (`RECIPES: &[RecipeRow]` with result, ingredients,
  groups as group ids, station, flags, shimmer results), plus the group names and ids.
- Items in a row are `(type, stack)`; the full `Item` is `SetDefaults(type)` through the defaults table, so no item state is
  copied into the table.
- Availability (`UpdateRecipeList`, `HowManyTimesCanRecipeBeCrafted`, `CollectItemsFromChests`,
  `PlayerMeetsEnvironmentConditions`, `FindDecraftAmount` which needs `ShimmerTransforms`): pure functions over explicit
  inventory counts and environment flags, after the table.
- Pending: `SetupTileInheritance` (called first by `SetupRecipes`), and the `ShimmerTransforms` registry that
  `FindDecraftAmount` reads.
- Shapes found after the first notes, that the simulator must add: (1) a local two-dimensional literal array
  (`int[,] array = { {a, b}, ... }`, iterated by `for (int j = 0; j < array.GetLength(0); j++)` with `array[j, 0]`);
  (2) `ItemID.Sets.TextureCopyLoad[i]` as an argument (an `ItemID.Sets` int lookup, which `id_sets` may already
  emit: check before writing a second table); (3) `AddRecipe()` inside loop bodies (rows are appended in loop order);
  (4) a loop over `n` in `0..8` that uses `2178 + n` and `1994 + n` (arithmetic on the loop variable, the same
  evaluator as the defaults generator); (5) `foreach (RecipeGroup value in RecipeGroup.recipeGroups.Values)` at the
  end, which only sorts (no rows, so the simulator can skip it with a named no-op, not silently).
- The simulator should reuse the expression parser of `tools/gen-item-defaults.py` (load it with importlib from its
  path; both are in `tools/`), so the two generators cannot disagree on C# arithmetic.
- Commit plan: (a) `gen-recipes.py` with the simulator and `--check`, failing on any unknown statement, with the
  remaining unknown count printed; (b) `recipe_table.rs` once (a) runs with zero unknowns, with tests against
  `Recipe.cs` lines (first recipe: createItem 8 x3, requiredItem 23 x1 and 9 with the Wood group); (c) availability and
  `FindDecraftAmount`.

### Step 5 status (recipes, 2026-12-01, quiet mode)

- 5a `tools/gen-recipes.py`: simulates `SetupRecipeGroups`, `SetupRecipes` (the seven loops, `AddRecipe` in loop bodies,
  the furniture helpers and `AddCritterStatueRecipe` inlined with bound parameters, `SetupTileInheritance`) over pristine
  `Recipe.cs`, with the expression parser of `gen-item-defaults.py` loaded by importlib. Unknown statements are errors:
  0 unknown over 19,085 statements. `--check` is a fixed point.
- 5b `item/recipe_table.rs` (generated): 34 groups (the registration index is `RegisteredId`), 3,292 `AddRecipe` rows in
  pristine order, 9 tile-inheritance pairs, 37 tiles used, `TileID.Sets.Platforms`. Row count check by hand: 2,475 static
  `AddRecipe` lines, +130 loop iterations, +266 one-off helper rows, +399 for the standard furniture helper (19 rows x 21
  calls), +22 critter statues = 3,292. No row has an air result or an air ingredient.
- Deviation from the design notes: the reverse recipes (`CreateReverseWallRecipes`, `CreateReversePlatformRecipes`) are not
  in the table. They read `createTile`/`createWall` of the items, which only the Rust interpreter computes, so they are
  added at run time by `item::recipe` (step 5c), in pristine's order. The derived sets (`UpdateWhichItemsAre*`, quick
  lookups, `ShimmerTransforms.RecipeSets`) are step 5c too.
- Tests (`item/recipe.rs`): counts, registry order, the first recipe, the Wood and Fruit groups, the loop rows (3665..3704
  and the 2D literal), the critter placeholder, the furniture override station, shimmer and flags, row well-formedness,
  platform tiles and inheritance, and every row item under `SetDefaults` (28 item types refused by the strict interpreter:
  the variant-eligible ids (D8) and the Raw colour statements; pinned).
- 5c, part 1 (`item/recipe.rs`, run time): the reverse recipes (239 rows: `CreateReverseWallRecipes` then
  `CreateReversePlatformRecipes`, inserted after their source), the quick lookups (group keys 1000000 + RegisteredId), the
  derived sets (materials, crafted maps, PostSkeletron/PostGolem). `item_tiles` reads createTile/createWall with a
  tiles-only defaults run (`defaults::apply_defaults_tiles`): Raw colour statements and the 25 variant tests are skipped,
  which is sound only because no variant-guarded block writes a tile field (a scan of the 25 blocks). The strict run
  still refuses variant types. Correction: item 19 is GoldBar (createTile 239, MetalBars, not a platform). The wooden
  platform is ItemID.WoodPlatform = 94 (createTile 19, a platform tile); its reverse (Wood from WoodPlatform,
  notDecraftable) is in the book right after its source, and a test pins it.
- Pending (quiet mode): nothing new; these are pure table and test checks.
- 5c, part 2 (`item/recipe_avail.rs`): CollectItems and group fake counts, HowManyTimesCanRecipeBeCrafted, the craftable
  test, PlayerMeetsEnvironmentConditions (every missing condition, pristine order), UpdateRecipeList over the book, the
  recipe chest list and owned counts. The guide item, pending crafting requests and the crafting UI stay with the caller.
- 5c, part 3 (`item/recipe_shimmer.rs`): GetShimmerEquivalentType, GetDecraftingRecipeIndex, the decraft lock,
  FindDecraftAmount, IsItemDecraftableAndIsDecraftUnlocked, SortDecraftingEntries. The shimmer-equivalent data is the
  generated `id_sets` (no second table). Not ported: the forward transforms (`GetTransformToItem`, lunar bricks by moon
  phase), which need the world's moon phase and tile 139 placeStyles.
- Step 5 total: 5a, 5b, 5c parts 1-3 done. Tests: cargo test 1221 passed. Pending live checks (quiet mode): none.

### ABI 38 status (units 49-50, Rust side, 2026-12-01, quiet mode)

- `tools/gen-item-defaults.py` now also emits the `ItemID.Sets` `bool?` overrides (six tables: `CanPassivelyStackInWorldOverride`,
  `OnlyNeedOneInInventoryOverride`, `CanBeQuickusedOnGamepad`, `ForceConsumption`, `ForcesBreaksSleeping`, `NetUseSoundSync`)
  as `OverrideSet` in `item/id_sets.rs`. `--check` is a fixed point.
- `item/world.rs` (unit 49): `WorldItem` (the `ItemRecord` plus the `Entity` fields the physics reads), `WorldEnv` (every
  pristine read from outside the item, and every CALL-shaped hook), and `update_item` over them: the slot lock, the
  liquid flags and gravity, `UpdateShimmer`, `TryFillBucket`, `TryCombiningIntoNearbyItems`, `MoveInWorld` (no-gravity,
  shimmer neighbours, wet timers, tile and slope collision through `WorldEnv`), `CheckInWorld`, `CheckLavaDeath`,
  `DespawnIfMeetingConditions`, `TryGrantingMakeAWishSet`, and the timers. Presentation sites are `Effect::Presentation`
  entries (their dust and gore bodies, and the `Main.rand` draws inside them, stay managed).
- `item/world_owner.rs` (unit 50): `find_owner`, `reserve_for`, `apply_spawn_ownership`, `Rect` (XNA `Inflate`,
  `Intersects`), `item_hitbox`. `PlayerPickupView` is the per-player input (`ItemSpace`/`CanPullItem` come in until ABI 39
  ports them).
- Not ported (listed, with the reason): `UpdateItem_VisualEffects` (presentation, managed body via `visual_effects`);
  `GetPickedUpByMonsters_Special` and `_Money` (NPC pickup, managed via `monster_pickups_*`); `GetShimmered` (164 lines, a
  world item body, still managed via `get_shimmered`: the next port in unit 50); `VoodooDollLavaDeath` (NPC strikes, managed
  via `voodoo_lava_death`); `ShimmerTransforms` (`CanShimmer` is an env input: the transform lock and `GetTransformToItem`
  need the moon phase); `Collision.ApplyConveyorBeltMovementToVelocity` (env input, collision module); the wet, lava, slope
  and tile collisions (env, mapped to `tile_grid.rs` in the production bridge).
- Choices: `Invariant.Assert` failures are returned as `WorldError` (the caller decides; pristine asserts and returns for
  most of them). `Main.item` is the slice `others` with the item taken out (the slot holds air); the loop bound is the slice
  length (400 in pristine, the slot count, not a content count). `NPC.sWidth` (1920) and the grab ranges
  (`Item.manaGrabRange` 300, `lifeGrabRange` 250, `coinGrabRange` 350, `treasureGrabRange` 150) are pristine constants.
- Tests: 17 new (world 15, owner 2), covering gravity and its cap, the no-gravity decay and snap, the float-to-double
  comparison, the wet timer and gravity (read before the move), combining (a feather), the fairy despawn, lava removal,
  the client freeze, the slot lock, the timers, out-of-world removal and the recoverable return, shimmer neighbours,
  and the spawn grab delay. Full suite: cargo test 1238 passed.
- Step notes: the fake world in the tests is a plain box (no walls, a floor), so the collision path is tested through the
  env contract only; the real collision is checked by the census (pending).
- Pending (C#, after quiet mode): `WorldEnv` production bridge (tile grid, `Main.rand` stream, `Main.item`, the managed
  presentation and CALL bodies); the world item pump (`ItemCalls.cs`), the rewriter hook on `WorldItem.UpdateItem`, and a
  per-tick compare of the native world item against managed for one scripted drop.

### ABI 39 status (unit 51 part 1, inventory core, Rust side, 2026-12-01, quiet mode)

- `item/inventory.rs`: `GetItem` (the full order: unique check, ammo, occupied slots with the coin range -4..50, the
  first-ten pass for a usable item, empty slots ascending for a favourite and descending otherwise, the void vault),
  `FillAmmo`, `FillIntoOccupiedSlot`, `FillEmptyInventorySlot`, the void-bag variants, `DoCoins`, `CanItemSlotAcceptPickup`,
  `CanGoIntoAmmoOnPickup`, `ItemSpace` (and the void check), `FitsAmmoSlot`, `CanFillEmptyAmmoSlot`, `CanVoidVaultAccept`,
  `HasItem` (both forms), `FindItem` (int, list, bool table, collection), `CountItem`, `ConsumeItem` (forward and reverse,
  void bag), and the `GetItemSettings` presets. Side effects are `InventoryEnv` calls in pristine's order (sound, popup,
  logger, achievements, the axe message, the post-action); the player's `Main.myPlayer` and void-bag flags are inputs.
- `stacking.rs`: `ItemLookups` (`Main.projHook`, `vanityPet`, `lightPet`), `only_need_one_in_record` and
  `can_passively_stack_in_world_record` over a record (the `WorldItem` methods call them).
- Pristine quirks kept, and noted at the call: `FindItem(type, collection)` pairs `inventory[i].stack` with
  `collection[i].type` (it loops the collection's length); `DoCoins(i)` in the void empty path runs on the player's
  `inventory` with the bank index; `FillAmmo`'s empty-slot sound is not behind `NoSound`; `CountItem`'s default
  `stopCountingAt = 0` returns after the first stack.
- Not ported in this part: `DropItems`, `QuickMana`, `QuickBuff`, `QuickMount`, `QuickGrapple`, `Heal` (35460), the
  `PickupItem`-side callers, and unit 52 (loot: `OpenBossBag`, `OpenFishingCrate`, angler and dye rewards, which read the
  drop database, D7). `ItemSpace` takes `ItemLookups` for the favourite check.
- Tests: 9 new (inventory): the ammo predicates, a feather into its slot, the first-ten and descending passes (a
  computed plain type), the coin merge (copper to silver), consume (forward and reverse), counting and finding (the
  search range, the quirk), item space, the void vault. Full suite: cargo test 1247 passed.

### ABI 39 unit 52 status (loot, Rust side, 2026-12-01, quiet mode)

- Pristine check (coordinator's correction): `OpenBossBag`, `OpenFishingCrate` and `TryGettingDevArmor` read no drop
  database and no drop rule; they are switches of `Main.rand` draws and `QuickSpawnItem` calls. So unit 52 does not
  depend on D7.
- `tools/gen-loot.py` (pristine `Player.cs`, read only, emits `item/loot_table.rs`, `--check` is a fixed point): the three
  bodies as op trees. The boss bag stops before the NPC coin tail, which is native. Parsed constructs: if/else, while,
  for, switch with case groups and trailing blocks, switch expressions, `&`/`&&` (both kept: the crate's `&` draws even
  when false), `Utils.SelectRandom`, the `List<int>` local with `RemoveAt`, flags, `HasItem`, `ItemID.Sets` lookups. Any
  unknown construct, and any float, is an error.
- `item/loot.rs`: the interpreter over the caller's RNG and inventory (`LootEnv`: `InventoryEnv` plus the flags,
  `npc_value` for the coin tail, `request_new_item` for the overflow). `QuickSpawnItem` is native: `SetDefaults`, the
  random prefix roll (`Item.Prefix(-1)` through `prefix_item`), `GetItem` with `PickupItemFromWorld`, and the overflow
  request. The coin tail (copper to platinum split, the float scaling) is hand-written in pristine's order.
- Defaults change: `color = new Color(...)` and `color = Main.player[...].X` are presentation no-ops now (the record holds
  no colour). Raw statements went from 19 to 1 (`Main.infectedSeed`); the recipe test's pinned refused count is 16.
- Open for the user (D8): two spawn ids are variant-eligible, 157 (remix world branch of 3330) and 2623 (the other
  branch). Their `SetDefaults` is refused (`DefaultsError::Variant`), so a bag that rolls them returns an error until D8 is
  decided.
- Not ported in this unit: the quick selection (`QuickMana`, `QuickBuff`, `QuickMount`, `QuickGrapple`), `DropItems`,
  `Heal`, and the angler and dye rewards (checked: they are in the crate body and the boss bag, not separate methods).
- Tests: 7 new (loot): coin tail range over four seeds (the total is within the scaled bounds of the base value), the
  same seed gives the same bag, overflow goes to the world request, a zero stack does nothing, `for` with continue and
  break, switch with break and default, the divide and list errors, the set lookup. Full suite: cargo test 1255 passed.

### ABI 39 unit 51 part 2 status (player item ops, Rust side, 2026-12-01, quiet mode)

- `item/player_items.rs`: `quick_mana_item` (QuickMana_GetItemToUse, potion delay and the void bag), `quick_grapple_item`
  (QuickGrapple_GetItemToUse, `Main.projHook` as an input), `quick_mount_item` (QuickMount_GetItemToUse, the cart set as an
  input), `item_at`, `consume_quick_item` (the `stack--` / `TurnToAir` step, `can_consume` as an input), `heal` (the
  `Heal` arithmetic; `HealEffect` runs only for the local player, returned as a flag), and `drop_items` (DropItems and
  TryDroppingSingleItem: the trash slot, gems only, the reward items 3506/3507/3509, two velocity draws per dropped stack,
  the loadouts as a hook, the final `SetDefaults` plus `Prefix(-1)` per reward slot).
- Not ported (reason): the bodies `QuickMana`, `QuickGrapple`, `QuickMount` run `ItemCheck_TryStartUse`, the mount
  dismount, the sound, the potion delay and the heal through the Player module; those stay with the Player's CALLs, and
  the native pieces above are what the Player's entries call. `CanConsumeConsumableItem` is a Player method (input).
  `MountID.Sets.Cart` is not in the generated sets yet (input). `EquipmentLoadout.TryDroppingItems` is a hook.
- Pending in this unit: `QuickBuff` (5760, about 280 lines) and the `QuickMount` body (6039, about 130 lines), and
  `Item.NewItem` for the dropped stacks (managed service, the spawn is a hook).
- Tests: 9 new (player_items): the mana selection and potion delay, the grapple and mount selections (carts skipped),
  heal, consumption, gems-only drop, full drop with reward resets. Full suite: see the commit message.

### ABI 38 addendum: GetShimmered native (2026-12-01, quiet mode)

- `item/world_shimmer.rs`: `get_shimmered` (WorldItem.cs 1719-1882) is native over the item and the recipe book (the
  decraft index, the decraft amount, the group's decraft item by defaults value, the alchemy draws, the spawn list with
  `SpawnShimmered` effects, the trailing shimmer state). The hooks (`ShimmerEnv`) are: the transform table
  (`GetTransformToItem`, moon phase), the NPC shimmer table and spawn room, `ReleaseNPC`, `NewNPC` (slime rainbow),
  `Player.AddCoinLuck`, the slime rain and rainbow flags, the coin and unlock network messages, the real-estate
  achievement and `NotifyProgressionEvent(27)`. Those bodies belong to the NPC, Player and network modules.
- Not ported: `VoodooDollLavaDeath` (NPC strikes and town NPC choice: the coordinator asked for it, next).
- Tests: 3 new (coin, transform, rainbow once unlocked).

### ABI 38 addendum 2: VoodooDollLavaDeath native (2026-12-01, quiet mode)

- `item/world_voodoo.rs`: `voodoo_doll_lava_death` (WorldItem.cs 706-761) over `NpcStrikeEnv` (the NPC view, the strikes,
  the bestiary credit, `SpawnWOF`). It is a `WorldEnv` supertrait now; the lava path calls it natively. The client branch
  calls `find_owner(force)` (unit 50). Tests: 4 (bunny strike and WoF, the town strikes for the rest of the stack, one town
  NPC for a stack of two, no bunny).
- GetShimmered and VoodooDollLavaDeath are both native; the remaining CALLs in the world item are the presentation bodies
  (`UpdateItem_VisualEffects`, the dust and gore bodies), `GetPickedUpByMonsters_*` (NPC pickup), and the physics
  inputs listed in the part-1 section.

### ABI 38 step 2b: native defaults and item lookups (2026-12-02)

- `tools/gen-item-lookups.py` (`--check` passes) generates `item/lookup_table.rs`: `DYE_ARMOR` and `DYE_HAIR` (the bind
  ordinal of each item, from the call order of `Initializers/DyeInitializer.cs`, with `LoadBasicColorDye` expanded),
  `VANITY_PET` and `LIGHT_PET` (the `Main.cs` fills). Sparse sorted `IdSet`s, binary search, nothing sized by a count.
  Source is `pristine/Terraria` (its `Main.cs` is shifted by 12 lines from the reference copy; the pet lines are the same).
- `item/native_lookups.rs`: `IsAMaterial` from the recipe book's material set (`RecipeBook::materials`, groups included),
  `projHook` from the native projectile defaults table (`default_ai_style(t) == 7`, a new `projectile.rs` accessor),
  the dyes and pets from the generated tables.
- `NativeDefaults` answers those natively; `NativeItemEnv` answers `ItemLookups` natively. `infectedSeed` and the other
  world conditions stay refused. `RebuildTooltip` no longer refuses a run: the tooltip is managed presentation state
  that no physics read depends on (the host rebuilds it when drawn).
- Tests: the refusal test is now `a_merge_that_empties_a_stack_through_the_export_equals_the_direct_run` (3 ticks, rows,
  stream and fault equal the direct run, slot 1 is air); `turn_to_air_runs_natively_and_leaves_the_air_type`;
  4 spot checks in `native_lookups` (dye ordinals 1/2/49 and hair 1/12, pets 40/19, hook 13, materials 9/23).
- Full `cargo test -p terraria_rs`: 1361 passed.
- Next (ABI 38 step 2c): the despawn phases with the SyncItem net yield, then the shimmer and voodoo phases.

### ABI 38 step 2c: despawn and shimmer through the pump (2026-12-02)

- Done (commits cfbe459, 6476ea0). Despawn: `despawn_plan` (world.rs) makes the checks and draws the DD2 count; the pump
  yields the presentation (PRESENTATION), then `TurnToAir` (native), then SyncItem (NET_SEND), then the visual service.
  The direct `despawn_if_meeting_conditions` is the same plan plus its effects.
- Done. Shimmer: `update_shimmer` (world.rs) splits into the sparkle draw, the light, the motion and the shimmer time.
  The pump draws the sparkle natively, yields the sparkle and light as PRESENTATIONs, then the motion and time, then
  GetShimmered as a SERVICE (id 3; the body stays managed, its ShimmerEnv hooks are not native), then the tail of HEAD.
- Export host fix (test harness only): each command starts from the native stream the last step exported (a native
  draw made before a yield, such as the DD2 count, is in it).
- Tests: 1365 passed for `cargo test -p terraria_rs`. New: despawn (pump, export), shimmer (pump x2, export).
- Done (step 2c.3, ITEM_STATE_VERSION 2): the lava death through the pump. A plain item's TurnToAir is native and its
  SyncItem is a NET_SEND yield (PH_LAVA_SYNCED). A voodoo doll does the same (PH_VOODOO_SYNCED), then its loop: the
  bunny scan (`voodoo_scan`) yields the kill credit (SERVICE 5, `ITEM_SERVICE_REGISTER_KILL`, when valid), the strike
  (command `ITEM_CMD_STRIKE_NPC` = NPC kind 16, crit 0, knockback 10, damage 9999) and the wall of flesh
  (SERVICE 6, `ITEM_SERVICE_SPAWN_WOF`, floats x, y). Then the town strikes: the candidates are a fixed bitset of
  NPC slots (`ItemState.voodoo.candidates`, 7 u32 words = 224 slots; a host with more is refused with
  `ITEM_ERR_NPC_CAP`), `Main.rand.Next(count)` picks the k-th remaining slot natively (`take_npc_nth`, the same order as
  the direct list). The loop counters (cursor, num, bunny flag, target, direction, town) are in `VoodooLoop`.
- Guard: the three NPC mutations (kill credit, strike, spawn) trap when called directly; the pump only yields them.
- Native NPC reads: `NativeItemEnv` answers `npc_*` from a host-installed NPC view (`world_native::NPC_VIEW`, the same
  pattern as the tile grid; none installed = unanswered). Effects are recorded in `NPC_EFFECTS` only when a view is
  installed (tests). The FFI setter for the view is part of the NPC reads step.
- `check_lava_death` and the pump share `world::lava_plain_dies`.
- Tests: 1368 passed for `cargo test -p terraria_rs` (new: the candidate bitset order against the direct list; a plain
  item dying in lava through the export; a voodoo doll in lava with town NPCs through the export equals the direct run
  for rows, RNG, NPC effects and yields in order).
- Done (step 3.1, 60f3552): `PLAYER_VIEW` (`world_native::install_player_view`, rows `PlayerRow`: active, dead, team, the
  box, ZoneDesert; cap 255). `closest_player` is native (`closest_in_view`, the Player.FindClosest port in
  `projectile/targeting.rs`), and so are `player_active` and `player_zone_desert`. The client voodoo's FindOwner(true) is
  a NET_SEND yield (`PH_OWNER_SENT`, OwnerToServer), not a direct call. Still trapped: `player_pickup` (CanPullItem and
  the per-item grab range), `hopper_in_range` and `pending_transfer_involving`, so FindOwner for a non-client is not native.
- Done (step 3.2, 8df85af): `trs_item_set_npc_view` and `trs_item_set_player_view` (rows, count, row_size,
  version = ITEM_VIEW_VERSION 1). A version or row size mismatch is ITEM_ERR_BAD_HOST; a null rows with rows to read, a
  count over the cap (NPC 200, player 255), or a flag other than 0/1 is ITEM_ERR_BAD_ARGUMENT. Layout: `NpcRowC` 12 bytes,
  `PlayerRowC` 24 bytes; `trs_item_layout` writes 8 sizes now (the host's load check must accept 8).
- Done (step 3.3, fc5ab23): the conveyor is native (`collision_remaining::item_apply_conveyor`, the trs_apply_conveyor
  rules over the grid). The belt may move the item, so `WorldEnv::conveyor_belt` takes the position by reference. The
  item's rules are the ones the PortDiag bridge compares (`CompareApplyConveyor`); the C# source was not re-read here.
  The "conveyor within a tile is unanswered" trap and `tile_grid::item_conveyor_near` are gone.
- Done (step 3.4, 2026-12-02, Rust side; cargo test -p terraria_rs item:: 221 passed):
  - 3.4a `wall_allows_wind` native: `WALL_ALLOWS_WIND` generated by `tools/gen-item-lookups.py` from pristine
    ID/WallID.cs `Sets.AllowsWind` (13 ids, sparse, `--check` passes); the read is the grid's wall. Test: spot checks.
  - 3.4b `surface_for_atmospherics` native (WorldGen.IsSurfaceForAtmospherics: remix rule and `worldSurface`). Added to
    `ItemWorldInput`: `world_surface_y` and `rock_layer` (f64, at 72 and 80); the struct is 88 bytes (was 72). The
    `trs_item_layout` size count is still 8; the ItemWorldInput size is pinned at 88. There is no version field on
    ItemWorldInput: the size pin is the host's check. Test: the remix and non-remix rules.
  - 3.4c `hopper_in_range` native (`tile_grid::item_hopper_in_range`: the 96-inflated hitbox, the tile box, the hopper
    tiles 21/467 active and wired). Pristine's `Point.ClampedInWorld` clamps Y with `maxTilesX`, not `maxTilesY`; kept as
    written (test: a drop at tile y 80 on the 64-wide grid scans row 63). `pending_transfer_involving`: a host bitset,
    `trs_item_set_pending_transfers(words, 13, version)` (400 rows, bit r); null words clears it.
  - Step 4 done (7e19491): `ITEM_ERR_RAND` is -12 (-10 stays `ITEM_ERR_NPC_CAP`; -11 is `ERR_RECIPE_BOOK`). Test
    `item_error_codes_are_distinct` covers every item error code.
  - (Superseded by step 3.5: FindOwner is native through the pump.) Was: `player_pickup` stays trapped, so FindOwner for a non-client is still not native. `CanPullItem` is
    `CanTakeItem && CanAcceptItemIntoInventory`; `CanTakeItem` is `Player.ItemSpace(item)`, which reads the 58 inventory
    slots and the 40 void-vault slots (`CanItemSlotAcceptPickup`, `CanGoIntoAmmoOnPickup`, `Item.CanStack`,
    `ItemSpaceForCofveve`, `HasItem`) and item flags (favorited, uniqueStack, ammo, IsAPickup). That needs a per-tick
    inventory view, which is a player-side contract change, so it waits for a decision. The alternative is a SERVICE
    yield per item that packs the 255 CanPullItem answers into the command's ints (8 x 32 bits). The grab range
    (`GetItemGrabRange`: goldRing, the magnets, treasureMagnet, the NebulaPickup and 3822 bonuses, and the creative far
    placement power for difficulty 3) needs per-player flags in `PlayerRowC`; it is not added yet.
- Next: the decision on CanPullItem (above), then the grab-range flags; then ItemBridge.cs / ItemCalls.cs (the host
  dispatches STRIKE_NPC and SERVICE 5/6, packs the NPC and player views once per tick, packs ItemWorldInput (88 bytes),
  calls `trs_item_set_pending_transfers`, and checks the layout count 8); then the rewriter hook item-live on
  WorldItem.UpdateItem, census phases, timing, the ABI 38 gate.

### ABI 38 step 3.5: FindOwner native through the pump (2026-12-02, Rust side; cargo test -p terraria_rs: 1389 passed, item:: 229)

- Coordinator decision: `CanPullItem` (`CanTakeItem && CanAcceptItemIntoInventory`) is NOT a native view. It is a SERVICE
  yield: `ITEM_SERVICE_CAN_PULL_ITEM` = 7, `Player.CanPullItem(item, Player.ItemSpace(item))` for player `ints[1]`, with the
  item in `ItemState.item` (the row is air in the table during the pump). The host answers `bool_value`. It is asked only for
  players that are active and not dead (and not the grab-delay player), in slot order, as pristine asks, so the call count
  and order equal the direct run's. TEMPORARY read service: replaced by the native inventory (`inventory.rs` ItemSpace) in
  ABI 39.
- Owner entry: `ITEM_ENTRY_FIND_OWNER` = 800 (unit 50, entry 0; `route_unit` knows 50). `trs_item_find_owner_start(args
  {kind 800, ints[0] slot, ints[1] force}, input, rng, items, 400, state_out, command_out)`; resumes through
  `trs_item_update_resume`; `trs_item_find_owner_route(entry)`. All non-single net modes: the client sends OwnerToServer, the
  server sends OwnerToPlayer or Reserve (NET_SEND yields).
- Native: `GetItemGrabRange` (`world_owner::item_grab_range`) over the new player flags (coin, the mana, life and treasure
  magnets, 3822, NebulaPickup, far placement) and the hopper check with the grab-range inflate. `pull_distance` is shared
  by the direct and the pump paths.
- Trap removed: `player_pickup` answers from the view. `PlayerPickupView.can_pull` is gone; `WorldEnv::can_pull_item` is the
  direct run's ask (the pump yields the service instead, and its `can_pull_item` traps if reached).
- A player slot past the installed rows reads as empty (`Main.player`'s default, inactive). Slot 255 (no player) is
  therefore inactive without a row.
- `ItemState` gains `owner: OwnerLoop` (24 bytes); `ITEM_STATE_VERSION` = 3. `PlayerRowC` is 28 bytes: eight flag bytes
  (active, dead, zone_desert, gold_ring, mana_magnet, life_magnet, treasure_magnet, far_pickup), team i32 at 8, x f32 at 12,
  y f32 at 16, width i32 at 20, height i32 at 24. `ITEM_PLAYER_VIEW_VERSION` = 2. The NPC view and the pending-transfer set
  stay at `ITEM_VIEW_VERSION` = 1.
- Layout (`trs_item_layout`, count 8): [68, 808, 668, 360, 88, 56, 12, 28] = ItemCommand, ItemState, ItemHostResult,
  WorldItemC, ItemWorldInput, ItemRowSet, NpcRowC, PlayerRowC. The host checks the count and every size at load.
- Tests: FindOwner through the export equals the direct run (`find_owner`, FakeEnv) on: no player in range, and the forced
  run (nobody asked); the first player refuses and the second accepts, and both accept (the nearer one); a client's
  OwnerToServer; the gold ring (a coin kept against the hopper); the treasure magnet (kept against the hopper). Plus the
  grab-range terms (unit), the slot rule, and the flag packing through `trs_item_set_player_view`.
- NOT in this step: `shimmer_time_step`'s client `FindOwner(true)` still calls the direct `find_owner` (its NET_SEND is
  trapped in the physics pump, as before); `ApplySpawnOwnership`'s FindOwner stays direct (the spawn is managed).

#### C# side (ItemBridge.cs / ItemCalls.cs; nothing in Rust changes for it) (DONE: step 4, see "ABI 38 step 4" below)
1. Dispatch the item commands: PRESENTATION (existing); NET_SEND (SlotFreed, SyncItem, and the FindOwner messages
   OwnerToServer, OwnerToPlayer, Reserve); STRIKE_NPC; SERVICE 1 (monster pickups special), 2 (money), 3 (GetShimmered),
   4 (visual effects), 5 (RegisterKill of `Main.npc[ints[1]]`), 6 (SpawnWOF at floats[0], floats[1]), 7 (CanPullItem:
   `Main.player[ints[1]].CanPullItem(item, Player.ItemSpace(item))` with `item` = `ItemState.item`; answer `bool_value`).
   Each answer carries the host's `Main.rand` in `rng`, as before.
2. Route FindOwner through the owner entry: the managed `FindOwner` callers (Main.cs 66032, 66079, 66084; MessageBuffer 2241
   and 2248; `ApplySpawnOwnership` if it is ever run managed) call `trs_item_find_owner_route` and then
   `trs_item_find_owner_start`; resume with `trs_item_update_resume` until DONE; DONE writes the dirty rows back.
3. Pack `ItemWorldInput` (88 bytes) once per tick (unchanged).
4. Pack the NPC view (`trs_item_set_npc_view`, 12-byte rows, version 1) once per tick (unchanged).
5. Pack the player view (`trs_item_set_player_view`, 28-byte rows, version 2) for slots 0..254: active, dead, zone desert,
   gold ring, mana magnet, life magnet, treasure magnet, `far_pickup` = `difficulty == 3 &&
   CreativePowers.FarPlacementRangePower.IsEnabledForPlayer(whoAmI)` (the host folds the difficulty), team, position, width,
   height. Slots past the count are empty.
6. Pack the pending-transfer set (`trs_item_set_pending_transfers`, 13 words, version 1): bit `r` when row `r` is the source
   or the destination of an `EmergencyStacking.PendingTransfers` entry.
7. Load check: `trs_item_layout(out, 8 or more)` must return 8 with sizes [68, 808, 668, 360, 88, 56, 12, 28]; refuse native
   items on a mismatch.

### ABI 38 step 4: C# host side (2026-12-02; built, self-checked, NOT hooked live)

- Done (step 4): `csharp/common/PortDiag/ItemBridge.cs` (P/Invoke, repr(C) mirrors `NativeItemWorld` 360, `NativeItemHostResult`
  668, `NativeItemWorldInput` 88, `NativeItemNpcRow` 12, `NativeItemPlayerRow` 28; ItemState 808 held as a byte block with
  the Rust offsets rng 84, item 312, dirty 672, owner 780; per-tick packing of the input, the NPC view, the player view
  (grab flags, far pickup folded), the pending-transfer bitset (`EmergencyStacking.HasPendingTransferInvolving`) and the
  400-row table; `RunEntry(entry, slot, arg)` = start, dispatch, resume, DONE with dirty-row write-back and the slot lock; a
  failure restores the item's row and Main.rand and repacks the table next time) and
  `csharp/common/PortDiag/ItemCalls.cs` (dispatch of every command the pump yields: PRESENTATION 10-18 copied from pristine
  UpdateShimmer, MoveInWorld wet enter/exit, DespawnIfMeetingConditions, TryGrantingMakeAWishSet; NET_SEND 1-6 with the
  pristine SendData arguments; SERVICE 1-7 (1, 2, 4 by reflection on the private WorldItem methods, 3 GetShimmered, 5
  RegisterKill, 6 SpawnWOF, 7 CanPullItem); STRIKE_NPC; SOUND; CALL refused (the pump yields none yet)).
- Load check: `trs_item_layout` count 8 with [68, 808, 668, 360, 88, 56, 12, 28]; refused (`[ITEM] layout mismatch`, the
  item stays managed) on any mismatch. The ItemState offsets are not checked by the layout: the self-check checks them
  (a wrong offset fails the row or the fall).
- Self-check (`ITEM_PUMP_SELFCHECK=1`): a synthetic dirt block dropped at the sky column, the managed `UpdateItem` on one
  copy and the pump on another, under the same Main.rand state; row, fall and Main.rand compared. Logs
  `[ITEM] pump self-check ok|FAIL (...)`. Main.item[slot] and Main.rand are restored.
- Trigger: `ItemBridge.StartupOnce()` from `Oracle.Tick` (first tick with a world), then `ItemBridge.Ready()`. Not from the
  player's Ready: a default run never reaches it (PLAYER_LIVE routes it), so the item check would not run. The
  `ItemRecordBridge.SelfCheck` chain also calls `Ready()`, but its result never gates the player.
- PRECONDITION (found in the run): the native tile grid must be allocated, which needs `TILE_GRID_SHADOW=1` (the grid is
  otherwise null and every grid read is ITEM_ERR_GRID, so the self-check logs FAIL with `native entry 784 failed ...
  status -9`). The self-check runs with `ITEM_PUMP_SELFCHECK=1 TILE_GRID_SHADOW=1`. Ready is refused without it.
- Runs (600 ticks, Kingdom_of_Hoodlums, serial): `ITEM_PUMP_SELFCHECK=1 TILE_GRID_SHADOW=1` gives
  `[ITEM] pump self-check ok (native=True row=same rng=same fell=True y=640->640.1 slot=399)` and `[ITEM] ready=1`;
  the same without TILE_GRID_SHADOW gives FAIL (ITEM_ERR_GRID). The plain default run gives `[ITEM] layout ok` and
  `[ITEM] ready=1`. Output md5 = 3c845d60b2ea (oracle/mybase.txt) in all three.
- Build: `tools/build-server.sh` errors=0; `cargo build --release -p terraria_rs` rebuilt the Rust library first (the old one
  had no trs_item_* exports). The run-config build line: 3c41c3e807a4.
- Not changed: Rust (nothing in the pump), PlayerBridge.cs, the player contract, the decompiled tree (no rewriter edits).
  The services use reflection on the private WorldItem methods; a rewriter-made accessor is the alternative if step 5 needs
  a faster path.

#### Next: ABI 38 step 5 (not started): live hook on WorldItem.UpdateItem

- Rewriter mode `item-live` (tools/rewriter, the mechanical edit to decompiled `WorldItem.UpdateItem(int)`): run
  `ItemBridge.RunEntry(ITEM_ENTRY_UPDATE_ITEM, i, ...)` first; the managed body runs only when the native pump declines or
  fails. Gate: `ITEM_LIVE=1` (or RUST_LIVE=1), like PLAYER_LIVE.
- Route the managed `FindOwner` callers through the owner entry (`ItemBridge.RunEntry(ITEM_ENTRY_FIND_OWNER, slot, force)`):
  Main.cs ~66032, 66079, 66084; MessageBuffer ~2241, 2248. `ApplySpawnOwnership`'s FindOwner stays direct (the spawn is managed).
- Call `ItemBridge.InvalidateTick()` after any managed code that creates or changes items outside the pump, so the table is
  repacked before the next item (the per-tick snapshot is only valid between such calls).
- Census phases (the entry's yield points, as NpcCensus/PlayerCensus do), ITEM_TIMING (as PlayerTiming), and the gate:
  the default arm must hash to oracle/mybase.txt with ITEM_LIVE unset, and the live arm must match the managed arm for
  the census of rows, RNG and effects over the 600-tick run.
- Open: the C# CALL path is unused (no item CALL is yielded); the `shimmer_time_step` client FindOwner and the spawn
  ownership stay managed (as step 3.5 says).

### ABI 38 step 5: live hook on WorldItem.UpdateItem and FindOwner (2026-12-02; gate OPEN, one native failure cause)

- Done (commit 6d0928b, plus the diagnostics commit after it): rewriter mode `item-live` (tools/rewriter/Rewriter.cs; applied
  to the untracked server/ tree, a fixed point after one apply): the UpdateItem hook after `whoAmI = i;` (pump under
  ITEM_LIVE; a failed or declined call runs the managed body, counted); a FindOwner method hook (every caller routes:
  Main 66053/66100/66105, MessageBuffer 2247/2254, and the managed calls inside UpdateItem); InvalidateTick (a flag: the
  table is repacked once, on the next pump call) at TurnToAirAndSync, Item.NewItem (both overloads), MessageBuffer.GetData
  and Player.PickupItem. ITEM_LIVE needs TILE_GRID_SHADOW=1 (else `[ITEM] ITEM_LIVE=1 needs TILE_GRID_SHADOW=1`, ready=0).
  ITEM_LIVE turns on the self-check; the self-check's managed copy runs managed. GET_SHIMMERED repacks the table after the
  service. `csharp/common/PortDiag/ItemCensus.cs`: ITEM_CENSUS=1 or PLAYER_CENSUS=1 counts native/managed/failures by phase
  (drop, shimmer, wet, lava, despawn = types 75/4143/3822, recoverable, owner); ITEM_TIMING=1 reports ms per tick.
- Gate run (7000 ticks, Kingdom_of_Hoodlums, `reports/run-server-216505.log`, the brief's flags): ready=1, self-check ok,
  item update native 2880474, managed 15, failures 15, declined 0; owner native 33289, managed 0; phases: drop 2719541
  native / 15 failed, wet 2, lava 4326, despawn 14991, recoverable 108325, shimmer 0 (the sandbox world is dry: no water,
  so the wet and shimmer paths are reached by tests, not the census). Player census unchanged (PLAYER_CENSUS).
- The 15 failures: `status -8 at command 0` on slot 0, a stacking weapon (type 2) in open sky, one per tick while it
  absorbs neighbours. Cause: `try_combining_into_nearby_items` (rust item/world.rs) calls `sync_item` directly, which is
  `env.effect(Net(SyncItem))`; the pump's Guard traps every direct effect, so any combine with netMode != single fails the
  whole start. The failure restores the row and RNG and the item runs managed (correct, but counted).
- Fix still to do (Rust, then rerun the gate): (1) yield the combine's SyncItem sends as NET_SEND commands in pristine
  order (`me`, then `other`, after each combine), without changing ItemState's size (the layout check is 808 bytes); (2) in
  ItemCalls, before any NET_SEND, flush the dirty rows and write the state's item into Main.item[slot] (SendData 21 reads
  Main.item[who], which is the pre-run item until DONE; the same latent gap exists for TurnToAir then SyncItem).
- 600-tick arms: default (no ITEM_LIVE) 3c845d60b2ea; PLAYER_LIVE=1 ITEM_LIVE=1 TILE_GRID_SHADOW=1 3c845d60b2ea; both equal
  oracle/mybase.txt (md5 3c845d60b2ea). `[run-config]` does not print ITEM_LIVE; the arm is shown by the `[ITEM]` lines.
- ITEM_TIMING: implemented, not yet measured in a gate run.

#### Combine fix (step 5b, 2026-12-02): the 15 failures closed

- `try_combining_into_nearby_items` is resumable (world.rs `combine_applies`, `combine_next_merge`). The pump yields the
  combine's SyncItem sends in pristine order (`me`, then the merged row) at phases 23-24; the scan cursor and the merged
  row's who live in `ItemState.scratch[0..2]`, so the state stays 808 bytes and ITEM_STATE_VERSION is unchanged.
- C# (ItemBridge.cs, ItemCalls.cs): `FlushForSend` runs before every NET_SEND (dirty rows to managed, the state's item to
  Main.item[slot]; covers SyncItem after a merge and after TurnToAir). FlushDirtyRows journals each row's managed state; a
  failed run restores the journal in reverse (also covers the GET_SHIMMERED flush).
- `tools/run-oracle-server.sh`: the run-config line records ITEM_LIVE, ITEM_DEFAULTS_LIVE, RECIPE_LIVE.
- Tests: cargo test -p terraria_rs item 257 passed (multiplayer combine through the pump equals the direct run, sends in
  order; single-player combine: no sends, equal). Release build ok; tools/build-server.sh errors=0.
- 7000-tick gate (`reports/run-server-220585.log`, exit 0, world 36be1e8e): item census 2879967 native, managed 0,
  failures 0, declined 0; owner native 32767, managed 0; phases drop 2726974, wet 2, lava 4326, despawn 14991,
  recoverable 100907, shimmer 0 (dry sandbox). Player census 48/48 native 710276, managed 0, failures 0.
  ITEM_TIMING 2.722 ms per tick (known cost; for the later speed work).
- 600-tick arms: default and PLAYER_LIVE=1 ITEM_LIVE=1 TILE_GRID_SHADOW=1 both md5 3c845d60b2ea = oracle/mybase.txt.
- World: Kingdom_of_Hoodlums.wld md5 still 36be1e8e; ref-sandbox-1 Worlds mtimes unchanged.

ABI 38 gate table (step 5)

| Gate | Requirement | Evidence | State |
| --- | --- | --- | --- |
| G1 | Admitted, no DECLINED or NOT_ADMITTED | 7000-tick: declined 0 (item and owner) | pass |
| G2 | CALLs only for side effects; no CALL runs a whole Item body managed | no CALL carries an item body (step 5 check) | pass |
| G3 | Census 7000 ticks: native > 0, failures 0, declined none, managed 0 | item native 2879967, managed 0, failures 0; player 710276/0/0 | pass (wet and shimmer: dry sandbox, covered by tests only) |
| G4 | 600-tick arms equal oracle/mybase.txt | default and PLAYER_LIVE+ITEM_LIVE+TILE_GRID_SHADOW: 3c845d60b2ea | pass |
| G5 | Tier B sweeps (item sweeps from step 4) | unchanged | pass (not re-run here) |
| G6 | Registry count and table sizes unchanged | ItemState 808 bytes, ITEM_STATE_VERSION unchanged | pass |

ABI 38 closed. Next: ABI 39.

### ABI 39 unit 51 part 3 status (QuickBuff, 2026-12-01, quiet mode)

- `item/player_buffs.rs`: `QuickBuff` native over `QuickBuffEnv`: the food choice (`pick_best_food`, the priorities, the
  scan order, the void bag), the per-item use check (`should_use_item`: the cheap filters, the use flow asked after them,
  the mana cost, the light and vanity pets, the collector's item, the buff-27 draw), the duration (3600 when 0), the
  consumption, and the last item's use sound. Hooks: the blocked check, the buff list and its count, `ItemCheck_TryStartUse`,
  the early dismount, `AddBuff`, `QuickBuff_ShouldBotherUsingThisBuff` (a Player method reading the buff sets), the player's
  mana, and the sound. Tests: 4.
- `QuickMount`: the item choice is native (`quick_mount_item`, part 2). The body (6039-6173) is mount and minecart state
  (`TryDismountWithResult`, `CanMount`, `QuickMinecart` and the tile scans, `QuickMinecartSnap`) and stays with the Player
  module as a CALL; no item logic is left in it.

### ABI 39 part 1 status (player inventory CALLs, Rust side, 2026-12-02, quiet mode)

- Step 1, the list (player CALLs that are inventory operations, pristine `Player.cs` bodies, native entries checked):
  - CALL 528 `CountItem(3822, n)`, DD2 gate (`u14_gate` 2): SWITCHED to native `count_item` over pump rows 0..58.
  - CALL 532 `ConsumeItem(3822, true, false)`, `PayDD2CrystalsBeforeUse` (`u14_gate` 235): kept. Needs `SetDefaults(0)`
    when the stack empties; the pump has no registry inputs for `SetDefaults` (`defaults_env::Inputs`: item count,
    `projHook`, `IsAMaterial`, dye lookups, variant conditions, `infectedSeed`), so `ConsumeItem` cannot be native yet.
  - CALL 761 `KillMeInventory58`, `GetItem(inventory[58], ReturnItemFromSlot)` then `Main.mouseItem = inventory[58]` for
    the owner (`u37_hurt` 26): kept. `GetItem` takes `InventoryEnv` (a `DefaultsEnv` for the coin merge and `TurnToAir`,
    the same registry blocker), and the owner's `mouseItem` write is managed.
  - CALL 752 `KillMeDropItems` (`drop_items` exists in `player_items.rs`): kept. Same registry blocker (reward
    `SetDefaults`), plus the `EquipmentLoadout.TryDroppingItems` hook.
  - CALL 749 `KillMeCoins` (`Utils.CoinsCount(inventory)`, read only): kept as a CALL because the same CALL writes the
    owner's `lostCoins` / `lostCoinString`. A native count would need that write split out first (not done).
  - CALL 759 `KillMePvpCoins` (`DropCoins`, managed): kept.
  - CALL 541 `Heal`, 552 `QuickMana`, 142 / 143 `QuickGrapple` / `QuickMount`, the `QuickBuff` body: kept (their bodies
    run `ItemCheck_TryStartUse`, the dismount, mount and minecart state, and the sounds through the Player module; the
    item choices are native, see parts 2 and 3).
  - CALL 139 `HasItem` and 565 `FindItem`: no Rust call site (constants only). Nothing to switch.
  - CALL 152 / 153 / 154 `TurnToAir`, `SetDefaults`, `InventoryNewItem`: item-level writes, blocked by the same
    registry inputs (`SetDefaults`); kept.
  - Service 7 `CanPullItem` (item pump, not the player pump): replacing it with native `ItemSpace` needs the player
    inventory and bank view inside the item pump, which is the player-side contract change that the coordinator
    decided against (ABI 38 step 3.5). STOP AND REPORT: not done here. The `ItemSpace` bound is `InventoryEnv` (wider
    than it needs: `item_space` reads only `ItemLookups` and `void_vault_enabled`); narrowing it is possible, but the
    pump still lacks `Main.projHook`, the vanity and light pet arrays, and the vault flag as inputs.
- Registry blocker (the one thing that gates most of the list): a native `SetDefaults` in the player pump needs the
  registry arrays that the item bridge passes per call (`defaults_env::Inputs`). Packing them into the player bridge is
  a contract change (PlayerBridge), so it waits for a decision.
- Switched: 528 (see the list). Tests: `dd2_crystal_count_is_native_and_equals_countitem` (the pristine `CountItem` loop
  as the reference: stacks across slots, the ammo and coin slots counted, the mouse slot not, a full inventory, a zero
  stack, stop-at 0, 1, 10, 100) and `dd2_gate_never_calls_countitem` (the pump runs the DD2 branch, scratch 6 = 10, and
  emits no CALL 528). The CALL 528 C# executor stays (no Rust caller now).
- Gate (2026-12-02, build 3616f8e21423): 7000-tick census (PLAYER_CENSUS, PLAYER_LIVE, ITEM_LIVE, ITEM_DEFAULTS_LIVE,
  RECIPE_LIVE, TILE_GRID_SHADOW, Kingdom_of_Hoodlums): item native 2880344 / managed 0 / failures 0, declined 0; player
  units all native, managed 0, failures 0 (per-unit lines in reports/run-server-238431.log), declined none; world md5 36be1e8e unchanged. 600-tick default
  and PLAYER_LIVE+ITEM_LIVE+TILE_GRID_SHADOW arms both md5 3c845d60b2ea = oracle/mybase.txt. Reached/unreached: the DD2
  gate branch runs only with DD2 ongoing (the dry sandbox at the run's world state: its census lines do not isolate it;
  covered by the unit test). Local-player pickup paths: unreached (myPlayer=255), left for the item client play test.
  cargo test -p terraria_rs: 1393 passed. cargo build --release ok. tools/build-server.sh errors=0.
- Next (ABI 39 part 2+): QuickBuff body (`player_buffs.rs` native over `QuickBuffEnv`; the Player's CALL stays until the
  hooks are packed), the `QuickMount` body (mount state, stays with the Player), loot bags `OpenBossBag` /
  `OpenFishingCrate` / `TryGettingDevArmor` (`loot.rs`, needs the `LootEnv` inputs packed), and the `CanPullItem`
  decision (service 7 to native `ItemSpace`).

### ABI 39 part 2 status (player inventory CALLs, Rust side, 2026-12-02, quiet mode)

- Registry blocker: resolved for the item-row entries. `NativeDefaults` (`item/world_native.rs`) is `pub(crate)` with
  `new(remix, fault)` and the `ItemLookups` and `InventoryEnv` impls (its presentation methods record a fault). The
  remix flag is the player input's `PLAYER_WORLD_REMIX` (no packing change); the registry count is the C# bridge's
  `trs_item_registry_set_count`, so the player pump has it in production.
- DONE, CALL 532 `ConsumeItem(3822, true, false)` in `PayDD2CrystalsBeforeUse` (`u14_gate` 235): native `consume_item`
  over rows 0..58, rows written back only when every lookup was answered. The managed CALL stays as the fallback (a
  fault or an error), counted, no failure. Tests: `dd2_payment_is_native_and_equals_consumeitem` (the pristine
  `ConsumeItem` loop with `SetDefaults(0)` as the reference; five inventories; remix on and off) and the updated
  `summon_check_and_dd2_payment` (DONE, no CALL).
- NOT SWITCHED, STOP AND REPORT (packing decision): CALL 749 `KillMeCoins`, 752 `KillMeDropItems`, 761
  `KillMeInventory58`. The KillMe entries (593..595, and 749..768 are their CALLs) are ABI 35 (`PLAYER_ENTRY_FIRST_ABI35`
  = 592), and `player_item_rows(entry)` gives them 0 item rows, so `ctx.items` is empty and `Player.inventory` is not in
  the pump. A native count, `GetItem` or `DropItems` needs the rows (inventory 0..58, armor 61..80, dyes 81..90, misc
  91..100) packed for those entries: a change to the per-entry row count that PlayerBridge packs. Not done here.
  Options for the coordinator: (a) pack 101 rows for the ABI 35 hurt entries (a PlayerBridge contract change); (b)
  keep the three CALLs until the KillMe body moves to an item-row entry. 752 also needs its item spawns (`NewItem`)
  and the `EquipmentLoadout` hook queued as ordered CALLs: `item/player_items.rs` `drop_items` has the native logic
  with a `DropEnv` (its `spawn_world_item` and `drop_loadouts` are not bridged yet; no caller in the crate).
- Gate (2026-12-02, commit 85b02ea, 7000 ticks, Kingdom_of_Hoodlums, the full PLAYER_CENSUS / PLAYER_LIVE / ITEM_DEFAULTS_LIVE /
  RECIPE_LIVE / ITEM_LIVE / TILE_GRID_SHADOW arms, ORACLE_WAIT_CAP=900; log reports/run-server-220585.log): player native
  710276, managed 0, failures 0, declined none; item native 2879967, managed 0, failures 0, declined 0; KillMe 593 reached
  (2 calls, native), KillMeDustExplosion 595 (82, native), Hurt 592 (332, native). PayDd2CrystalsBeforeUse 235 unreached
  in this run (DD2 not ongoing); covered by the unit test. World md5 36be1e8e unchanged. 600-tick default and the
  PLAYER_LIVE+ITEM_LIVE+TILE_GRID_SHADOW arms: both md5 3c845d60b2ea = oracle/mybase.txt. cargo test -p terraria_rs: 1394
  passed; cargo build --release ok; tools/build-server.sh errors=0.
- Next (ABI 39 part 3+): QuickBuff and QuickMount bodies native (the item choices are native; the mount and buff
  state stays with the Player), Heal and QuickMana bodies, the loot bag switches (`OpenBossBag`, `OpenFishingCrate`,
  `TryGettingDevArmor` over `loot.rs`), and the 749/752/761 decision above.

### ABI 39 part 3 status (KillMe inventory, Rust side, 2026-12-02, quiet mode)

- Packing (decision of 2026-12-02): `player_item_rows` gives Hurt, KillMe, KillMeForGood and KillMe_DustExplosion (592..=595)
  all 101 rows (`is_kill_me_item_entry`). The C# bridge reads the count from `trs_player_item_rows` (one source). Layout unchanged.
- DONE, KillMe coins (CALL 749 retired from the native path): `coins_owned` over rows 0..=58 (`Utils.CoinsCount`); the owner's
  lostCoins/lostCoinString write is the ordered side-effect CALL 849 (`KillMeSetLostCoins`). Tests: coin items and rows only.
- DONE in part, KillMe inventory[58] (CALL 761): `inventory_58_native` (GetItem ReturnItemFromSlot) native when no presentation
  side effect is needed (empty mouse slot, or no room); the owner's `Main.mouseItem` is ordered CALL 850. A pickup records
  the sound, logger and notice lookups as faults, so it declines to the managed CALL 761 (a test pins this). Not done: the
  pickup side effects (PlaySound 7/38, GetItemLogger.Add, the pickup notice) as ordered CALLs.
- NOT DONE: CALL 752 `DropItems` (`drop_items` in item/player_items.rs). The NewItem spawns (rng in some item types) and the
  `Loadouts` TryDroppingItems hook (its own rng draws and spawns) must run as ordered CALLs between native draws; that needs a
  resumable phase machine, not the synchronous `drop_items` with the current `DropEnv`.
- Gate (2026-12-02, build 52b7d3eca3ac, 7000 ticks, Kingdom_of_Hoodlums, the full live arms, ORACLE_WAIT_CAP=900; log
  reports/run-server-265184.log, out scratchpad gate-7000.txt): player native 709227, managed 0, failures 0, declined none;
  item native 2880344, managed 0, failures 0, declined 0; Hurt 592 332, KillMe 593 2, KillMeDustExplosion 595 82 (all native).
  World md5 36be1e8e. 600-tick default md5 3c845d60b2ea and PLAYER_LIVE+ITEM_LIVE+TILE_GRID_SHADOW arm 3c845d60b2ea =
  oracle/mybase.txt. One PLAYER_TIMING=1 run gave df4b1dd077f8 (not reproduced: two reruns of the timing and live arms gave
  3c845d60b2ea; cause not found). PLAYER_TIMING output is printed only by the client play test, so no per-update bridge
  time was measured in this session.
- Part 4 (done, see below). Next: QuickBuff and QuickMount bodies native, Heal/QuickMana, loot bag switches, CanPullItem service 7.

### ABI 39 part 4 status (DropItems machine, pickup effects, CALL space, Rust + C#, 2026-12-02, quiet mode)

- CALL space (D6, step 0, commit 04fa5af): `ITEM_CALL_BASE` moved 849 -> 2000 (849/850 were the player's KillMe CALLs).
  Test `player_and_item_call_ids_do_not_overlap` (item/pump.rs) scans the `PLAYER_CALL_*` literals of player.rs.
- DropItems (CALL 752 no longer yielded; commit 73603de): `drop_step` in `player/u37_hurt.rs`, phases 400..=499 of KillMe
  (entered from phase 11, returns to 12 through `extra[11]`). Native: the slot logic, the two velocity draws per stack
  (`Next(-20,21)`, `Next(-20,1)`), the reward resets (on a trial rng; CALL 854 when a native lookup faults). Ordered CALLs:
  851 `trashItem.TurnToAir()`, 852 `Item.NewItem` per stack (args x, y, w, h, type, stack, prefix; velocity in floats 0, 1),
  853 `Loadouts[i].TryDroppingItems` (one per loadout), 854 managed reward reset (fallback), 855 managed TurnToAir of one row
  (fallback). The host repacks `Main.rand` after each CALL, so the draws stay in pristine order. Tests: 4 (sequence, velocities
  against a parallel stream, final rows, gemsOnly, netMode 1).
- Pickup (761 no longer reached for a pickup; commit aac54fa): `NativeDefaults::recording` (item/world_native.rs) records
  PlaySound, GetItemLogger.Add, PopupText, NotifyItemPickup and LucyAxe in GetItem's order; `inventory_58_native` returns
  them with the row writes; kill_me phase 26 yields them as CALLs 856 (sound), 857 (logger, void or inventory), 858 (popup),
  859 (notify), 860 (Lucy axe). Popup and notify take their item from loose row 59 (set before the CALL). The rows are written
  after the effects, the mouse slot (58) last, then CALL 850 for the owner. A lookup with no native copy still declines to 761.
  Tests: 2 (order: sound, log, notify for a pickup into an empty inventory; coins take sound 38).
- Gate (2026-12-02, build de034bdccedf, 7000 ticks, Kingdom_of_Hoodlums, the full live arms, ORACLE_WAIT_CAP=900; log
  reports/run-server-280049.log, out scratchpad gate-7000.txt): player native 709519, managed 0, failures 0, declined none;
  item native 2879967, managed 0, failures 0, declined 0; Hurt 592 332, KillMe 593 2, KillMeDustExplosion 595 82 (all native,
  0 managed). World md5 36be1e8e. 600-tick default md5 3c845d60b2ea, PLAYER_LIVE+ITEM_LIVE+TILE_GRID_SHADOW arm 3c845d60b2ea
  = oracle/mybase.txt (one run each; the one-off md5 did not show).
- Next (ABI 39 part 5): QuickBuff and QuickMount bodies native, Heal/QuickMana, loot bag switches, CanPullItem service 7.

### ABI 39 part 5 status (Heal, Rust side, 2026-12-02, quiet mode)

- Heal (CALL 541) native: commit 02db363. The batbat life leech in `u16_melee.rs` (process_hit_against_npc phase 113, melee_hit_pvp
  phase 6) runs `heal_life` (statLife += 1, capped at statLifeMax2) natively; HealEffect(1, true) is an ordered CALL 526 only for
  the local player. HealEffect reads no life, so the add-then-cap before the CALL matches pristine. CALL 541 is no longer yielded
  from Rust (its C# executor stays). Test: `heal_life_adds_then_caps_like_pristine_heal`.
- QuickBuff and QuickMount: NOT wired to the pump. Their only callers are the radial quickbar in pristine `Player.Update`
  (25030-25360, cases 0..3: QuickMount, QuickHeal, QuickBuff, QuickMana). Rust does not port that section (CALL 143 has no Rust
  caller; the local UI service D_SERVICE_LOCAL_UI covers 27698-27740 only). `item/player_buffs.rs` `quick_buff` is native but has no
  caller outside its tests. Porting the bodies needs the radial section split out of the managed Update first (a unit-split,
  not a CALL-id change). Stopped here, not done.
- QuickMana (CALL 552): the body needs the void-bag branch (`bank4`), which no entry packs (`player_item_rows` gives 101 inventory
  rows, no bank). Also CheckMana (226) is unreached in the gate census. Not done; needs a decision on packing the void bag or a
  CALL for that branch.
- Gate (2026-12-02, build 7abb889107d8, 7000 ticks, Kingdom_of_Hoodlums, the full live arms, ORACLE_WAIT_CAP=900; log
  reports/run-server-288150.log, out scratchpad gate-7000-part5.txt): player native 710314, managed 0, failures 0, declined none;
  item native 2880344, managed 0, failures 0, declined 0; Hurt 592 332, KillMe 593 2, KillMeDustExplosion 595 82 (native, 0
  managed). CheckMana 226 unreached; the batbat heal condition was not observed in this run (covered by the unit test).
  World md5 36be1e8e. 600-tick default md5 3c845d60b2ea; PLAYER_LIVE+ITEM_LIVE+TILE_GRID_SHADOW arm 3c845d60b2ea = oracle/mybase.txt
  (logs reports/run-server-291087.log and reports/run-server-291278.log). cargo test -p terraria_rs: 1405 passed; release build
  ok; tools/build-server.sh errors=0.
- Next: QuickBuff and QuickMount need the radial section split out of managed Update (decision needed); QuickMana needs the
  void-bag packing decision; loot bag switches (OpenBossBag, OpenFishingCrate, TryGettingDevArmor) and CanPullItem service 7 remain.

### ABI 39 part 6a status (QuickMana native, Rust side, 2026-12-02, quiet mode)

- QuickMana (CALL 552) native for the inventory branch: commit ebc0fdf. The quick machine (`player/u14_gate.rs`,
  phases 300..=309 of the calling entry) runs inside CheckMana (226) and ItemCheck_ActuallyPayMana (224 phase 20 is now
  its continuation). Order as pristine: the precheck (pending inventory actions query, cursed, frozen/webbed/stoned,
  dead, manaPotionDelay), the inventory selection (`quick_mana_item`), CALL entry 224 TryStartUse, the mount dismount
  (CALL 169), sound presentation 214001 (`PlaySound(UseSound, position)`), CALL entry 228 for potions, CALL entry 229,
  CALL 538, the stack decrement and CALL 152 TurnToAir when empty.
- Void bag: no inventory candidate and CALL 554 `useVoidBag()` true falls back to the managed CALL 552 (documented
  fallback, not a failure; `bank4` is not packed).
- Gate fact `GATE_FACT_MOUNT_DISMOUNTS_ON_ITEM_USE` (1 << 16), computed natively from the mount snapshot:
  `Mount.DismountsOnItemUse` is true for mounts 55, 56, 61 only (pristine Mount.cs 2376, 2434, 2498). No bridge
  packing or PlayerRecord layout change.
- Tests: 6 quick-mana tests against the pristine trace (inventory potion, none, mana sickness, dismounting mount, void-bag
  fallback). `cargo test -p terraria_rs`: 1410 passed. Release build ok. `tools/build-server.sh`: errors=0 (a missing
  `using Terraria.Audio;` in PlayerUnit14Gate.cs was fixed before the build passed).
- Gate (2026-12-02, build 81574992b7b0, 7000 ticks, Kingdom_of_Hoodlums, full live arms, ORACLE_WAIT_CAP=900; log
  reports/run-server-308610.log, out scratchpad gate-7000-part6a): player native 709678, managed 0, failures 0, declined
  none; item native 2880363, managed 0, failures 0, declined 0; world md5 36be1e8e. CheckMana 226 and CALL 552 are not
  reached in this run (the auto-use from ItemCheck did not occur), so the live path is covered by the unit tests only.
- Arms: 600-tick default and PLAYER_LIVE=1 ITEM_LIVE=1 TILE_GRID_SHADOW=1 both md5 3c845d60b2ea, byte-identical to
  oracle/mybase.txt.
- Next (ABI 39 part 6b): loot bag method hooks (OpenBossBag, OpenFishingCrate, TryGettingDevArmor). QuickBuff and
  QuickMount stay managed until step 1 (user decision).

### ABI 39 part 6b status (loot bag hooks, live, 2026-12-02, quiet mode)

- Native run `trs_loot_run` (rust `item/loot_native.rs`): OpenBossBag, OpenFishingCrate, TryGettingDevArmor over the
  caller's rows, Main.rand and the flags; ordered effects (sound, log, popup, notify, Lucy axe, overflow spawn). An overflow
  spawn's own two velocity draws are simulated natively and checked against the managed `Item.RequestNewItem`. Coin-tail NPC
  values come back as `NEED_NPC` and the caller reruns. Commits 4a9e978 (native run and tests), 26c90c3 (LootBridge and
  rewriter mode `loot-live`), and the fix commit for the startup self-check and the 740-byte row.
- Hook: rewriter mode `loot-live` puts `if (LootBridge.Live && LootBridge.Run(this, kind, arg)) return;` on
  Player.OpenBossBag, OpenFishingCrate and TryGettingDevArmor (server tree). Gate flag `LOOT_LIVE=1` (in the run-config line).
- Self-check (`LOOT_SELFCHECK=1`, at startup from ItemBridge.StartupOnce): 22 cases (7 boss bags, 3 crates, dev armor, two
  seeds each), managed vs native on scratch players: items and Main.rand equal. Overflow is not exercised there (empty
  scratch inventory).
- Tests: 5 loot_native tests (coin-tail NPC retry, same seed same effects, unknown kind is a fault, overflow draws two values
  unless cached, every bag/crate/dev armor across flag sets). `cargo test -p terraria_rs`: 1415 passed. Release build ok.
  `tools/build-server.sh` and `tools/build-host.sh`: errors=0.
- Gate G1-G6 (2026-12-02, build 7e4406b05f10, log reports/run-server-341657.log, 7000 ticks, Kingdom_of_Hoodlums, full live
  arms with LOOT_LIVE=1 LOOT_SELFCHECK=1, ORACLE_WAIT_CAP=900):
  - G1 self-check: `[LOOT] self-check ok: cases=22 failures=0`.
  - G2 failures 0, managed 0, declined none (PLAYER and LOOT).
  - G3 world md5 36be1e8e (expected).
  - G4 600-tick arms, default and `PLAYER_LIVE=1 ITEM_LIVE=1 LOOT_LIVE=1 TILE_GRID_SHADOW=1`: both md5 3c845d60b2ea,
    equal to oracle/mybase.txt (logs reports/run-server-346736.log, reports/run-server-348363.log).
  - G5 layout check (Rust row 740 bytes, C# mirror Pack 4): ok.
  - G6 native=0 in the census: the bag hook is not reached (UI/local-player path). Covered by the self-check and unit tests
    and the item client play test.
- Documented exceptions: QuickBuff and QuickMount stay managed until step 1 (user decision). QuickMana void-bag hit falls
  back to CALL 552 (part 6a). CanPullItem is item service 7, an accepted read service. Overflow spawns in the live route are
  not exercised by the census.
- Open for the user (D8): variant ids 157 and 2623 refuse (fault, managed for that call).
- ABI 39: closed on the gate above, with the exceptions listed.

### ABI 41 status (chests and shops, Rust side, 2026-12-01, quiet mode)

- `item/chest.rs` (step 1, done): `IsEmpty`, `FillWithEmptyInstances`, `CloneWithSeparateItems`, `Resize`, and
  `AddItemToShop`. `Resize` names the slots that are `null` in pristine when `_itemsGotSet` is false (the Vec cannot hold
  null; the caller must treat them as absent). The sellback helper's count (`Main.shopSellbackHelper.Remove`) is an input.
  Tests: 3.
- SetupShop (step 2, done): `tools/gen-shop.py` (pristine Chest.cs, read only; `--check` is a fixed point) emits
  `item/shop_table.rs`: the body as op trees with typed atoms (69 `ShopAtom` reads of the player, the world, the NPCs and the
  bestiary report; 8 `ShopCall`s, two of them native: the inventory reads and `MainPlayerHasItem`). `item/shop.rs` runs it
  with C# typing: every value carries its type (bool; int as i32 with unchecked wrapping; long as i64; float as f32;
  double as f64), binary operators promote as C# does, assignments and atoms take C# implicit conversions, `(int)` of a
  long wraps. The kind of each atom and call is the one pristine declares (`atom_kind`, `call_kind`, found by
  `tools/gen-shop.py` from the declarations in the pristine tree; an ambiguous member is a generator error). No 64-bit
  limit remains.
  Stock rows: `Stock` is `SetDefaults` (resets the two fields outside the record, as ResetStats does), `CustomPrice` and
  `SpecialCurrency` are side vectors, `isAShopItem` is the record's flag. Tests: 10 (the typing ones: an int sum wraps and
  a long sum does not, `int.MinValue / -1` overflows, f32 keeps its width, the declared kinds).
  The inputs the production bridge must provide: every `ShopAtom` and `ShopCall` variant (listed in the generated file),
  the travel shop item (`Main.travelShop[j]`), and `CustomCurrencyID.DefenderMedals` (a runtime id).
- Previously listed (now step 2 above): `SetupShop(type)` (Chest.cs 1354-3546, about 2,190 lines, 649 `SetDefaults`). Its grammar: `array[num].
  SetDefaults(id); num++` stock rows, `shopCustomPrice` and `shopSpecialCurrency` (not in the record: the shop row carries
  them), `if` and `else if` on flags (`Main.hardMode`, the moon phase, the bosses, zones, `HasItem`), float compares on
  `bestiaryProgressReport.CompletionPercent` and on positions, a 64-bit coin total over the inventory, `while` loops with a
  counter, and `Item.buyPrice(...)`. The generator to write: `tools/gen-shop.py` with typed atoms (int, long, float) and an
  input enum for each player, world and NPC read; same rules as gen-loot (any unknown construct is an error).
- SetupTravelShop (step 2, done, Rust side, quiet mode): `tools/gen-travel-shop.py` (pristine Chest.cs, read only; `--check`
  is a fixed point) emits `item/travel_shop_table.rs`: `SetupTravelShop_GetItem` (66 `RollLuck` draws) and
  `_GetPainting` (31) as statement trees (`if`, `it = N`, `it = N + Main.rand.Next(M)`, `return`), conditions as `And`/`Or`/
  `Not` with C#'s short-circuit order, the world flags as a `TravelWorld` (each checked to be a pristine bool), and
  `_AddToShop`'s extra rows and 3637 switch as data. `item/travel_shop.rs` is native: the main body, `CanAddItemToShop`,
  `AdjustSlotRarities` (six ifs, hand-ported), `AddToShop`'s steps, `Luck.RollLuck` over a `TravelRng` (Main.rand, the same
  draws as `spawn_kit::roll_luck`). Inputs: `TravelRng`, `luck` (the luck of `Player.GetPlayerWithHighestLuck()`), the
  `TravelWorld`, and the `shop` slice (`Main.travelShop`, `TRAVEL_SHOP_MAX_SLOTS` = 40, Main.cs 1854). Not native: nothing
  in the travel shop body. Tests: 15 (the draw traces of the tables against the counts of pristine, the return and gate
  rules, the 3637 rule, `AdjustSlotRarities`, luck biasing, one fixed-seed stock pinned as this port's run).
- Bestiary helpers (step 3, done, Rust side, quiet mode): `item/bestiary.rs`. `BestiaryGirl_IsFairyTorchAvailable` (Chest.cs
  3547-3562, logic over the unlock states) is native: 585, 584, 583 in that order, the first undiscovered entry ends the
  check. `DidDiscoverBestiaryEntry` (3564-3567) is split: the managed registry lookup
  (`Main.BestiaryDB.FindEntryByNPCID(id).UIInfoProvider.GetEntryUICollectionInfo().UnlockState`) is the env input
  `BestiaryEnv::unlock_state` (a missing entry is `BestiaryError::NoEntry`, the C# NullReferenceException), and the
  comparison `UnlockState > NotKnownAtAll` is native (`BestiaryUnlockState` in the enum's order). The shop reads the
  fairy torch through this (`ShopEnv: BestiaryEnv`; `ShopCall::BestiaryGirlIsFairyTorchAvailable` is native, not an env
  call). Not native: the registry lookup only. Tests: 5 in `bestiary`, 1 in `shop` (type 23's 4776 row follows the bestiary).
- Tests: chest 3 new; the full suite is in the commit message.
- ABI 41 part 1 (2026-12-02, commit d13e1a1): `item/shop_native.rs` exports `trs_shop_setup` (packed `ShopInputC`: atoms by `ShopAtom` slot, bestiary bytes 585/584/583, full dye tables, NPC presence, town NPCs for the pylon check, `Main.travelShop`), `trs_travel_shop_setup` (Main.rand in/out, TsFlag bytes), `trs_chest_is_empty`, `trs_chest_fill_with_empty`. A packed lookup outside its array fails the run. Tests: 9 new, 37 in shop; full suite 1459 passed. Not yet: the C# packer (generate it from `tools/gen-shop.py`'s atom paths), ShopBridge, `shops-live` rewriter mode, the sweep, the gate. ABI 41 is not closed.
- ABI 41 part 2 (2026-12-02, commits 6336058 packer, 5f524f7 ShopBridge, dc4c6a8 rewriter `shops-live`): `tools/gen-shop.py`
  records each atom's C# read and emits `csharp/common/PortDiag/ShopPack.g.cs` (69 atoms in ShopAtom order, NPC and
  inventory presence, town NPCs, bestiary bytes); `tools/gen-travel-shop.py` emits `TravelShopPack.g.cs` (20 flags in TsFlag
  order). `ShopBridge.cs`: layout and atom-name check (`trs_shop_layout`, `trs_shop_atom_name`), `TrySetupShop`,
  `TrySetupTravelShop`, `TryChestIsEmpty`, `TryFillWithEmpty`; failures run managed and are counted. The rewriter applied
  four guards to the server tree (`reports/` build is current). Smoke: 600 ticks with SHOPS_LIVE=1 is clean (layout
  self-check prints, world md5 36be1e8e), but no shop was built in 600 ticks, so no native shop has run yet.
  Not done: step 4 (`SHOPS_SWEEP`: every shop type over the world and flag combos, and travel over seeds, managed against
  native, items/stacks/prices/order and RNG position), the 7000-tick gate, the 600-tick md5 gates, and the G1-G6 table.
  ABI 41 is not closed.

### D7 and D8 decided (2026-12-01, user)

- D7 (drop database as data, ABI 40 unit 53): decided. Port now as generated data plus native evaluation.
- D8 (variants as data, ABI 36 unit 43): decided. Step 1 done (Rust side): `tools/gen-item-defaults.py` emits
  `item/variant_table.rs` (the 25 `AddVariant` rows, 5 variant ids, 4 condition ids, from pristine `ItemVariants.cs`);
  `item/variants.rs` is the lookup and `SelectVariant`/`HasVariant` rule; `item/defaults.rs` evaluates `Variant ==`
  against the chosen id, `DefaultsEnv::variant_condition` answers the four world conditions, and
  `apply_defaults_with_variant` takes the explicit variant argument and returns the chosen id. The variant is not in the
  record (the bridge maps the id to the managed `ItemVariant`). The `Main.infectedSeed` flag is now an input too
  (`DefaultsEnv::infected_seed`), so the strict run has no Raw statement left: 6,195 of 6,195 types accepted.
  cargo test 1312 passed. Live checks pending (C#): the bridge's `variant_condition` answers `Main.remixWorld`,
  `Main.getGoodWorld`, `SpecialSeedFeatures.Mechdusa`, `Main.skyblockWorld`.

### ABI 36 step 1b: defaults integration and the defaults sweep (2026-12-01, live)

- Record: `ItemRecord` has the native-only extension slot `ext` (I36-002, done; 106 fields, 262 bytes; ABI 36).
- Rust: `item/defaults_env.rs` is the production `DefaultsEnv`: the registry tables are pushed once
  (`trs_item_env_set`: item count, `Main.projHook`, the two dye lookups, `ItemID.Sets.IsAMaterial`), the world
  conditions and `Main.infectedSeed` come per call (`trs_item_set_defaults`, record in and out, returns the variant
  id and the sound name). A lookup outside a table is `ERR_ENV_RANGE`, not a default.
- `IsAMaterial` is a run-time set (Recipe.cs `UpdateWhichItemsAreMaterials`), so it is an env input, not a literal set.
- C#: `csharp/common/PortDiag/ItemDefaultsBridge.cs` (the production bridge: pack, native run, apply, variant and
  sound mapping) and `ItemDefaultsSweep.cs` (every type 1..6195, managed `SetDefaults` against the bridge; record,
  variant and sound compared). The sweep runs from `ItemRecordBridge.SelfCheck` when `ITEM_DEFAULTS_SWEEP=1`.
- Generator bugs found by the sweep, fixed (they were silent before):
  1. A switch's case labels were matched at the top-level depth only, so every nested switch (3 tabs) had no cases
     and its bodies were dropped (`case 2199` of SetDefaults3 had width 12 instead of 18).
  2. `break;` inside a case body was a no-op, so `if (...) { break; }` in a default branch fell through to the next
     `goto case` (type 3873 read `shoot = 1136`). `break` is now `DefaultOp::Break`.
  The reverse recipe count moved from 239 to 311 (`recipe.rs` pins it).
- Result, live (Kingdom_of_Hoodlums sandbox world, PLAYER_LIVE=1, 600 ticks): `[ITEM] defaults sweep: types 6195,
  errors 0, mismatches 0`; the 600-tick arm equals `oracle/mybase.txt`. The sweep does not cover the explicit-variant
  path or a world with the variant conditions on (the sandbox world has none of them).
- Not done for ABI 36: the production `SetDefaults` hook (rewriter, `Item.SetDefaults`), the item pump and
  `ItemCalls.cs`, the item count replacement in `player/u14_gate.rs` and `npc/ai_001.rs`, the prefix, value and stack
  sweeps, and the census phases.

### ABI 36 step 1c: colour writes native, item count from the registry (2026-12-02, live, commit a7765ab)

- The 18 colour-writing types run native. `ColorValue` is an output of the run (default, literal `new Color(r,g,b,a)`,
  or a local-player colour `hairColor`/`pantsColor`/`shirtColor`/`skinColor` that the bridge reads as a managed input).
  The C# bridge sets `item.color` after applying the record, in both the live and the sweep routes.
- Correction (coordinator, 2026-12-02): the count is a runtime value, not a compile-time constant (mod-readiness rule 1). `item/registry.rs`
  holds `ItemID.Count`, set once by `trs_item_registry_set_count` when `Rust.Available()` brings the bridge up (ABI 37). The defaults
  export checks each call's count against it; `player/u14_gate.rs` (ammo sets) and `npc/ai_001.rs` (voice items) read it, and an unset
  registry is an error. The generated `VANILLA_ITEM_COUNT` is `cfg(test)` only. Gate re-run on `6144543`: default = mybase; live 57,931
  native, 0 managed, = mybase; shadow 51,870 calls, 0 mismatches; sweep 6,195, 0/0.
- Gate evidence (build of `a7765ab`, Kingdom_of_Hoodlums, 600 ticks): default arm = `oracle/mybase.txt` (md5 `3c845d60...`);
  shadow arm `ITEM_DEFAULTS_SHADOW=1`: 51,862 calls, 0 mismatches, 0 refused; live arm `ITEM_DEFAULTS_LIVE=1 PLAYER_LIVE=1`:
  57,934 native, **0 managed**, 0 errors, = `mybase`; defaults sweep 6,195 types, 0 errors, 0 mismatches (both in the live arm).
  cargo test 1320 passed; release build; `tools/build-server.sh` and `tools/build-host.sh` csc errors=0.
- Still open for ABI 36 (step 2): the prefix, value and stack sweeps need exports (only `trs_item_set_defaults` is exported
  today; `item/prefix.rs`, `value.rs`, `stacking.rs` have no FFI yet); the census phases; the 7,000-tick census; the Player
  play test with the item path live; per-update timing; the ABI 36 gate table.

### ABI 36 step 1d: the startup failure, sweeps live (2026-12-02, live)

- Diagnosis of the 08:15 failure (`reports/player-playtest-auto-20261202-081501`): not the sweeps. Steam was not running at
  launch; the client's `AchievementManager` calls `SteamUser.GetSteamID()` unconditionally, so `Main.Initialize` throws
  "Steamworks is not initialized" (`runtime/client-crashlog.txt`, 12/2/2026 8:15:20 AM). The sweeps are off the startup path
  until `PlayerBridge.Ready` (the self-check), and both pass on the client when Steam is up.
- Fix: `tools/run-player-playtest-auto.sh` refuses to start when `pgrep -x steam` finds no Steam (exit 2, guard-failure.txt).
- Evidence (Steam running): `ITEM_DEFAULTS_SWEEP=1` alone (`...095540-diagA`): types 6195, errors 0, mismatches 0, exit 0;
  `ITEM_VALUE_SWEEP=1` alone (`...095627-diagB`): price, store, canStack, tryAddStack, prefix multipliers 0 mismatches, exit 0;
  the automated play test with `ITEM_DEFAULTS_LIVE=1 ITEM_DEFAULTS_SWEEP=1 ITEM_VALUE_SWEEP=1` (`...095755-live-sweeps`): PASS, exit 0,
  `[ITEM] defaults sweep: types 6195, errors 0, mismatches 0`, player native=1353206 managed=0 failures=0 ready=1.
- Server census with the three flags and `PLAYER_CENSUS=1 PLAYER_LIVE=1 ORACLE_WAIT_CAP=900`, 7000 ticks (run-config
  `build=22bfdf9a21ae ticks=7000 slot=serial`): layout ok, record and ItemRecord self-checks same, pump self-check ok, defaults
  sweep 6195 / 0 errors / 0 mismatches, value sweeps 0 mismatches, `live=1 phases=48/48 nativeCalls=709196 managedCalls=0
  failures=0`, declined none, ready=1. The 600-tick arms against `oracle/mybase.txt` are not part of this step's evidence.

### ABI 36 gate table and steps 2a-2e (2026-12-02, live)

- 2a, 600-tick arms (Kingdom_of_Hoodlums, serial): default arm with `ITEM_DEFAULTS_LIVE=1` and the PLAYER_LIVE arm with
  `ITEM_DEFAULTS_LIVE=1 PLAYER_LIVE=1`: both byte-identical to `oracle/mybase.txt` (md5 `3c845d60`). Default arm: 51,733 live
  defaults calls, 0 managed, 0 errors. PLAYER_LIVE arm: 58,293 native player calls, 0 managed, 0 failures, ready=1, 51,739
  defaults calls. No rerun needed (the default arm did not flake).
- 2b, timing (`ITEM_TIMING=1`, commit 6574f6d): the live route (native run and apply) takes 304 ms over the 600-tick arm,
  51,740 calls, 5.88 us per call. Most of the calls are start-up (ContentSamples), so this is the arm's average of about
  0.5 ms per tick, not a per-update figure. The per-update share would need a tick-level timer; not done.
- 2c, Item.Prefix (commit eebfd31): `trs_item_prefix` (the RNG state passed in and returned) and `ItemPrefixSweep`. Prefix
  sweep: 1,263,780 cases over every type, the wants 0, -1..-4 and every explicit prefix, two RNG states; 178,972 applied;
  0 errors, 0 mismatches (return, top-tier flag, record, RNG state). Rarity sweep: 161,408 cases (rare -12..13 on every 97th
  type, every explicit prefix), 42,874 applied; 0 errors, 0 mismatches. The 600-tick arm with the sweep is byte-identical.
- 2d, I36-002 (verification, no code change): `tools/gen-item-record.py --check` reports the record unchanged (106 fields,
  262 bytes); `trs_item_record_layout` matches `sizeof(NativeItemRecord)` and the field count at start-up; the record
  self-check (round trip and the per-field mapping) passes in every live run. `ext` is native-only, so Pack and Apply do not
  carry it by design.
- 2e, gate table (ABI 36):

| Gate | Requirement | Evidence | State |
|---|---|---|---|
| G1 | Admitted, no `DECLINED` or `NOT_ADMITTED` | defaults hook: managed 0, errors 0, shadow refused 0 (2a); the prefix export is admitted for every want | pass |
| G2 | CALLs only for side effects; no CALL that runs a whole Item body managed | `SetDefaults` and `prefix_item` run whole-method native; no CALL carries an Item body | pass (ABI 36 entries) |
| G3 | Census 7000 ticks: native > 0, failures 0, declined none, managed 0 | step 1: player census native 709,196, managed 0, failures 0, declined none (`reports/run-server-42716.log`) | pass for the player entries; item census phases pending (ABI 37-39) |
| G4 | 600-tick arms equal `oracle/mybase.txt` | 2a: default, PLAYER_LIVE, timed and prefix-sweep arms identical | pass |
| G5 | Tier B sweeps | defaults 6195/0/0; price 2940, store 24, canStack 625, tryAddStack 480, prefix multipliers 14544: 0 mismatches; prefix 1,263,780 and rarity 161,408: 0 mismatches | pass for these; not yet: the explicit-variant path and the world variant conditions (the sandbox world has none), the stack grid beyond TryAddStack's 480 cases |
| G6 | Registry count, no compile-time count in ABI 36 | `ITEM_ID_COUNT` replaced by the registry (step 1c); the prefix sweep reads `PrefixID.Count` and `ItemID.Count` at run time | pass |

ABI 36 gate status: G1, G2 (ABI 36 entries), G4, G6 pass; G3 passes for the player entries and waits for the item phases;
G5 passes for the listed sweeps, the variant path and the wider stack grid remain. The item phases and the bool? override
tables are ABI 37-38 work. The gate is not closed in full until those rows are done.

### Generator audit (step 0, 2026-12-01)

- The same bug class (nested switch dropped, `break` in a case body) checked in the three other generators:
  - `gen-loot.py`, `gen-shop.py`: token-based parsers (`switch()` reads case labels from the token stream at any depth;
    a body that does not end in a jump raises `Unsupported("case body falls through")`, so no label is dropped silently).
    Their interpreters propagate `break` through `Ctrl::Break` and the switch consumes it.
  - Counts against pristine (case labels, nested included): `Chest.cs` SetupShop 1354-3546: 39 labels, shop table 39.
    `Player.cs` OpenBossBag (702 lines, 60 labels, 3 defaults), OpenFishingCrate (1285 lines, 189), TryGettingDevArmor
    (142 lines, 21): 270 labels, loot table 270.
  - `gen-travel-shop.py` checks its 3637 switch shape and raises on any other form (no switch-label parser).
- Result: no change needed. The counts above are the audit, recorded here; they are not a regression test yet.

## ABI 37 integration gate (2026-12-02, live)

Recipes: the book (3,292 table rows plus 311 reverse recipes = 3,603) goes live through the native book, with the
sweep against managed.

| Step | Scope | State |
|---|---|---|
| 37.1 FFI | `item/recipe_export.rs`: `trs_recipe_count`, `trs_recipe_get` (row by index, `RecipeOut`); the book reads the registry count (`RecipeEnv` no longer hard-codes 6196; tests set the vanilla count) | done; cargo test 1325 passed |
| 37.2 sweep | `csharp/common/PortDiag/RecipeSweep.cs` (from `ItemRecordBridge.SelfCheck`, `RECIPE_SWEEP=1`): every managed `Main.recipe[i]` against the native row: result, ingredients in order, accepted groups, station, the eleven flags, shimmer results | done: rows 3,603 (managed 3,603, native 3,603), mismatches 0 (`reports/run-server-115390.log`) |
| 37.3 live populate | `RecipeBridge.cs` (`Populate`, `RECIPE_LIVE=1`); rewriter mode `recipe-live` (`SetupRecipes` jumps after `SetupTileInheritance();` to `RecipePost:`, so the reverse calls are skipped and the pristine post-steps run managed) | done: `[RECIPE] live: populated 3603 rows natively`, sweep 0 mismatches over the populated rows |
| 37.4 600-tick arms | default with `RECIPE_LIVE=1 RECIPE_SWEEP=1`; `PLAYER_LIVE=1` with the same flags | both `3c845d60b2ea` = `oracle/mybase.txt` |
| 37.5 census | `RECIPE_LIVE=1 RECIPE_SWEEP=1 PLAYER_CENSUS=1 PLAYER_LIVE=1 ORACLE_WAIT_CAP=900`, 7,000 ticks (`reports/run-server-116417.log`) | 48/48 phases, failures 0, managed 0, declined none, ready=1, self-checks ok (player record, item record, recipe sweep) |

Not in this gate (open, ABI 37 part 2): the availability route (`Recipe.UpdateRecipeList`, `CollectedEnoughItemsToCraft`,
`HowManyTimesCanRecipeBeCrafted`) runs only in the client's crafting UI (`Main.cs` 42602, `NewCraftingUI.cs` 591), so the
headless census cannot reach it; it needs the client play test. The derived sets (quick lookups, materials, crafted maps,
`ShimmerTransforms.RecipeSets`) are still computed managed over the populated rows; the Rust derived sets are checked by
the unit tests only. The crafting UI, the guide item and `ToString` stay managed.

## ABI 38 integration, part 1 (2026-12-02): the Rust side (rework of 76e93d5 to the pump, D6)

**Decision (user, 2026-12-02): D6 accepted for world items.** The synchronous `WorldEnv` C function-pointer table of
76e93d5 (`WorldEnvVtable`) is replaced by the resumable item pump. The D6 design note ("deviates from D6") is withdrawn.

Pump design (ABI 38):

- Entry ids: unit 49 (`world_item_physics`) and unit 50 (`world_item_owner`) are item units 43+ (D6), so the item entries
  start at `43 * 16 = 688`; the player's entries end at 687. Item CALLs own their id space from 2000 (ABI 39 part 4: moved from 849, which clashed with the player's 849/850; the player's CALL space
  ends at 999). Both are numbered in `item/pump.rs`.
- Entry points: `trs_item_update_start(args, world, input, rng, items, item_count, state_out, command_out)`,
  `trs_item_update_resume(state, host, ...)`, `trs_item_update_route(entry)`. `ItemState` (repr C) holds `version`, `phase`,
  `waiting`, the RNG, the `WorldItemC` mirror, the slot lock and scratch, as `PlayerState` does. A command that is not
  DONE sets `waiting`; a resume with `waiting == DONE` is `BAD_STATE`.
- Commands are `NpcCommand`-shaped and reuse the NPC kinds the player pump reuses: 0 DONE, 11 PRESENTATION (dust, sound
  style, light: each one draws `Main.rand` in managed code, so the stream must interleave), 14 SOUND, 15 NET_SEND (`SyncItem`,
  `SlotFreed`, `OwnerToServer`, `Reserve`), 19 SERVICE (`MonsterPickupsSpecial`, `MonsterPickupsMoney`, `GetShimmered`,
  `VisualEffects`, the owner's player reads that need managed state), 20 CALL (the item CALLs in `ItemCalls.cs`: spawn
  shimmered item, `WorldItem` set-defaults on a managed-only type, NPC strikes and kills of voodoo, `SpawnWof`, `ReleaseNpc`,
  shimmer transforms). Yields are only at managed-facing effects and services; reads come from the packed input.
- Pristine throws: an item CALL that must throw (`WorldItem` assertions) follows the CALL 630 rule: the host throws the
  pristine exception after the native state is applied; no managed exception crosses the native boundary.
- Packing: the item table (`Main.item`) is packed once per tick and shared by every item entry of that tick; each resume
  repacks only what the last command changed (the host's dirty rows). The tile reads are answered from a packed
  input struct (a new `ItemWorldInput`, to be designed at step 1; whether it reuses the player's tile grid is open).
  No per-item repack of all 400 slots.
- Phases: `update_item` is split at its yields. Phase numbers are per step (`0..=999` the body, `1000..` the shimmer and
  owner segments, as `buffs_chain` does for `UpdateBuffs`). A sub-function with no managed-facing call stays synchronous.

Status of this rework: the design is decided and recorded here. The `WorldEnv` trait and the synchronous physics stay as
the tested reference (`item/world.rs`, `world_owner.rs`, `world_shimmer.rs`, `world_voodoo.rs`); the pump is the production
route over them. `world_ffi.rs` (the vtable) is replaced, not kept as a second route.

- Done before the rework: `world_ffi.rs` mirrors (`WorldItemC`, `PlayerPickupC`, `EffectC`) and the effect round-trip test
  (16 variants), reused by the pump. cargo test item: 171 passed at 76e93d5.
- Step 1, done (2026-12-02, `item/pump.rs`): `ItemState` (repr C: version, phase, waiting, entry, steps, slot lock,
  scratch, `scratch_f`, the native RNG, the `WorldItemC` mirror), `ItemHostResult`, `ItemCommand` (the NPC kinds 0, 11, 14,
  15, 19, 20), `start` / `resume` (generic over `WorldEnv + ItemStream`), `route_unit`, `layout_sizes`. Ids:
  `item_entry(unit, n) = unit * 16`, `ITEM_ENTRY_UPDATE_ITEM` = 784 (unit 49), units 43-50 from 688, `ITEM_CALL_BASE` = 2000 (was 849; moved in ABI 39 part 4).
  Services: monster pickups (special, money), get_shimmered (id reserved), visual effects. Error codes -1, -3, -4, -5, -6,
  -8 (`ITEM_ERR_UNSUPPORTED`), and the physics' `-200 - k`.
  - `update_item` is a phase machine: HEAD (slot lock, active, gravity, shimmer, combining) yields SERVICE special, then
    money (expert coins), then BODY (move, wish set, lava death, in-world, despawn) yields SERVICE visual, then the counters
    and DONE. The physics segments are the same functions as `update_item` (now `pub(super)`).
  - A managed-facing call the phases do not split (wet or lava transitions, shimmer, despawn effects, net messages,
    `get_shimmered`, the tile section request) is trapped by `Guard`: the step fails with `ITEM_ERR_UNSUPPORTED` and
    commits nothing. The table and `Main.rand` must then come from the caller's pre-tick copy.
  - Tests: a falling drop through the pump equals the direct run tick by tick (table, RNG stream, visual draws, with the
    visual service drawing `Main.rand` between physics steps); the lava drop with no managed effect equals the direct run;
    wet and shimmered drops return `UNSUPPORTED`; resume at DONE is `BAD_STATE`; an inactive slot is DONE at start; layout
    and ids pinned. cargo test -p terraria_rs: 1338 passed.
  - `world_ffi.rs`: the `WorldEnvVtable` export (`trs_world_item_update`) and its forwarders are retired. Kept: the mirror
    types, the effect codec and its round-trip tests, the error codes.
- Step 1b and 1c, partial (2026-12-02, `item/pump.rs`, `world.rs`, `world_ffi.rs`; cargo test -p terraria_rs: 1346 passed):
  - 1c done: SlotFreed (`slot_lock` reaching 0) is a NET_SEND yield (`net_send` / `net_command_effect`: ints[0] the
    `EFFECT_*` kind, ints[1..5] its ints, floats[0..3] its floats). The rest of HEAD runs after the host sends it
    (`head_rest`, phase 4). Off-server the lock is still `SlotLockOffServer`.
  - Dirty rows: `ItemRowSet` (7 words, 400 rows, `world.rs`). `try_combining_into_nearby_items` returns the rows it
    merged into; `ItemState::dirty` collects them and the item's own row, marked at DONE. The host writes back only those
    rows. Tests: a falling drop marks row 0; a merged stack marks its row; changed rows are a subset of the marked rows.
  - `ItemWorldInput` (repr C, 72 bytes, `world_ffi.rs`): the per-tick scalars of `WorldEnv` (net mode, my player, max
    tiles, game update count, day rate, both spawns, max raining, `ITEM_WORLD_*` flags). Tile reads are NOT packed: they are
    per cell, and they come from the native tile grid, the one the player and NPC reads use.
  - `trs_item_layout(out, cap)` exports the six sizes (ItemCommand 68, ItemState, ItemHostResult, WorldItemC,
    ItemWorldInput 72, ItemRowSet 56); pinned in tests with a null and a short-buffer refusal.
  - Step 1b, done (2026-12-02, `item/world_native.rs`, `pump.rs`, `world.rs`, `world_ffi.rs`, `tile_grid.rs`; cargo test
    -p terraria_rs: 1353 passed, item 193):
    - `ItemTable` (world.rs): the physics reads rows with `peek` (a cheap probe), `get` (converts one row) and `set`. A
      slice and a `Vec` are tables; `ItemRowView` (world_ffi.rs) is the packed one over the `WorldItemC` rows. Combining
      and the shimmer scan convert only the active rows. `update_item`, the pump and the exports are generic over it.
    - `NativeItemEnv<M: ManagedBodies>` (world_native.rs) is the production `WorldEnv`: tile reads from the native grid
      (`tile_grid.rs` wrappers `item_tile_cell`, `item_tile_collision`, `item_slope_collision`, `item_wet_collision`,
      `item_lava_collision`, `item_conveyor_near`), the scalars from `ItemWorldInput`, `Main.rand` as the native stream.
      `tile_loaded` is "present"; `tile_shimmer` is liquid > 0 with liquid kind 3. `conveyor_belt` is native when no
      conveyor is within one tile of the item (else it traps). `M` is the managed bodies; production uses `NoManagedBodies`.
    - Anything with no native answer records a fault and the step commits nothing (`ItemStream::fault`, checked in
      `step`): managed reads (`can_shimmer`, `set_defaults` (so `turn_to_air` traps: a combining merge that empties a
      stack, despawn), `closest_player`, the player and hopper and pending-transfer reads, the NPC reads, the
      `ItemLookups` registry arrays), `wall_allows_wind` and `surface_for_atmospherics` (rain only), `effect` (every net
      message except SlotFreed, the shimmer and spawn effects), and a conveyor under the item. Missing or mismatched grid:
      `ITEM_ERR_GRID` (-9). `ITEM_ERR_PANIC` (-7) is a caught panic.
    - Exports: `trs_item_update_start(args, input, rng, items, item_count, state_out, command_out)` (args.kind the entry,
      args.ints[0] the slot, args.ints[1] the slot lock; the `world` argument of the sketch above is the native grid and
      needs no pointer), `trs_item_update_resume(state, host, input, items, item_count, state_out, command_out)`,
      `trs_item_update_route(entry)` (1 for 784 only). `items` must be exactly 400 rows (`ITEM_TABLE_ROWS`). On an error
      nothing is written to `state_out`/`command_out`; the host restores the rows and `Main.rand` from its pre-tick copy.
      The physics takes its item out of its row for the whole update (the row is air until DONE, as in the pump).
    - Tests: the export round trip (start, the SPECIAL and VISUAL services, resume, DONE, six ticks) equals the direct
      `update_item` run on the same env (rows, the stream, the fault) for a falling drop on a 64 x 100 native grid; a
      merge changes row 1 and the changed rows are a subset of the dirty rows; a wet drop is refused (-8); no grid is -9;
      refusals (null pointers, a 399-row table, entry 785, slot -1 and 400, a DONE resume, a state of another version)
      write nothing.
    - Not in 1b: the item CALLs and the managed reads above (step 2 and after), so the production env traps them; the
      host side (`ItemBridge.cs`) is not written.
  - Step 2a, done (2026-12-02, `item/world.rs`, `pump.rs`, `world_native.rs`; cargo test -p terraria_rs: 1356 passed):
    - Wet and lava transitions: `move_in_world` is split into `move_in_world_to_wet` (up to the transition, returns its
      `Presentation`) and `move_in_world_after_wet`; the synchronous path is unchanged (`env.effect` between them). The pump
      yields a PRESENTATION command (`presentation_command`, `ints[0]` the `EFFECT_*` kind) and resumes in
      `PH_WET_ENTER_DONE` / `PH_WET_EXIT_DONE` (`body_after_wet`: wish, lava death, world check, despawn, then VISUAL). A
      lava drop is a `WetEnter { lava: true }`. The host runs the presentation; the native stream is exported before and
      imported after (as for every command).
    - `NativeItemEnv::effect` runs a presentation through `ManagedBodies::presentation` (the direct run's managed body; the
      production bodies refuse it). Other effects still trap.
    - Tests: a wet drop and a lava drop (rare 1, so no lava death) through the export equal the direct run tick by tick
      (rows, stream, dirty rows) and yield SPECIAL, PRESENTATION, VISUAL in order; the pump-level FakeEnv runs match
      (table, stream, recorded effects). Items: 1356 passed.
    - Not done: `set_defaults` is NOT native yet. `SetDefaults(0)` (TurnToAir) reads `IsAMaterial`, `Main.projHook` and the
      two dye lookups on every run (`NativeDefaults` refuses them and the item count and remix flag are native). The
      merge that empties a stack is therefore refused (-8, nothing committed), not run. Blocked on native tables for those
      four arrays (generated from pristine, a data step). `ItemLookups` (`proj_hook`, `vanity_pet`, `light_pet`) have the
      same gap, reached only for items with a projectile or a buff.
    - Not done: despawn through the pump. `DespawnIfMeetingConditions` needs its presentations and the `SyncItem` net
      message as yields, and `turn_to_air` (above).
  - Remaining for step 2 (the next increment): the shimmer and voodoo phases (`world_shimmer`: `rand(30)`, sparkle,
    `GetShimmered` as a SERVICE, the spawn-shimmered effect; `world_voodoo`: the rand and the strikes); the native
    `IsAMaterial`, `projHook` and dye tables (then `set_defaults` and the `ItemLookups` reads run natively); the
    `SyncItem` and spawn net effects and the despawn phases; `closest_player` and `FindOwner` reads; the NPC reads;
    `conveyor_belt` neighbourhood; `wall_allows_wind` and `surface_for_atmospherics` (rain); `ItemBridge.cs` (not written).
  (3) The owner's `FindOwner` phases; (4) `ItemCalls.cs` and `ItemBridge.cs` (the packed input, the host result, the dirty
  rows, the `Main.rand` handoff); (5) the rewriter hook on `WorldItem.UpdateItem` (new mode `item-live`); (6) the census
  phases and the per-tick compare; (7) timing (`ITEM_TIMING`) before the census.

## Rust side: status and integration checklist (2026-12-01, quiet mode)

Rust side of ABIs 36-41 is done except where a row below says otherwise. cargo test: 1307 passed. Every commit of this
module is marked "live checks pending (quiet mode)"; the pending checks are at the end of this file.

### ABI status (Rust side)

| ABI | Units | Rust side (files in `rust/crates/terraria_rs/src/item/`) | Left for the integration |
|---|---|---|---|
| 36 | 43-46 | `defaults_table.rs` (generated) and `defaults.rs` (dispatch, post-steps); `prefix.rs` and `prefix_table.rs`; `value.rs` (buy, sell, store value, rarity); `stacking.rs` (merge, ammo, equip, passive stacking) | I36-002 ext slot (C#), I36-006 sweeps and the item pump; `NewItem` and the spawn caches (below) |
| 37 | 47, 48 | `recipe_table.rs` (generated, 3,292 rows), `recipe.rs` (reverse recipes, quick lookups, derived sets), `recipe_avail.rs` (availability, craftable, environment conditions, chest counts), `recipe_shimmer.rs` (equivalents, decraft) | sweeps (recipes); the crafting UI and guide item stay managed |
| 38 | 49, 50 | `world.rs` (physics, `UpdateItem`, `MoveInWorld`, combining, despawn, voodoo return), `world_owner.rs` (`FindOwner`, reservations, spawn ownership), `world_shimmer.rs` (`GetShimmered`), `world_voodoo.rs` (`VoodooDollLavaDeath`) | `WorldEnv` and `ShimmerEnv` bridges; the world item pump; a per-tick compare |
| 39 | 51, 52 | `inventory.rs` (`GetItem` and the slot rules, `FillAmmo`, `DoCoins`, `ItemSpace`, `HasItem`, `FindItem`, `CountItem`, `ConsumeItem`); `player_items.rs` (quick selections, `Heal`, `DropItems`); `player_buffs.rs` (`QuickBuff`); `loot.rs` and `loot_table.rs` (generated, `OpenBossBag`, `OpenFishingCrate`, `TryGettingDevArmor`, `QuickSpawnItem`) | the bridges below; the Player's CALLs switch to these entries; D8 for ids 157 and 2623 |
| 40 | 53 | `item/drop_rules.rs` (rule arena, `Cond` evaluation over `DropContext`, `resolve_drops`, `DropDatabase` with add/remove by target); `item/drop_table.rs` (generated by `tools/gen-drop-rules.py` from `ItemDropDatabase.cs`: 1,101 rule nodes, 1,354 registrations, 19 globals, slime table) | part 1 (done): the model, the generator with `--check` and the self-test (0 unknown of 1,756 reached sites), the native resolver, 27 tests. Part 2 (open): the C# hook on the NPC death path (`NPCLoot` calls `resolve_drops` and applies the effects in order, managed presentation after), the sweep against managed over all NPC types and seeds, then the gate. `NPCLoot` stays managed until then |
| 41 | 54 | `chest.rs` (`IsEmpty`, `FillWithEmptyInstances`, `CloneWithSeparateItems`, `Resize`, `AddItemToShop`); `shop.rs` and `shop_table.rs` (generated, `SetupShop`, typed); `travel_shop.rs` and `travel_shop_table.rs` (generated, `SetupTravelShop`); `bestiary.rs` (fairy torch, `DidDiscoverBestiaryEntry`) | the bridges; the chest world operations (below) |

### Not native, and why

The list is complete for the bodies of units 43-54. The presentation buckets of `Item.cs` (the size table at the top) stay
managed by the rules of PLATFORM_ARCHITECTURE §10 (UI, drawing, audio).

- Spawning and caches (`Item.NewItem` 119 lines, `DropCache`, `MechSpawn`, `PickAnItemSlotToSpawnItemOn`): the world item
  spawn service. It needs the item pump and the NPC and world spawn hooks (`DropEnv::spawn_world_item`). `DropItems` and
  the shimmer spawn lists call it through that hook.
- Presentation: `GetAlpha`, `GetColor`, `GetPhaseColor(Direct)`, `GetDrawHitbox`, `GetHoverName`, `RebuildTooltip`,
  `GetPopupRarityColor`, `UpdateItem_VisualEffects` (dust, sound, presentation), `ToString` and `ProcessGroupsForText`,
  `CollectGuideRecipes`, the crafting and guide UI. The colour fields are not in the record (`Raw` colour statements are
  no-ops in the defaults table).
- Netcode: `Serialize`, `DeserializeFrom`, `IsNetStateDifferent` (plan 58, decision 2: netcode stays managed until its
  module); the chest and shop network messages.
- D7 (drop database, `ItemDropRules/`, 4,464 lines): ported as data in ABI 40 part 1 (`drop_rules.rs`, `drop_table.rs`). The C# hook is part 2. Until it lands, `NPCLoot` is the managed service, called through a CALL.
  - ABI 40 part 2a (2026-12-02, commit 6d9b758): `item/drop_native.rs` exports `trs_drop_resolve` (packed `DropContextC`, pointer+length lists, `DropEffectC` rows, fault codes `FAULT_*`) and `trs_drop_layout`. Tests: 5 (export equals the direct resolve for RNG and effects across flags, net ids and seeds; null and size checks; cap leaves the RNG untouched; a named-NPC rule through the packed context). Release build ok.
  - ABI 40 part 2b (2026-12-02): commit dea0025 (`DropBridge.cs`: DropContextC packed at the NPC drop point, `trs_drop_resolve` from Main.rand, ordered effects with NewItem's native velocity, ModifyItemDropFromNPC, MakeInstanced, merges, npc.value = 0; layout check; `DROPS_SWEEP`), commit 6eaf64f (rewriter mode `drops-live` on NPC.NPCLoot_DropItems, applied to the server tree). Build: server and host errors=0.
  - Sweep (`DROPS_SWEEP=1 TILE_GRID_SHADOW=1`, 600 ticks, Kingdom_of_Hoodlums, log reports/run-server-408463.log): cases 27432, mismatches 1478 over 91 net ids. Causes found: (1) the managed `Item.Prefix(-1)` roll that every drop spawn makes (NewItem's `prefix = -1`) draws from Main.rand before the velocity draws; the Rust `new_item` has no prefix draw (all RNG-only mismatches carry a non-zero managed prefix). The fix needs the SetDefaults record for each spawn type (BestPrefixValue reads its stats) through the Rust defaults env. (2) Open: net -9/-8/-7/-6/-4 (gel and similar one-by-one rules: managed one 23x2, native 23x1 23x3, no prefix); the draw order of OneByOne matches pristine, so the registration list or the luck input is the next suspect. (3) Hazard, not yet seen: a tenth-anniversary 58/184 spawn whose substituted type is 58/184 makes NewItem draw again.
  - Open: the prefix port, cause (2), the 7000-tick gate with DROPS_LIVE=1 and the G-table, ReportDroprates, static tables if still open. ABI 40 is not closed.
- D8 (variants, `GameContent/Items/`): not ported. The defaults table refuses the variant-eligible types (28 refused in the
  recipe test, pinned), and the loot bags refuse the two variant spawns (157, 2623): a bag that rolls one returns an error.
- Forward shimmer transforms (`GetTransformToItem`, lunar bricks by moon phase, tile 139 placeStyles): an env input
  (`ShimmerEnv::transform_to_item`). `CanShimmer`'s transform lock is an input for the same reason.
- NPC pickup: `GetPickedUpByMonsters_Special` and `_Money` (`WorldEnv::monster_pickups_*`), NPC strikes
  (`NpcStrikeEnv`), and the collisions (tile, slope, lava, wet, conveyor: `WorldEnv`, mapped to `tile_grid.rs` by the
  bridge).
- Player module bodies: `QuickMana`, `QuickGrapple` and `QuickMount` run `ItemCheck_TryStartUse`, the dismount, the sound
  and the potion delay through the Player module (CALLs; the item choices are native). `QuickMount`'s body (Player.cs
  6039-6173: mount and minecart state, the tile scans) stays with the Player module. `Heal`'s `HealEffect` runs for the local
  player only and is returned as a flag. `CanConsumeConsumableItem` is a Player method (input).
- Chest world operations (`Chest.cs`): `CreateChest`, `DestroyChest`, `DestroyChestDirect`, `FindChest`, `FindEmptyChest`,
  `NearOtherChests`, `AfterPlacement_Hook`, `Lock`, `Unlock`, `CanDestroyChest`, `IsLocked`, the chest registry
  (`_chestsByCoords`, `_chestInUse`, the particle pool, `Clear`, `Assign`, `CreateWorldChest`, `RemoveChest`,
  `UsingChest`, `IsPlayerInChest`, `GetCurrentlyOpenChests`): tile and world placement, owned by the world module.
  `VisualizeChestTransfer` (and the coin batch), `AskForChestToEatItem`: presentation. `Initialize` and
  `AddGameplaySnapshotComponents`: engine services.
- Inputs, not ported: `Item.AddItemToShop`'s sellback count (`Main.shopSellbackHelper.Remove`), `Main.travelShop` (the
  shop slice is the input), the bestiary registry lookup (`BestiaryEnv::unlock_state`), the world's moon phase and flags
  (`ShopAtom`), the player's luck (`TravelRng` and the `luck` argument).
- Choices with a pristine constant kept: `TRAVEL_SHOP_MAX_SLOTS` = 40 (Main.cs 1854, readonly); `Item.manaGrabRange` 300,
  `lifeGrabRange` 250, `coinGrabRange` 350, `treasureGrabRange` 150 and `NPC.sWidth` 1920 (world).

### Env traits and bridges (each one a production bridge, C# side)

A bridge answers every method from the managed state. A value it cannot give is an error (no default), so a missing
entry is a failure, not a zero. The traits (method counts in brackets):

- `DefaultsEnv` (4): item count (the registry's count, rule 1), `proj_hook`, `dye_armor`, `dye_hair` (GameShaders).
- `ItemLookups` (3): `Main.projHook`, the vanity and light pet tables.
- `InventoryEnv` (9, plus `DefaultsEnv` and `ItemLookups`): sound, pickup and void popups, logger, pickup notification,
  the axe message, `Main.myPlayer`, the void bag flags and the void vault.
- `LootEnv` (3, plus `InventoryEnv`): flags, `npc_value` (the coin tail), `request_new_item` (the overflow).
- `DropEnv` (5): net mode, `spawn_world_item`, the loadouts hook, position, size.
- `QuickBuffEnv` (16): blocked, buff list and count, `try_start_use`, early dismount, `add_buff`, the buff bother check,
  mana, the mana cost and regeneration delay, local player, Collector's Edition, void bag, use sound.
- `WorldEnv` (39, plus `ItemLookups` and `NpcStrikeEnv`): net mode, my player, expert mode, the update count, day, remix,
  world surface, rain, spawn, `Main.rand` (the physics stream), tile reads, collisions, `can_shimmer`, `set_defaults`,
  the closest player, `effect` (the presentation and CALL bodies), pickups by monsters, `get_shimmered`, visual effects,
  the player pickup, the hopper and pending transfers.
- `ShimmerEnv` (18, plus `WorldEnv` and `DefaultsEnv`): the recipe book, crimson, transform, slime rain and rainbow,
  NPC shimmer and spawn room, `release_npc`, `new_npc`, achievements, coin luck, network messages, progression events.
- `NpcStrikeEnv` (9): the NPC view, kill credit, strikes, `spawn_wof`.
- `ShopEnv` (2, plus `DefaultsEnv` and `BestiaryEnv`): `atom` (69 `ShopAtom`s, each in the kind `atom_kind` gives) and
  `call` (4 `ShopCall`s: `LocalPlayerHasItemInAnyInventory`, `NPCAnyNPCs`, `TeleportPylonsSystemDoesPositionHaveEnoughNPCs`,
  `TravelShopItem`). The other four calls are native: `InventoryOfStack`, `InventoryOfType`, `MainPlayerHasItem`, and
  `BestiaryGirlIsFairyTorchAvailable`.
- `BestiaryEnv` (1): `unlock_state` (`Main.BestiaryDB`; a missing entry is `BestiaryError::NoEntry`).
- `TravelRng` (3): `Main.rand` (`next_max`, `next_range`, `next_float`); `TravelWorld` (the flags of `travel_shop_table.rs`,
  generated) and the `luck` argument (the highest-luck player's luck) are the other inputs; `shop` is `Main.travelShop`.

### Ready-to-run integration checklist (C#, after quiet mode lifts)

1. Bridges: one per env trait above, in C# next to the managed state, with the production values (not test fakes).
2. Item pump (D6): `trs_item_update_start`, `trs_item_update_resume`, `trs_item_update_route`, over `ItemState`; units
   43-54 numbered on from the player's 42; the item entry ids (`ITEM_ENTRY_*`, a new `item.rs`, 16 per unit); the NPC command
   kinds the player pump reuses.
3. `ItemCalls.cs`: the item CALL table (the CALLs listed above, the ones that stay managed: sound, netcode, dust, the
   NPC body calls), in its own CALL space.
4. Rewriter hooks (apply later): `Item.SetDefaults` (and `netDefaults`), `WorldItem.UpdateItem`, `Chest.SetupShop`,
   `Chest.SetupTravelShop`, the loot bodies (`OpenBossBag`, `OpenFishingCrate`, `TryGettingDevArmor`), `Item.NewItem`,
   `Recipe.SetupRecipes` and the furniture helpers. Each hook routes to its entry; none runs a managed body twice.
5. ABI bump, one commit: the `ItemRecord` extension slot (I36-002: `ext: u32` as the last field, `tools/gen-item-record.py`,
   the generated `item_record.rs` regenerated), the layout check (`trs_item_record_layout`), the round trip, and the ABI
   number. Every item row added in ABIs 36-41 is in the bump.
6. Real item count: replace `ITEM_ID_COUNT = 6196` in `player/u14_gate.rs` and `npc/ai_001.rs` with the registry count
   (rule 1). `BUFF_ID_COUNT = 401` (`player/u2_body_b.rs`) is the buff module's and is not changed here.
7. Sweeps (C# dump, the Tier B gates of this file): defaults (all 6,196 types), recipes (the 3,292 rows, their order), prefixes
   (every prefix on every rollable item, several seeds), value and rarity over a grid, stacks over a grid, the `bool?`
   overrides (every entry and every absent id), shops (every shop type, both flag states, the coin tail with a full coin
   stack), the travel shop (seeds and each world-flag state), the bestiary flags, and every loot bag type.
8. Census phases (7,000 ticks, the server oracle): pickup, use, buy, sell, chest, recipe, world item spawn and loot bag,
   shimmer, quick selections, the travel shop and the fairy torch. Each admitted entry: native > 0, failures 0, declined
   none, managed 0.
9. Gates (per ABI, the list above): the 600-tick arms (default and `ITEM_LIVE=1`) equal `oracle/mybase.txt`; the
   sweeps; the census; no CALL that runs a whole Item or Recipe body managed.
10. The play test for the item flow (use, buy, sell, chest, loot bag, the travel shop): the user's, after the above.

## Decisions

Proposals, marked as such. Decisions 1-4 are needed before step 2 is merged; 5-7 can wait. Step 2 and later steps are
written so that none of them depends on an unanswered decision (the table does not change if D1 changes).

- **D1 (proposal) What tier B means here.** Two kinds of check, both by arithmetic equality with pristine, never by
  hashes alone. (a) Sweeps over pure functions and tables: every item type's defaults record, every recipe, every
  prefix × item sweep, value and rarity over the sell-price inputs, stack and merge over a grid of counts. (b) The census
  for entries: each admitted entry is reached by a scripted phase and runs native with failures 0 and managed 0, as in
  the Player module. Play-testing (the user's) stays the gate for feel and for the item use flow.
- **D2 (proposal) `ItemRecord` is the Item record.** The native item state is the 258-byte `ItemRecord` (generated,
  `item_record.rs`, 105 fields) with the ABI 33 item table rows. Module 7 adds one change first: an extension slot
  (§10 rule 5, `ext: u32`, an index into per-mod side storage), generated by `tools/gen-item-record.py`. That is a layout
  change, so it is a pending step (quiet mode) and bumps the ABI. Reference-typed fields (`ToolTip`, `Variant`,
  `UseSound`) stay out of the record, as before; the variant is an ID into the variant table (D3).
- **D3 (proposal) `SetDefaults` becomes data plus one dispatch point.** Pristine's `SetDefaults(type)` picks one of five
  switches by range, runs it, then runs a list of type-specific steps (`sellPrice` for 40-odd types, bait rarity, the
  `Main.projHook[shoot]` use-time rule, drill and chainsaw scaling, food hold style, `TurnToAir` for deprecated types,
  `RebuildTooltip`). Plan:
  - `tools/gen-item-defaults.py` parses the pristine source (no game run, unlike `tools/projectile-defaults.sh`, which
    needs an oracle; the generator here is pure file reading, so it runs in quiet mode). It emits
    `rust/crates/terraria_rs/src/item/defaults_table.rs`: for each type, the literal field assignments of its case, and
    for each `DefaultTo*` call and `SetShopValues` / `SetWeaponValues` / `SetFoodDefaults`, a named helper entry
    (one dispatch point, `item_defaults_helper(kind, ..)`). Statements that are not literal (the `sellPrice` calls, the
    `GameShaders` dye lookup) become named post-steps with their source order kept.
  - Expected size: 2,251 cases are assignment-only and ~1,300 end in an early `return;` (a rough scan of the case bodies;
    the generator will report exact counts). The table is sparse (per type: a list of (field index, value)), so it does
    not hold 6,196 full records.
  - No compile-time count: the table length comes from the registry (rule 1). `ITEM_ID_COUNT = 6196` is hard-coded
    today in `player/u14_gate.rs` and `npc/ai_001.rs`; those two are pending steps (quiet mode) and move to the table
    length when it exists.
- **D4 (proposal) Recipes are data.** `SetupRecipes` and the furniture helpers become a generated table
  (`tools/gen-recipes.py`, `rust/crates/terraria_rs/src/item/recipe_table.rs`): result (type, stack), ingredients
  (type, stack, group), stations, environment conditions as named predicates (the two `Condition` uses in `Recipe.cs`,
  `PlayerMeetsEnvironmentConditions`), and the order of `AddRecipe` calls (the order is observable: it sets the recipe
  list order). Mods add, edit or remove rows after vanilla's are registered (§10 layer 1).
- **D5 (proposal) How the Player's item CALLs become native entries.** The Player module left item work as CALLs:
  `GetItem` (inventory write, CALL 761), `DropItems` (CALL 752), `OpenBossBag` / `OpenFishingCrate` (loot), quick
  heal/mana/buff/mount (`QuickMana` 552, `QuickMount` 143, `QuickGrapple` 142), `ConsumeItem` 532, `CountItem` 528,
  `FindItem` 565, `Heal` 541. Each becomes a native entry once its item body is native. A CALL stays only when it is a real
  side effect (sound, netcode, dust, `Main.npcChatText`) or an unpacked read of a managed-only value. The Player's
  entries keep calling the item entries by their entry ids (CALL 1000 + entry, as the player does today). Each switch
  from CALL to native is its own step, with its own census reach in the item module's gates.
- **D6 (accepted by the user, 2026-12-02) Separate item pump, units numbered on.** The item entries run with no player (`SetDefaults` runs from
  `NewItem`, chests, recipes, shops, world items), so they cannot ride the player pump's per-player contexts. Plan:
  - Units number on from the player's last unit: **43 and up**. This keeps `player_unit_id(N, n) = 200000 + N * 1000 + n`
    unique across modules (the presentation and service ids are unit-indexed).
  - Entries and CALLs get their own item spaces (the player's entry space ends at 687 and its CALL space at 999; item CALLs from 2000). The
    item pump (`trs_item_update_start/resume/route`, state over `ItemState`) reuses the NPC command kinds the player pump
    reuses, and has its own CALL table in `ItemCalls.cs` (pending, C#).
  - Alternative, rejected for now: continue the player's entry space at 688. It keeps one pump, but puts a no-player
    entry into a per-player context, and the defaults table would run once per player.
  - Units: 43 `item_defaults_data` (generated table), 44 `item_defaults_helpers` (dispatcher, `netDefaults`, `ResetStats`,
    food and `DefaultTo*`, `SetShopValues`, `SetWeaponValues`), 45 `item_prefix`, 46 `item_stack_value` (stacking,
    ammo, equip rules, `NewItem` and caches), 47 `recipe_table` (generated), 48 `recipe_availability`, 49 `world_item_physics`
    (`UpdateItem`, `MoveInWorld`, shimmer, despawn, voodoo, combine), 50 `world_item_owner` (`FindOwner`, pickups by
    monsters, `ApplySpawnOwnership`), 51 `inventory_ops` (Player's ~980 lines, step 5), 52 `loot` (`OpenBossBag`,
    `OpenFishingCrate`, angler and dye rewards), 53 `drop_rules` (the drop database as data, D7), 54 `chest_shop` (later).
  - Entry ids: 0-based in the item space, `ITEM_ENTRY_*` in `item.rs`, each unit 16 entries, as the player's units.
- **D7 (proposal, the user decides) The drop database.** Plan 58 kept `ItemDropDatabase` managed, like `NPCLoot`.
  §10 says drops are "already rule-based; port as data, mods add/remove rules". Proposal: port the rule graph as data
  (unit 53) in a later ABI, after the loot units run natively; until then the loot units call the managed `NPCLoot`
  service through a CALL. The user decides whether drops move now or after play-testing.
- **D8 (proposal, the user decides) Variants.** `ItemVariants` (`GameContent/Items/`, 856 lines with `ItemVariant` and
  `ItemVariantCondition`) chooses a variant at `SetDefaults` time. Proposal: a variant table as data, in the defaults
  table's generator output, and the `Variant` reference stays out of the record (D2).

## ABIs and rows

ABIs continue the numbering: the player ended at ABI 35. Item ABIs start at 36. The rows are the plan; each unit gets its
own brief section when it starts, as the Player module did.

| ABI | Units | Scope | Pristine lines (measured) |
|---|---|---|---|
| 36 | 43, 44, 45, 46 | defaults table and dispatcher, prefixes, stacking, ammo, `NewItem` | 46,335 + 1,312 + 982 + 369 + 272 |
| 37 | 47, 48 | recipe table (generated) and availability | 14,557 + 1,327 + ~140 + ~430 |
| 38 | 49, 50 | world item physics and ownership | 1,754 minus `UpdateItem_VisualEffects` 461 (~1,290) |
| 39 | 51, 52 | Player inventory ops (plan 58 rows) and loot | ~980 + 2,987 |
| 40 | 53 | drop rules as data (D7, approved): part 1 done (model, generator, resolver, tests), part 2 (C# hook, sweep, gate) open | 4,464 |
| 41 | 54 | chests and shops (`Chest.cs`) | 3,675 |

Presentation (`UpdateItem_VisualEffects`, tooltips, `GameInterface` item slots, dye lookups) stays managed throughout.

### ABI 36 rows (planned)

| ID | Step | Status |
|---|---|---|
| I36-001 | `tools/gen-item-defaults.py`: parse pristine `SetDefaults1..5`, the dispatcher, `netDefaults`, `ResetStats`, helpers; emit `item/defaults_table.rs`; `--check` mode (fixed point) | done (step 2) |
| I36-002 | `ItemRecord` extension slot (D2): generator change, record regenerated, layout check | done (ext is the last field, native-only; `gen-item-record.py --check` unchanged; layout and self-check ok, 106 fields, 262 bytes) |
| I36-003 | Native `item_defaults` dispatch: `SetDefaults(type)` on an `ItemRecord` for each table row, post-steps in source order | done (live hook, 6195 types swept 0/0) |
| I36-004 | Unit tests: a fixed list of types with values read from pristine (e.g. type 1, type 974 with its stack, the sell-price types, the deprecated types) | done (cargo test item: 190 passed) |
| I36-005 | Prefixes (unit 45) and stacking (unit 46): pure functions, unit tests against pristine values | done (step 2c: prefix sweep and rarity grid; stacking sweep in step 1 and the value sweep) |
| I36-006 | Pending (C#): the item pump, `ItemCalls.cs`, rewriter hooks on `Item.SetDefaults`, the defaults sweep (dump all types, compare with the table) | partly: the defaults sweep is done (6195 types, 0/0); the item pump, `ItemCalls.cs` and the rewriter hook are ABI 37-39 work |

## Gates (per ABI; the same rules as plan 58 and the ABI 34/35 gates)

1. Every admitted entry: no `ITEM_ERR_DECLINED` and no `NOT_ADMITTED` stop; pristine throws go through a CALL that throws
   the same exception after the native state is applied (the CALL 630 rule).
2. CALLs only for real side effects or unpacked reads; no CALL that runs a whole Item or Recipe body managed (the audit,
   as the brief's section "D: audit").
3. Census (7,000 ticks, the server oracle, once quiet mode lifts): native > 0 for every admitted entry, failures 0,
   declined none, managed 0. A census phase reaches each item entry (pickup, use, buy, sell, chest, recipe, world item
   spawn, loot bag).
4. 600-tick arms (default and `ITEM_LIVE=1`) equal `oracle/mybase.txt`.
5. Tier B sweeps (D1):
   - defaults: every type's `ItemRecord` after `SetDefaults` equals pristine's (a C# dump over all 6,196 types, the
     field-by-field compare, pending);
   - recipes: every recipe's result, ingredients, stations, conditions and order equal pristine's (2,764 rows);
   - prefixes: every prefix on every rollable item, at several seeds, equal in roll, multiplier and value;
   - value and rarity: the sell-price inputs over a grid, equal to `sellPrice`;
   - stacks: merge counts over a grid of stack sizes and max stacks, equal to `TryAddStack`.
   The Rust unit tests check the same rules on fixed values taken from pristine; the full sweeps need the C# harness
   (pending).

## Pending live checks (quiet mode)

Each is run in one batch when the main session lifts quiet mode. Each commit made in quiet mode lists the checks it adds.

- Build the server and host (`tools/build-server.sh`, `tools/build-host.sh`) after each C# change; both with 0 errors.
- Player smoke: `tools/run-oracle-server.sh` 600-tick arms, default and `PLAYER_LIVE=1`, equal `oracle/mybase.txt`
  (the Player module's own gate, unchanged by this module).
- ItemRecord layout check and round trip after the extension slot (I36-002).
- Defaults sweep over all types (I36-006), recipes sweep (I37), prefixes, value, stacks (ABI 36-37 gates).
- `bool?` override tables (`ItemID.Sets.*Override`, generated in ABI 38): sweep against pristine, every entry and every
  absent id (`OverrideSet::get`), with the C# dump of the Sets.
- World item physics (ABI 38): the census phases (drop, shimmer, wet, lava, despawn, recoverable return, combine), and a
  per-tick compare of the native world item against the managed one for a scripted drop in the 600-tick arms.
- Native `FindOwner` against managed for a scripted drop with two players (the reservation messages).
- Bestiary (ABI 41, step 3): the production bridge implements `BestiaryEnv::unlock_state` from `Main.BestiaryDB` (a missing
  entry is an error, not a default) and the fairy torch row of shop type 23 follows the registry in managed and in native.
- Shop typing (ABI 41): the production bridge returns every `ShopAtom` and `ShopCall` in its declared kind (`atom_kind`,
  `call_kind`); a kind mismatch is `ShopError::Kind`. Check on the C# side that the values match managed for each shop type.
- Travel shop (ABI 41, step 2): `SetupTravelShop` against managed for the same seed: the stock in order, for each state
  of the world flags (hard mode, the mech bosses, expert mode, the peddler's satchel, the tenth anniversary world, get-good
  world) and for a few luck values, with the draw count per call equal to managed's.
- Shops (ABI 41): `SetupShop` for every shop type against managed (the stock rows, the custom prices, the currency, the
  `isAShopItem` flags), with the flags and bosses in both states; the coin total path (`num2`) with a full coin stack.
- Shimmer (ABI 38 addendum): `GetShimmered` for coin, transform, slime rainbow, slime rain, NPC release and the decraft
  spawn list, against managed; `VoodooDollLavaDeath` with a bunny and with town NPCs.
- Quick selections (ABI 39 unit 51): `QuickMana`, `QuickGrapple`, `QuickBuff` item choices against managed for a scripted
  inventory (potion delay, void bag, the buff-27 draw).
- Loot bags (ABI 39, unit 52): OpenBossBag, OpenFishingCrate and TryGettingDevArmor against managed, scripted per bag
  type (every case): the draw sequence and the spawned list in order, with the same seed; the coin tail value.
- Inventory core (ABI 39, unit 51): `GetItem` order and the pickup popups/logs against managed for a scripted pickup into
  each slot class (occupied, empty, favourite, ammo, coin merge, void vault); `ItemSpace` against `CanTakeItem` for the
  same inventories.
- Item census phases and the 7,000-tick census for each item ABI (gates 3).
- Replace `ITEM_ID_COUNT = 6196` in `player/u14_gate.rs` and `npc/ai_001.rs` with the registry count (rule 1).
- Rewriter hooks on `Item.SetDefaults` and the item units (rewriter apply, pending).
- The play test for the item flow (use, buy, sell, chest, loot bag), for the user.

## Rules

- Same porting rules as the player: whole methods, source order, native record writes, CALLs only for real side
  effects, same arithmetic (f32, `(int)` truncation), same `Main.rand` draw order.
- Port now, validate later (memory): smoke checks only until the user asks for parity. The tier B sweeps in the gates
  are part of this module's gates (PORT_PLAN §5 names sweeps for module 7); they are arithmetic checks on pure functions
  and tables, not parity runs against the managed game.
- Never edit the decompiled source; the generators read `terraria-reference/decompiled-pristine/Terraria` and write only
  files in the repo.

- ABI 40 part 2c (2026-12-02): fix 1 (27513ca): native spawns roll NewItem's Prefix(-1) before the velocity draws, `DropEffectC.prefix` carries it, the bridge passes it to NewItem; sweep 1478 -> 636. Fix 2 (bd65e64): generator records `RemoveFromMultipleNPCs` on variant net ids as exclusions (`builtin_excluded`), so Gel -9/-8/-7/-6/-4 lose the removed type copy; sweep 636 -> 456. Fix 3 (db18cf7): test of the tenth-anniversary 58 swap draw. Open: expert/master boss-bag spawns (e.g. net 4, 35, 50, 113 at difficulty 2 and 3, 54 per zone combo) where the managed run spawns nothing and native spawns the bag; the gate and run-config line are not done. ABI 40 is not closed.

### ABI 40 closed (2026-12-02): drop-rule database as data, gate G1-G6

- Part 2d, commit d1f5ab7: the sweep's mismatches (456) were a comparison error, not a rule error. A local-per-client bag
  ends as an inactive slot locked by MakeInstanced (54000 ticks), because TurnToAir zeroes the item on a server, so the
  managed side showed no spawns. The sweep now applies the native effects through the live path (WriteRng, then
  ApplyEffects) and compares the post-apply slot state (active, type, stack, prefix, lock, position), the merges, npc.value
  and the RNG. Limit: an instanced bag's type is not observable after TurnToAir on the managed side, so its identity is
  compared by slot and lock only.
- `tools/run-oracle-server.sh` run-config now lists DROPS_LIVE and DROPS_SWEEP (same commit).

| Gate | Requirement | Evidence | State |
|---|---|---|---|
| G1 | Sweep: every case matches (managed vs native, with server semantics) | `[DROPS] sweep: cases 27432, mismatches 0, net ids 0` (600 ticks, DROPS_SWEEP=1 TILE_GRID_SHADOW=1), reports/run-server-425057.log | pass |
| G2 | Live gate: failures 0, managed 0, declined none (drops, player, item) | 7000 ticks, build 5fb23c36ec23, reports/run-server-425325.log: `[DROPS] native=12 managed=0 failures=0 spawns=6 merges=0`; `[PLAYER-CENSUS] declined: none`, failures 0; `[ITEM-CENSUS] entries 2880344/0/0, declined 0` | pass |
| G3 | World md5 | 36be1e8e59558b175afd4db6303424b8 (expected), both runs | pass |
| G4 | 600-tick arms match oracle/mybase.txt (md5 3c845d60b2ea) | default: reports/run-server-425621.log; `PLAYER_LIVE=1 ITEM_LIVE=1 LOOT_LIVE=1 DROPS_LIVE=1 TILE_GRID_SHADOW=1`: reports/run-server-425787.log; both 3c845d60b2ea | pass |
| G5 | Layout check (NativeDropContext, NativeDropEffectRow vs Rust) | no `[DROPS] layout mismatch` line in the gate log (the check prints only on mismatch) | pass |
| G6 | Rust and C# tables and sizes unchanged, no compile-time content counts | the drop data is generated, no new counts; the sweep compares against the managed resolver run live | pass |

- The live gate reached 12 drop attempts in 7000 ticks (the dry sandbox has few deaths). That is the whole census for the
  drop route; the sweep covers the rest of the rule space.
- Presentation exception for step 1: ReportDroprates (bestiary drop-rate display). It spans 21 rule classes and 55 call
  sites with the chain feed, so it is not small. Not ported in ABI 40. The rule data it reads is in place.

ABI 40: closed on the gate above. Next: ABI 41 (chests and shops).


### ABI 41 closed (2026-12-02): chests and shops, gate G1-G6

- Part 3a (commit fcbefeb): `SHOPS_SWEEP=1` at startup. Shop types 0-26 over 24 world-knob combos (the boss, moon, biome,
  remix, getgood and seed flags the atoms read, plus the weather and lantern/party flags), 3 inventory variants (empty,
  coins, 58 items), 2 NPC presence sets and 3 bestiary states; managed `Chest.SetupShop` on a scratch chest against native
  from the same state. Compared: each slot's type, stack, prefix, value, isAShopItem, custom price and currency, in order;
  the RNG before and after both runs; the packed atoms before and after the managed body. Travel: `SetupTravelShop` for
  each combo, luck 0 / 0.5 / 2 and 12 seeds. Negative control (native currency shifted by one on slot 3): 11664 of 11664
  cases fail, then reverted.
- Part 3b (exit counters, `[SHOPS] counters:`): the native shop, travel and chest counts print once at exit.
- Sweep (final build, reports/run-server-454396.log): `[SHOPS] sweep: cases 11664, mismatches 0, atoms mutated 0; native ok
  11664, refused 0, managed threw 0`; travel cases 864, mismatches 0.
- Open (not a mismatch): the managed stock count of shop type 19 differs between identical runs (2592 vs 3456 non-empty
  slots; the other 26 types are stable). The atoms at sweep start are identical. The type 19 body reads `HasItem` on
  item ids no sweep variant holds, and the cause is not found. Managed and native agree in every run.

| Gate | Requirement | Evidence | State |
|---|---|---|---|
| G1 | Sweep: every case matches (managed vs native) | `[SHOPS] sweep: cases 11664, mismatches 0`, travel 864 / 0 (600 ticks, SHOPS_SWEEP=1 TILE_GRID_SHADOW=1), reports/run-server-454396.log | pass |
| G2 | Live gate: failures 0, managed 0, declined none (shop, travel, chest, player, item) | 7000 ticks, build da1acb2c1958, reports/run-server-453034.log: `[SHOPS] counters: shop native 99, managed 0; travel native 1, managed 0; chest native 2272, managed 0; failures 0`; `[PLAYER-CENSUS] declined: none`, failures 0; `[ITEM-CENSUS] entries 2880344/0/0, declined 0`; `[DROPS] native=12 managed=0 failures=0` | pass |
| G3 | World md5 | 36be1e8e59558b175afd4db6303424b8, both 600- and 7000-tick runs | pass |
| G4 | 600-tick arms match oracle/mybase.txt (md5 3c845d60b2ea) | default: reports/run-server-453985.log; `PLAYER_LIVE=1 ITEM_LIVE=1 LOOT_LIVE=1 DROPS_LIVE=1 SHOPS_LIVE=1 TILE_GRID_SHADOW=1`: reports/run-server-454122.log; both 3c845d60b2ea | pass |
| G5 | Layout check (ShopInputC, record and RNG sizes; 69 atom names) | `[SHOPS] layout self-check: 69 atoms, input 800 bytes, names match`; no mismatch line in any log | pass |
| G6 | Generated tables, no compile-time content counts | shop and travel tables are generated (gen-shop.py, gen-travel-shop.py, `--check` fixed point); the sweep compares against managed live | pass |

- Reach on the server: `SetupShop` ran natively 99 times in 7000 ticks (the run's shop opens, not the client UI);
  `SetupTravelShop` once; chest IsEmpty and FillWithEmptyInstances 2272 times. All native, none managed, none refused.

ABI 41: closed on the gate above (the type 19 open item does not affect a gate; managed and native agree in every run).

### Module 7 close-out (2026-12-02)

Done:
- **ABI 36 G3** (item census): closed by the full gate of `reports/run-server-453034.log` (7,000 ticks, every live flag:
  item 2,880,344 native / 0 managed / 0 failures, declined none).
- **ABI 36 G5, world variant conditions (D8):** the native envs outside `trs_item_set_defaults` (world items, loot,
  drops, the player's pickups) answered only the remix condition and faulted on Get Good, Mechdusa, Skyblock and
  `Main.infectedSeed`. Now `item::registry` holds the world's conditions, pushed by `trs_item_set_world_conditions`
  (`ItemDefaultsBridge.PushWorldConditions`, called where each bridge packs its world: item, player, loot, drops);
  remix still comes per run (sweeps vary it). Test `variant_conditions_come_from_the_pushed_world`. The loot test now
  requires 0 faults (the 157 / 2623 refusal comment was stale: D8 was decided 2026-12-01 and they run natively).
- **ABI 36 G5, explicit variant path:** `ITEM_DEFAULTS_SWEEP` gained a world-variant phase: every type under the 16
  combinations of remix, Get Good, Skyblock and infected seed, and the 25 variant-eligible types also with each of the 5
  variants as the explicit argument. `[ITEM] variant sweep: cases 101120, with a variant 584, errors 0, mismatches 0`.
- **ABI 36 G5, wider stack grid:** CanStack 5,184 cases and TryAddStack 13,720 cases (stacks and maxes at the
  99/100/9999 edges, coins, torches, ammo, amounts up to int.MaxValue), 0 mismatches.
- **Shop type 19:** the travelling merchant's shop copies `Main.travelShop`, which the server rolls at world load
  (`WorldGen.cs` 5185) outside the oracle's pinned state. The shop sweep now pins it to a fixed stock. Two runs:
  non-empty stock slots 181,098 both, sweep 11,664 / 0, travel 864 / 0.
- Evidence: `reports/run-server-472949.log`, `reports/run-server-473641.log` (600 ticks, PLAYER_LIVE ITEM_DEFAULTS_LIVE
  SHOPS_LIVE SHOPS_SWEEP TILE_GRID_SHADOW ITEM_DEFAULTS_SWEEP ITEM_VALUE_SWEEP): both md5 `3c845d60b2ea` = `mybase`, world
  md5 `36be1e8e` unchanged. An earlier default 600-tick run (`run-server-472039.log`, no live flag) differed only in the
  `rng=` column at tick 487 (+4 draws): the known flake, not this change.
- D8: decided 2026-12-01 (variants as data); confirmed by the user 2026-12-02. Nothing open.

Remaining (client side, needs the user's machine):
- ABI 37: the availability route (recipe availability) is client-only; exercised by the item client play test.
- The automated item client play test (use, buy, sell, chest, loot bag, pickups, crafting): needs Steam and a quiet
  machine.
- PORT_PLAN.md update for the user (module 7 status; not edited here, not staged).
