# Terraria port

Terraria 1.4 as a native program in Rust, drawn with Vulkan. No C# is left in the game. The rule of the port: the same input gives the same
gameplay and the same look as the original, unless a difference was decided on purpose ([VALIDATION_RULES.md](VALIDATION_RULES.md)).

**This repository is public.** The original's decompiled code, its game files, pictures and recordings are never committed. You need your own copy of
Terraria to play: the port takes images, sounds and texts from it.

## Play it on another computer

A clone of this repository is **not** enough to play (see "Build"). Download one of the packages from this repository's
[Releases](https://github.com/luissantana1/terraria-migration/releases). They are made on the development computer, in `dist/`:

| System | File | Start |
|---|---|---|
| Linux, x86_64 | `Terraria-port-beta-x86_64.AppImage` | `chmod +x` the file, then run it |
| Linux, with the mod translator | `Terraria-port-with-mod-translator-linux-x86_64.zip` | unpack all of it, then start the AppImage in it |
| Windows, x86_64 | `Terraria-port-beta-windows-x86_64.zip` | unpack it, then start `terraria-rs.exe` |

Put the program in a folder where it can stay: its files go beside it.

1. Have Terraria installed there, or its folder copied there. Tried: the Linux Steam copy, 1.4.5.8 and 1.4.6.2.
2. The first start asks where it is: "My Steam copy" or "Another folder". It then shows where the copy, your characters, worlds
   and settings will be saved, and "Other place" changes that. The files are copied once (740 MB); this takes a moment.
3. The menu opens. Make a character and a world, or join a game.

**Needs:** a graphics card with Vulkan; on Linux also glibc 2.44 or newer (`ldd --version` shows it), so older distributions cannot run this AppImage.

**Where things are:** in the folder `Terraria-port-data` beside the AppImage or `terraria-rs.exe`, or where you chose (then `Terraria-port-folder.txt`
beside the program says where). Move the program and the folder together. Files of a version before 2026-12-26 (`~/.local/share/terraria-rs`,
`%APPDATA%\terraria-rs`) are offered to be moved at the first start. `Saves` holds characters, worlds and settings,
`last-run.log` what happened in the last run: send that file along with a report of a fault. The original's saves are never read or written; to use one
of them, copy it into `Saves/Players` or `Saves/Worlds`.

**After an update of Terraria,** or to choose another copy: start with `--setup`. `--from FOLDER` prepares from a folder without the window,
`--to FOLDER` says where to save.

**Full screen:** the game starts in full screen; Settings, Video, Resolution, "Go Windowed" changes it, and the choice is kept.

**Play together:** "Host & Play" in one computer's menu, join by address in the other's. Both need the same version of the port; it does not connect to
the original game or its servers. `trs_server` is the server without a window.

## State (2026-12-29)

| Part | State |
|---|---|
| Gameplay, world generation, saving | done |
| Own client: Vulkan, menus, sound | done |
| Multiplayer (own protocol), server program | built and checked by scripts, not yet played by a person |
| Threads | built and checked by scripts, not yet played by a person |
| Look like the original | built: V-1 to V-11 of [plan 80](plans/80-visual-parity.md); waits for a play test |
| Mod loader | built; how to write a mod: `docs/MODS.md` |
| Mods of tModLoader | the translator (`mod-translator/`; built in the zip) turns them into mods of the port; big ones are not complete |

**Known limits**
- Known differences are listed in plan 80.
- English only. No Steam features: no achievements or friends through Steam.
- The Windows version was only tried with Proton, never on a real Windows. It is not signed, so Windows may warn at the first start.

## Build

`rust/` is one cargo workspace. It needs the stable Rust toolchain, SDL3 and a C compiler:

```bash
cd rust && cargo build --release -p trs_setup -p trs_client -p trs_game --bins --features trs_client/audio
```

A fresh clone lacks the tables of names that come from the original (`idfields.tsv`, `netids.tsv`, the map's legend, the bestiary, the sort order of
texts). `tools/from-steam.sh` makes them from
your own Terraria of Steam, version 1.4.5.8: [MACHINE_REPLICATION_GUIDE.md](MACHINE_REPLICATION_GUIDE.md).

The packages, with what each script needs in its first lines:

```bash
tools/build-appimage.sh
```

```bash
tools/build-windows.sh
```

Tests: `cargo test --release` in `rust/`, one crate at a time with `-p`.

## What is where

| Folder | Content |
|---|---|
| `rust/crates/trs_game`, `terraria_rs` | the game's rules; programs `trs_host` (behind the client) and `trs_server` |
| `rust/crates/trs_client` | the window, input, drawing of a frame, sound |
| `rust/crates/trs_present`, `trs_world`, `trs_ui` | what is drawn: players, creatures, items; tiles and water; menus |
| `rust/crates/trs_render_vk` | Vulkan |
| `rust/crates/trs_worldgen` | world generation |
| `rust/crates/trs_setup` | the first start (`terraria-rs`) |
| `mod-translator/` | makes mods of the port from mods of tModLoader ([README](mod-translator/README.md)) |
| `reference/` | our tools that run the original for comparison: recorder, captures |
| `tools/` | scripts: packages, translator, captures side by side, checks |
| `plans/` | one file per step, with its status |

## For whoever works on it next

Read [HANDOFF.md](HANDOFF.md), then [CLAUDE.md](CLAUDE.md) and [VALIDATION_RULES.md](VALIDATION_RULES.md).
[PLATFORM_ARCHITECTURE.md](PLATFORM_ARCHITECTURE.md) and [PORT_PLAN.md](PORT_PLAN.md) hold the design; [LOG.md](LOG.md) and [STEPS.md](STEPS.md) the
early history, when Rust replaced the C# one piece at a time.
