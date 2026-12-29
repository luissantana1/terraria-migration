# Working on the port on another computer

Everything comes from three places; no file has to be carried over:

1. **GitHub:** the code, plans and notes. `terraria-migration` (public) and, beside it, `terraria-mod-translator` (private; sign in as its owner).
2. **Your own Terraria in Steam:** the scripts decompile it on the spot and make the tables the code needs. None of that may be committed or uploaded.
3. **The port itself** makes the test saves.

## Programs (Linux, x86_64)

git, a C compiler, zstd, rsync, python3, ffmpeg, SDL3 with its headers, Vulkan, Rust by `rustup`, and the .NET 10 SDK in `~/.dotnet`. Terraria installed in Steam and
started once; tModLoader too if mods are to be translated. 16 GB of memory; 15 GB of disk for a start (`rust/target` grows a lot).

```bash
rustup target add wasm32-unknown-unknown
```

```bash
~/.dotnet/dotnet tool install -g ilspycmd
```

(The second is for the mod translator. The decompiling below brings its own copy, of exactly the version it needs.)

## The folders

They must lie side by side; where does not matter:

```bash
mkdir -p ~/games/Terraria-port-decomp
```

```bash
git clone https://github.com/luissantana1/terraria-migration.git ~/games/Terraria-port-decomp/terraria-migration
```

```bash
gh repo clone luissantana1/terraria-mod-translator ~/games/Terraria-port-decomp/mod-translator
```

## The original, version 1.4.5.8

The port is made from Terraria **1.4.5.8**; Steam installs a newer one by now, which does not fit. Steam gives the older one to an account that owns the game, beside
the installed game (840 MB). Open Steam's console with this address (in a browser, or `xdg-open`):

```bash
xdg-open steam://open/console
```

and type there:

```
download_depot 105600 105602 4206021387845829879
```

When Steam says it is complete, in `terraria-migration`:

```bash
tools/from-steam.sh
```

It finds the files (or takes the folder Steam named: `tools/from-steam.sh FOLDER`), checks that they are the right ones, decompiles them, puts right what the
decompiler gets wrong (`tools/decompile-fixes.py`), compares every file with the list in `reference/original/`, compiles the result as a test and makes the tables. About a
minute on 12 cores. Afterwards the downloaded folder may go. What it makes: `../terraria-reference`, `pristine/`, `runtime/`, `build-pristine/`,
`~/.local/share/terraria-rs/lang`, and three tables in `rust/crates`.

## Build, and the test saves

The first time without `--offline`, so cargo can fetch the libraries:

```bash
cd rust && cargo build --release -p trs_setup -p trs_client -p trs_game --bins --features trs_client/audio
```

```bash
tools/make-sandbox.sh
```

What is still missing, at any time:

```bash
tools/setup-machine.sh --check
```

## See that it works

```bash
tools/new-world-check.sh tools/capture/newcharacter.script
```

makes a character through the real menus without showing a window (pictures in `scratch-repro/new-world`). To play from the build: `tools/run-native-preview.sh`.
The original beside the port: `tools/build-vanilla-capture.sh`, then `tools/capture-vanilla.sh surface` and `tools/capture-port.sh surface OUT`.
The code translator: `tools/worldgen-translate/run-state.sh --check`. The mod translator: `./build.sh`, then `test/run.sh`, in `mod-translator`.

## What is different from the first computer

- The test saves are new ones, not the same world: places named by number in some scripts of `tools/capture/` (cave, death, census) belong to the old world.
- The packages need a few more things, named in the first lines of `tools/build-appimage.sh` and `tools/build-windows.sh`.
- Characters, worlds and translated mods of play lie in `Terraria-port-data` beside the AppImage: copy that folder yourself if you want them.
- Recorded comparisons and `~/.cache/trs-worldgen*`, `trs-state` are made again by the tools that read them (`tools/worldgen-seeds.sh`, `start-state.sh`, `play-ticks.sh`).
- **If the old saves and the earlier agent's notes are wanted after all:** `tools/pack-work.sh` on the first computer, `tools/setup-machine.sh FILE` on the other. That file is
  private: by USB stick or ssh, never uploaded.

## Two computers

Pull before starting, push when stopping. Never `git clean -x` here: the ignored folders are not disposable.
