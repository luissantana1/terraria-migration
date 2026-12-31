# Plan 83: mods baked into native code

Status: plan, written anew on 2026-12-31 on the user's word; nothing of it is built. Each step starts on the user's word. The first plan (2026-12-27) is at the end: it was made before the translator was there.

**What it is for:** Calamity and other big translated mods should cost less of each tick. Baking changes how fast a mod's code runs, not what is translated: what `report.md` says is left out stays left out.

## What was measured for it (2026-12-31, i7-1255U)

200 creatures and 200 shots with the user's mods, by samples, a compiler running beside it: 9.3 ms a tick with the packing. (Calamity as in the bench folder, Cheat Sheet and Recipe Browser as of `made` 21.)

| Who | ms | What baking can do about it |
|---|---|---|
| The mods' own code | 3.3 | native code is usually a little faster than WASM: a guess of 10 to 30 % |
| The game answering the mods | 1.9 | little; less copying |
| Going in and out of the mods | 1.0 | nearly all of it goes |
| The game itself, packing | 3.1 | nothing |

So **a guess of 1.5 to 2 ms of 9.3**, 15 to 20 %. It is not a wonder; step B-0 finds out before the rest is built.

- **Calamity's translated code compiles natively as it is:** 272 s (translating it makes WASM in about the same time), a library of 48 MB, with 14,604 functions for the game.
- The start of the game with these mods took 2.1 s and 2.8 s in two runs; what of it is loading compiled WASM (69 MB for all mods) is not measured apart.

## The way: one native library a mod

`mod.wasm` stays. Beside it the same `code/` is built as a native library (`.so`), and the game loads that in place of the module when it is there and fits. The game itself is not built again.

| | A library a mod (recommended) | Built into the game's program (the first plan) |
|---|---|---|
| Speed | the same | the same |
| To bake a mod | build that mod | build that mod, then link the game anew |
| Needs | the translator's folder | all of the game's sources, and tools to build it |
| A mod is new, off or gone | a file | another game program |
| Giving it to others | not needed: each bakes his own | a program with other people's mods in it: not allowed |
| Replace any function of the game | no | yes, for mods written for the port by hand |

Nothing the translator makes needs the last line. The second way stays open: `baked.rs` is there for it.

### How the two sides meet

- `trs_mod` has one list of the game's functions (`#[link(wasm_import_module = "game")]`). For native code the same list becomes a **table of functions** that the game hands over at the start. Not by name: `random` is also a function of the
  system's library, and the mod would get that one.
- The game's side of the table calls what `wasm.rs` calls now (`reach`, `show`, `wire`, ...). The part of `wasm.rs` that finds functions by their names, counts failures and measures time is shared by both, so a hook cannot be there in one and be missing in the other.
- The library has a number of the table's form. Another number: it is not loaded, and the mod runs as WASM.

### Where the libraries lie

In `ModCache/` beside the compiled WASM, not in the mod's folder, with a number made from `mod.wasm`, the table and the compiler. A mod translated again therefore runs as WASM until it is baked again. **A library that came with a copied mod folder is never
loaded:** native code can do anything on the computer, so only what was built here runs.

## What WASM gives for nothing, and what takes its place

| | WASM | Baked |
|---|---|---|
| A function of a mod fails | stopped; that function is left out | the same: caught in the library, before it goes back to the game. The game's own refusals go in as an answer and are thrown inside the library |
| A loop without an end | stopped after 10 s | the translator puts a look at a flag into the loops (some 7,000 in Calamity); after 10 s it throws |
| Calls too deep, memory broken | stopped | **the game ends.** A mark is left while a baked mod runs; the next start then takes WASM for it and says so. The world is as last saved |
| Memory | at most a fixed amount | no limit |
| Two games in one program (`tools/pair-check.sh`) | each its own copy | a library has one state: the first game gets it, the second takes WASM |

WASM therefore stays the usual way, and baking is switched on for mods that have shown that they work.

## The same game

A baked mod must do the same as the module, to the last bit, or a joined player with the other kind drifts apart. Three places where native Rust would differ, seen in the code:

1. **Sine, powers and the like** (some 2,300 places in Calamity) come from the system's library in native code, from Rust's own in WASM. Both get the same ones (`libm`, which is in the offline store).
2. **Rust's tables** (`HashMap`) have a random order in native code and a fixed one in WASM. The few in `rt` that are walked through get a fixed one.
3. **Numbers for places** (`usize`) are twice as wide: what `rt` calculates in them (hashes) is looked through.

What a module says of itself to others (`print`) stays as it is, made from the `.toml` files and `mod.wasm`: so baked and not baked can play together.

**The check, and it is a strong one:** the module is the measure. The same seed, world and sequence once as WASM and once baked: every value the mod asks for and sets, in order, as one number a tick. The first tick that differs names the function.

## Steps

| | What | Done when |
|---|---|---|
| **B-0** | **Try it.** The table, `trs_mod`'s native side and the shared part, just enough to run Calamity baked with `TRS_BAKED=1` in `trs_host --ticks` | the table above is measured again with it. **Less than 1 ms gained of a tick: stop, and the user decides** |
| **B-1** | **Make it safe and equal.** Failures, loops, the mark after a crash, the three differences, the check | a test mod that fails in every way costs only its function; three fights and a boss with Calamity are the same as WASM, 3,000 ticks each; all mod tests also run baked |
| **B-2** | **For the player.** `translate.sh --bake NAME` with the bar; in Manage Mods a button "Bake" / "Use the safe version" for a translated mod and the word "Baked" on its card; a mod translated again says "Bake again" | baked by clicks in the game, played, taken back |
| **B-3** | **For the packed translator** (the zip): Rust's native library and a linker that asks for nothing on the computer; about 100 to 200 MB more, a guess | a folder without the installed Rust bakes the test mod |
| **B-4** | Optional: values of creatures and shots read straight from the game instead of asked for; part of the 1.9 ms | measured first |

The window needs nothing: mods run in `trs_host` only. Windows needs nothing yet either: the translator does not run there.
The mods must be translated once more for B-1 (`made` 22), because of the loops.

## Decisions for the user (the first of each is recommended)

1. **The way:** a library a mod / built into the game's program.
2. **How far now:** B-0 alone, then the numbers / B-0 to B-2 in one go, unless B-0 says stop.
3. **When a mod is baked:** by a button for each mod / always after translating (Calamity then takes about twice as long).
4. **After a crash:** the next start takes the safe version by itself and says so / it asks.

---

# The first plan (2026-12-27), kept for mods written by hand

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
