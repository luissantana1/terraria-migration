# Working on the port on another computer

Two parts are needed:

1. **GitHub:** the code, plans and notes. `terraria-migration` (public) and, beside it, `terraria-mod-translator` (private; sign in as its owner).
2. **One private file,** `port-private.tar.zst` (about 250 MB): the original's decompiled code, its program and texts, the test saves, the earlier agent's notes.
   The repository is public, so this file goes from computer to computer by USB stick or ssh and is **never** uploaded.

Without the private file the code does not even compile: three tables that `trs_lang` and `trs_ui` take in come from the original.

## On the old computer

Commit and push both repositories, then:

```bash
tools/pack-work.sh
```

It writes `port-private.tar.zst` and its `.sha256` beside the repository. Copy both to the new computer.

## On the new computer (Linux, x86_64)

**Programs:** git, a C compiler, zstd, python3, ffmpeg, SDL3 with its headers, Vulkan, Rust by `rustup`, and for both translators the .NET 10 SDK in `~/.dotnet`.
Terraria installed in Steam and started once; tModLoader too if mods are to be translated. 16 GB of memory; 10 GB of disk for a start (`rust/target` grows a lot).

```bash
rustup target add wasm32-unknown-unknown
```

```bash
~/.dotnet/dotnet tool install -g ilspycmd
```

**The folders** must lie side by side; where they lie does not matter:

```bash
mkdir -p ~/games/Terraria-port-decomp
```

```bash
git clone https://github.com/luissantana1/terraria-migration.git ~/games/Terraria-port-decomp/terraria-migration
```

```bash
gh repo clone luissantana1/terraria-mod-translator ~/games/Terraria-port-decomp/mod-translator
```

Then, in `terraria-migration`, with the place where the private file lies:

```bash
tools/setup-machine.sh ~/port-private.tar.zst
```

It overwrites nothing, links Terraria's own files and tModLoader from Steam (`TERRARIA=folder`, `TML=folder` for other places), and says what is still missing; `tools/setup-machine.sh --check`
says it again later.

**Build** (the first time without `--offline`, so cargo can fetch the libraries):

```bash
cd rust && cargo build --release -p trs_setup -p trs_client -p trs_game --bins --features trs_client/audio
```

**See that it works,** in `terraria-migration`:

```bash
tools/new-world-check.sh tools/capture/newcharacter.script
```

makes a character through the real menus without showing a window (pictures in `scratch-repro/new-world`). To play from the build: `tools/run-native-preview.sh`.
The translator: `./build.sh`, then `test/run.sh`, in `mod-translator`.

## What does not come along

- **Characters, worlds and translated mods of play:** the folder `Terraria-port-data` beside the AppImage. Copy it yourself if you want it there.
- Recorded comparisons, captures, `~/.cache/trs-worldgen*`, `~/.cache/trs-state`: large, and made again by the tools that read them
  (`tools/worldgen-seeds.sh`, `tools/start-state.sh`, `tools/play-ticks.sh`).
- A change that was not committed is in the private file as `uncommitted.patch`; the script puts it beside the repository and does not apply it.

## Two computers

Pull before starting, push when stopping; the private file only has to be made again when something in it changed (it says so in its first list,
`tools/pack-work.sh`). Never `git clean -x` here: the ignored folders are not disposable.
