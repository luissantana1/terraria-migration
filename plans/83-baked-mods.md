# Plan 83: mods built into the game

Status: plan, 2026-12-27. Nothing of it is built. Each sub-step starts on the user's word.

**What it is for (user, 2026-12-27):** big mods like Calamity and Fargo's, turned from C# into Rust by a mod translator, a project of its own that comes after
this. Its output is what this plan defines: one Rust crate a mod, one mod may need another. So B-3 is needed, not extra, and B-4 probably. Mods that people add
and remove stay WASM. Pictures and music are read from the user's own copy of the mod, never packed or committed.

## What is there now

- `mods/baked.rs`: `add(name, make)` registers code for a mod of that name; it uses the trait `Hooks`, as WASM code does. `tests/mods_same.rs` plays one creature's code
  baked and in WASM for 600 ticks, bit by bit the same.
- No program calls `add`: the game has no baked mod.
- `trs_host`, `trs_server` and `game_pair_check` lie in the crate `trs_game`. A mod's crate needs `trs_game`, so these programs cannot need the mod: a circle.
- `load::print` counts the `.toml` files and `mod.wasm`. Two games with the same folder but other baked code would be let in together and drift apart.
- A folder whose baked code is not in the program loads silently without its code.
- A baked mod that panics does not end the game (plan 82 says so, wrongly): `Host::guarded` catches it and writes it to the log, and that part of the tick is
  skipped again every tick. Its name is not told to the player.

## How it will work

**For the one who writes it.** `rust/mods/NAME/` as for every mod (`mod.toml`, items, pictures), with `code = "baked"` in `mod.toml` and a normal Rust crate in
`baked/` that uses `trs_game`. `tools/bake-mod.sh rust/mods/NAME` enters it in the list, `--out` takes it out. Then the game is built.

**What is on the list is in the program, nothing else.** Off: its code stays but does not run. Out of the list and built again: it is gone. Too many big ones:
builds of their own (editions) that share one data folder.

**In the programs.** A new small crate `trs_baked` holds the list and the three programs. `trs_client` calls the list too, because it makes new worlds itself. A
change of a baked mod builds only the mod and links; `trs_game` (minutes) stays as it is.

**For the player.** The mods built in are packed with the game and stand in Manage Mods marked "Built in": on and off as the others, off at first, no Delete. They
run only in games from the Mods menu. Files and code are always from the same build.

**Together.** The print takes in the baked code (a number made from its sources when it is built). A program without that code says "NOT LOADED: its code is not built into this game".

**Errors.** A panic is caught around each call: the mod is switched off with a message and its name, as with WASM. Not to be caught: a loop without an end, too deep
a recursion. What it had half changed stays changed.

**What it can do that WASM cannot.** All of the state (`&Game`) and every function of the game; own data of any kind; no cost per call. Later (B-3) take the place of
any function of the game.

**Saves.** Nothing new: things by `mod:name`, kept in `FILE.mods` when the mod is off.

## Sub-steps

| | What | Lines, roughly | Done when |
|---|---|---|---|
| **B-1** | `trs_baked`, the programs moved, `code = "baked"`, the print, catching, `bake-mod.sh`; build scripts and check scripts | 350-450 | the test creature runs baked in `trs_host`; without its code it is refused; a panic switches only it off |
| **B-2** | The example, packed with the game; "Built in" in Manage Mods; the guide | 250-350 | the user can play it from the Mods menu |
| **B-3** | Any function of the game replaced: a rule in `ModSource.cs` puts a point before a named function, the mod answers or lets vanilla go on | 200-400 | the example replaces one; games without mods play the same ticks |
| **B-4** | Optional: baked code in the window (own drawing, own screens), not only what `show.rs` offers | 300-500 | an own screen of a baked mod |

The example of B-2: an item that, while held, turns gravity around for every creature near the player.

## Decisions for the user (the first of each is recommended)

1. **How players get them:** packed with the game, "Built in" in Manage Mods, off at first / always on in games with mods.
2. **An error:** switches only that mod off / closes the world without saving.
3. **Drawing in the window (B-4):** left for later / now.
4. **How far now:** B-1 and B-2 together, then play / all to B-3.

## Mod translator (2026-12-27)

`../mod-translator/` (a project and git repository of its own) turns a `.tmod` into a mod folder with `mod.wasm`. Its `code/` is also an `rlib` that reaches the game only through `trs_mod`: what B-1 has to add is a second, native side of that crate's imports. Tried only with its own test mod so far.
