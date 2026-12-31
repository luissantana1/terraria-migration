# Writing a mod

A mod is a folder with text files, pictures and sounds. Code is only needed for what the files cannot say. Two examples show nearly everything, with
comments in each file: `rust/mods/sample` (items, NPCs, a boss, gear, a mount) and `rust/mods/hearth` (chests, doors, a biome, settings, a window, sky).


**Mods of tModLoader** do not run here, but the mod translator (`mod-translator/`) makes mods of the port from them, as far as it can: Mods, Manage Mods, *Translate tModLoader Mods*, or `terraria-rs --translate`. The mods it needs are translated with it; when one is not on this computer it says which, and nothing is translated. Each translated mod has a `report.md` with what is missing in it. When its main part, its windows or its settings are missing, the menu says "Translated in part" and Manage Mods says what it lacks.

## Start

```
tools/new-mod.sh ~/mymods/first "My First Mod"     a folder with an item, a picture, a setting and code
tools/build-mod.sh ~/mymods/first                  makes mod.wasm from its code (needs Rust with the target wasm32-unknown-unknown)
tools/check-mods.sh ~/mymods                       looks at all mods of a folder without a window
```

Copy the folder into `Saves/Mods` (the menu's *Mods*, *Manage Mods* opens it). Mods run only in games started from the *Mods* menu, which has its own
characters and worlds. The folder is read again each time one of its rows is opened. A mod with a mistake stays out and the list says why.

## The folder

| File | What it is for |
|---|---|
| `mod.toml` | `name` (small letters, digits, `_`), `version`, `title`, `author`, `description`, `needs = ["other_mod"]` |
| `items.toml` | `[[item]]` new ones; `[[change]]` changes one of vanilla |
| `recipes.toml`, `drops.toml`, `shops.toml` | what is added, and with `[[remove]]` what is taken away |
| `projectiles.toml`, `buffs.toml`, `npcs.toml` | shots, buffs, enemies, bosses and townspeople |
| `tiles.toml` | `[[tile]]` blocks, ores, furniture, chests, doors, signs, banners; `[[wall]]` |
| `biomes.toml` | a biome: which `tiles` and how many (`count`), or `where`, or `code = true` (`player_around` says who is in it, once a second); its `music` |
| `equipment.toml`, `mounts.toml` | kinds of damage, prefixes, sets; mounts |
| `settings.toml` | `[[setting]]` a switch, number, choice or list of things and `[[key]]`; shown under *Mods*, *Mod Settings*, and in a world in the settings window; the keys also under *Mods*, *Controls*, a section for each mod. Games with mods have controls of their own (`Saves/Modded/input profiles.json`, at first a copy of the others); *Settings*, *Controls* of the title has those of vanilla and no key of a mod |
| `talks.toml` | a button of the mod when somebody talks to an NPC |
| `world.toml` | `no_passes = ["Pots"]`: parts of vanilla's world generator to leave out |
| `texts.toml` | any text of the game by its key |
| `Images`, `Sounds`, `Music` | `.png`, `.wav`, `.wav` |
| `Shaders` | `NAME.sky.glsl` (behind the hills) and `NAME.screen.glsl` (over the finished picture) |
| `Replace/Images`, `Replace/Sounds` | put in the place of vanilla's file of the same name |
| `mod.wasm` | the built code |

**`like`.** Every new thing starts as one of vanilla and changes only what is written. Its picture has the same layout as that one's.
**Pictures of the same name.** An NPC, a projectile or a buff takes `Images/NAME_npc.png`, `NAME_projectile.png` or `NAME_buff.png` if it is there, else `Images/NAME.png`.

**Size and sound.** A tile may have a size of its own on the ground (`size = [wide, high]` in tiles); an NPC may name what is heard when it is hit and when it
dies (`hit_sound`, `death_sound`: a sound of the mod, as elsewhere).
**Names.** Vanilla's things go by their name in the game's code (`CopperBroadsword`), a mod's by `mod:name`. Numbers are given out by the game at each
start; never write one down.
**`when` and `where`.** forest, surface, sky, underground, cavern, underworld, corruption, crimson, hallow, jungle, snow, desert, beach, dungeon,
glowing_mushroom, graveyard, meteor, underground_desert, water, day, night, rain, blood_moon, eclipse, or a biome `mod:name`. Drops and shops ask instead
for hardmode, before_hardmode, expert, not_expert, master, after_plantera, or `after:mod:name` (a mark set in this world, such as a beaten boss).

**Prefixes** come by themselves on what `for` names: sword, spear, gun, magic, summon, boomerang, accessory, `weapon` (all of them), or a kind of damage
`mod:name`. `seldom = true`: less often; `never = true`: only code and reforging by name give it.
**Mounts** start as one of vanilla (`like`) or from nothing; then `frames`, `height`, `rider_offsets`, `standing = [first, count, delay]` and the others
listed at the top of `rust/crates/trs_game/src/mods/gear.rs` say the rest. Pictures: `Images/NAME_mount_back.png`, `_front`, `_back_extra`, `_front_extra`,
each also with `_glow`.
**Mods in an old world.** Townspeople move into a free house in any world, once what they ask for is so (`tests/mods_arrive.rs`). What a mod builds when a world is
made (Calamity's Abyss, laboratories and shrines; Magic Storage's Automaton standing at the start) is only in worlds made with the mod, as in tModLoader.

**Townspeople** fight with `attack = { kind = "throw", shoot = "ThrowingKnife", damage = 20, knock_back = 4.0, cooldown = 30, time = 60, range = 600 }`
(`kind` also shoot, magic, swing). A `[[sell]]` with `asks = N` is only sold when `npc_NAME_sells(npc, N)` says 1; a `[[drop]]` with `when = "asks:N"` only
falls when `world_drops(N, npc, player)` says 1 (who leaves it, who gets it; -1: nobody).
**Bags.** A `[[drop]]` with `from = "ITEM"` in the place of `npc` is in a bag: a right click opens a mod's item, gives what is in it and takes one away; what is said of one of vanilla's bags and
crates comes with vanilla's own, and `[[remove]] from, item` takes something out of it. `[[remove]] npc, item` does so for a creature, also out of a choice of several. `one_of = "a"`: of all with the same word only one is tried; `least_one = "a"`: each is tried, and
one comes if none does; `coins_of = "NPC"` in the place of `item`: its worth in coins. creatures know `one_of` and `least_one` too; `hidden = true` keeps a drop with a `when` out of the bestiary; `[[drop]] npc, all_of = "Zombie"`: everything that one leaves. `[[potion]] npc, item` is what a boss leaves to heal with; `[[start]] item, stack` is what each
new character has. `each = true` on a boss's bag: only in an expert world, one for everybody who fought, and the boss's coins stay in the bag.
**Changing by a part.** In a `[[change]]` of an item or a projectile a number may be `{ add = 5 }` or `{ times = 0.9 }`: from what it is.
**Vanilla's lists.** `sets = { MinionShot = true, projPet = true }` puts an item, projectile, NPC or buff into a list of `ItemID.Sets` and its like, or of
`Main`, by its name there. One among the pets hurts what it touches only when `projectile_NAME_contact(projectile)` says 1.
**Pictures of items** may have `frames`, `frame_time` (ticks for each, 0: the first stays) and `frames_back = true` (back the same way). `hold = [-5, 0]`:
where it is held when used like a gun, from where vanilla would.
**Shots.** `trail = [mode, length]` (also of an NPC): how many of its old places it remembers. A yoyo has `yoyo_seconds`, `yoyo_range`, `yoyo_speed`.
**Tiles** give `light = [r, g, b]`, with `light_below = 18` only where their frame is left of that (a lamp that is out gives none), and
`Images/NAME_tile_glow.png`, laid out like the tile's own picture, is drawn over it as bright as it is. `like` may also be the number of one of vanilla's tiles.
`floating = true`: it needs nothing under it. `stand_on = true`: one can stand on it, as on a table. `style_frames = 2`: so many pictures side by side belong to one style; the styles lie below
each other. What falls when it breaks is the item that puts its style (`place_style`), else the one that puts the first.

In `recipes.toml` a recipe has `result`, `stack`, `ingredients = [["Wood", 10]]`, `groups`, `station`, `near` (water, honey, lava, shimmer, snow, graveyard), `worlds` (remix, zenith,
for_the_worthy, or one of them after `not_`: the secret seeds) and `decraft = false` (Shimmer does not take it apart). `[[group]] name = "mod:meals", items, well_fed = true` makes a group for
the `groups` of the mod's own recipes; `well_fed` puts all food in, `chests = true` all of vanilla's chests, `places = [18]` all that puts tile 18 down. `[[change]] result = "Zenith", steps = [...]` changes vanilla's recipes of that item, step after step:
`["makes", 50]` (at least), `["stack", "Gel", 5]`, `["add", "Gel", 5]`, `["remove", "Gel"]`, `["group", "Wood"]`, `["station", "IronAnvil"]` (where there is none) or
`["station", "IronAnvil", "MythrilAnvil"]` (in the place of that one), `["order", 1, 0]`, `["count", 2, 6]` (of the third), `["shimmer", "Gel", 3]` (what it comes apart into).
`[[shimmer]] item, becomes` says what Shimmer makes of an item (`as = "Gel"`: what it makes of that one).

## Code

A Rust library that uses `rust/mods/api`. The game finds each function by its name; the full list is at the top of `rust/mods/api/src/lib.rs`:

```rust
#[no_mangle]
pub extern "C" fn npc_wisp_post_ai(n: i32) {
    add_light(Npc(n).centre(), [0.8, 0.5, 0.2]);
}
```

NAME can be a thing of the mod, one of vanilla, or `all`. What replaces a whole part of vanilla:

| Part | How |
|---|---|
| Spawning | `world_spawn` (0 stops vanilla's), `player_spawn_rate`, `player_spawn_most`, and `Npc::new` in `world_tick` |
| Which picture of an NPC shows | `npc_NAME_frame` sets `npc::FRAME_Y`, counted in pictures; `npcs.toml` then has `frames` and no `frame_time`. If the sheet has columns: `FRAME_X` in pixels, and the width of one column as a number below zero in `FRAME_WIDTH` |
| Life lost and gained by itself | `npc_NAME_regen` (after vanilla's debuffs; answers how much is lost at once), `player_bad_regen`, `player_regen`, `player_natural_regen` |
| Dust | `Dust::new` gives the dust itself; its values are `dust::` numbers (`NO_GRAVITY`, `SCALE`, `SPEED_X` and so on; its size has none) |
| Music | a biome's `music`, or `play_music` in `player_draw` |
| A layer of the interface | `hide("Resource Bars")` (vanilla's layer names) and `text`, `panel`, `picture` in its place |
| What is drawn in the world | the same with `place::WORLD` or `place::BEHIND`; `color_sky`, `run_shader` |
| World generation | `no_passes` and `world_generate`, or `world_step(n)`: called with 0, 1, 2 … until it gives 0; a step that fails or takes over three minutes costs only itself |
| What a tile does when it is struck | `tile_NAME_struck` (it can only crack, or leave nothing); `Tile::at(x, y)` reads and changes one, then `frame_tile`, and `tell_tiles` for the others |
| Items | `Item::of(player, place)` in a player's things, `Player::held`, `item_NAME_tick` for those that lie in the world |

On the window there is also `sprite` (a part of a picture, turned, stretched, flipped, or added to what is behind it) and `size_of_text`. The window itself is
`world::VIEW_WIDTH`, `VIEW_HEIGHT`, `POINTER_X`, `POINTER_Y` (its own points; divided by `VIEW_SCALE` they are those of the places), `POINTER_LEFT`,
`POINTER_RIGHT` and `SHIFT`. A `panel` with an alpha of 0 is not seen, but a click on it is not for the world. Texts know the chat's colors
(`[c/FF8800:so]`), and `{key:NAME}` is what the player has bound to a key of the mod.

Everything drawn, played or hidden is said again each tick in `player_draw`; what is no longer said is gone.

**Lists.** A setting with `of = "tiles"` (or `items`, `npcs`, `projectiles`, `buffs`) and `default = ["Copper", "mymod:ore"]` is a list the player edits.
The code reads it with `set_list(name)` (numbers) and changes it with `change_list(name, &all)`, which saves it as if the player had done it. What
belongs to a mod that is off stays in the file and is not given to the code.

**Shaders** are GLSL with one function, `vec4 shade(vec2 at)`; `at` goes from 0 to 1. They know `size`, `camera`, `time`, `strength`, `own` (three
numbers from the code) and, over the screen, `scene(at)`.

**Loops.** A call into the game costs about 30 billionths of a second, so a hundred thousand in a tick are 3 ms. The plain values of NPCs, shots and the world
come together and are kept until something may have changed (`lately` in `rust/mods/api`), those by `exact` numbers and lists do not. Still, do not look at all NPCs from every shot:
`Npc::nearest` does it in one call. `tile_all_near` is called for some five thousand tiles each tick: name the tile (`tile_Campfire_near`) instead.

**Every value.** Beside the named ones (`npc::LIFE`) each plain number, switch, place and list of projectiles, NPCs, players, dust and the world can be
read and written: `rust/mods/api/src/fields/` has their numbers (made by `tools/mod-fields.py`). `n.exact(npc::X)` and `n.tell(npc::X, v)` for one value,
`in_list` and `set_in_list` for one of a list; `exact_of_world`, `set_of_world` and `world_part` for the world. Slot 255 of the players and slot 200 of the
NPCs is nobody: it can be read, as in vanilla, where a creature without a target aims at it. `act(act::…)` does what vanilla does by a method of its own
(strike, heal, transform, call a boss).

**Who may do what.** `projectile_NAME_can_damage`, `_can_hit_npc`, `_can_hit_player`, `_meets` (its own shape against a box), `_moves` (0: its speed does
not carry it), `_damages` (changes a hit before it lands), `npc_NAME_can_hit_player`, `_may_leave`, `_may_die`, `item_NAME_alt_use`.

**Blows.** `player_struck` changes the damage before any creature is struck, `player_hurts` before a player is hurt, `player_dodges` says that he is not,
`player_was_hurt` is told twice (before the sound, and when all is done), `player_died`. `player_weapon_damage` and `_crit` change what a weapon does in his
hand. An item also has `_uses_ammo`, `_uses_up` (one of it is about to be taken; asked once a use, 0 keeps it), `_use_speed`, `_style`, `_blade`, `_may_strike` and, for the right button on it, `_can_open` and `_open`; a tile
`_wire` and `_explodes`; an NPC `_born` and `_scaled`. The head of `rust/mods/api/src/lib.rs` has them all with what they are given.

**Things at tiles that keep something.** `tile_NAME_may_place` says whether it may stand there, `tile_NAME_placed` that it stands, `_laid` lays it out itself; `player_shift_click` comes before vanilla's own
way of moving an item. What the code keeps of the world it writes in `world_save` with `keep_text(Player(-1), name, text)` and reads with `kept_text` at the first `world_tick`; it lies beside the
world's file. An item that lies nowhere has a number from `facts("loose", 0)` on; the one at the pointer is 1,999,999. `facts` also does what only the game may do
(`becomes:item:stack:prefix`, `like:NUMBER`, `swap:NUMBER`, `room:NUMBER`, `into:…`, `put:…`, `chest:N`, `talk:N`, `sign:N`, `mount`): the head of each part of
`rust/crates/trs_game/src/mods/facts.rs` says with what. Changing what a player has goes only where one plays alone.

**Building in a new world.** In `world_generate`, `build(build::…)` does what vanilla's generator does at a place (tiles, chests, trees, slopes, paint), and
a `Chest` is filled through `item` and `put`. `act(act::SETTLE_WATER, …)` lets the water come to rest, `WIRE_RUNS` and `SKIP_WIRE` are for wires.

**With others.** Everyone needs the same mods with the same files; who has not is told what is missing. NPCs, tiles and items are sent by the game. A mod
sends its own things with `send_to` (to the server or, from it, to players) and reads them in `player_message` with `heard`. The server's value counts
for a setting with `shared = true`.
In `settings.toml` `group = "…"` is written over the settings that share it, and `titles = ["…"]` is what the player reads for `choices`. The mod's `description` is behind *About this mod*. *Mod Settings*, the settings of one mod and the Controls page have a search: type, and what has all the words in its name (a mod also by its settings, a setting by its description, a key also by its mod or the key it has) stays; Escape empties it. With a search *Reset all* is *Reset these*. A change in *Mod Settings* counts at the next tick, except for what the server says. `world_tick` runs only where the world is, `player_draw` only for the one who plays there.

**`awake()`** is called once, before anything else of the module. After a mistake in it, it is called again, so it can go on behind the step that failed (count the steps in a `static`).

**Limits.** A call may take one second (`player_draw`: ten; `world_generate` and `player_enter`: a minute), a mod may use 256 MB. A function that fails or takes longer is
left out until the next start and the chat says so once; the rest of the mod and the game go on. What the mod itself throws (`trs_mod::throw`, or asking for a
creature, shot or player that no list has, as `Main.npc[-1]` in C#) leaves nothing out: it ends that one call, and in the `ai` functions the game takes that one creature or
shot away, as vanilla does. (Only for modules built by `tools/build-mod.sh` or the translator, which show their `__stack_pointer`.) After 100 left-out functions (one that hangs counts as 34) the
whole mod is switched off. Code reaches the game only through the API: no files, no network.

**Without the mod** a world and a character still open: its things wait beside the save (`.mods`) and come back with it. Its tiles look like the ones they
are `like` meanwhile, and a chest keeps what is in it.

## How much a mod costs

`trs_host -world FILE -savedirectory SAVES/Modded --character FILE --ticks 900 --crowd 200,1000` plays without a window, with 200 NPCs and 1,000 shots of the
mods, and names each mod's share (`[MOD]`). The whole game has 16.7 ms for a tick. `--boss MOD:NAME` keeps one boss there, its life going down over the run, and `[BOSS]` says what it did.

Whether a creature can be aimed at: `n.can_be_chased(false)` (`true`: also what takes no damage now), or `npc::CHASED`, which is only read.

## Built into the game

Code can also be compiled in: `mods::hooks::Hooks` is the trait, `mods::baked::add(name, …)` registers it before the first game starts. It has no limits
and no protection. Its folder with `mod.toml` is needed all the same.
