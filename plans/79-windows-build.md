# 79 - The beta for Windows (2026-12-26, asked for by the user)

`tools/build-windows.sh` makes `dist/Terraria-port-beta-windows-x86_64.zip` on Linux: one folder with `terraria-rs.exe` (start this one), `trs_client.exe`,
`trs_host.exe`, `trs_server.exe`, `SDL3.dll` and `data/` (tables, SDL's licence). As in plan 78 nothing of Terraria is in it; the first start asks for the
player's own copy. Everything lies in `Terraria-port-data` beside `terraria-rs.exe` (plan 78, end).

**Needs, once:** `mingw-w64-gcc`; `rustup target add x86_64-pc-windows-gnu`; SDL's `SDL3-devel-3.4.22-mingw.tar.gz` (github.com/libsdl-org/SDL) with its
SHA256SUMS in `~/.cache/trs-windows`, unpacked in `sdl/`. The script refuses libraries that are neither Windows' own nor in the folder.

**What differs from Linux in the code** (`cfg(windows)`): file creation time and the local clock (`files.rs`, `io.rs`); random numbers for joining from
`BCryptGenRandom` (`hello.rs`); Steam's folder from the registry (`root.rs`); the write guard also covers `My Games\Terraria` (`trs_saveguard`); no console
windows (`windows_subsystem`, `host_link::quiet`); 8 MB of stack for the main thread and the icon (`build.rs`). The content is copied without
`fs::copy`, whose count is 0 under Wine.

**Checked with the user's GE-Proton 11-7** (own prefix, not `~/games/proton-prefix`): first start with `--from`, new character, new world, play, Save & Exit,
back to the menu; Host & Play with a Linux player in it; real window and sound; `worldgen_check` built for Windows: `celebration` and `large` are the
same as vanilla's files, byte for byte.

**Not checked:** a real Windows (its graphics drivers, full screen, firewall and SmartScreen questions; the program is not signed); a Windows copy of
Terraria as the source; the first-start window itself under Proton (the setup ran by `--from`). Proton brings its own C maths library: on a real Windows
`sin`, `pow` and the like may round otherwise, so the same seed must be compared there too. The server's `priority` setting does nothing on Windows.
