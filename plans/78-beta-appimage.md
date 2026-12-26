# Plan 78: the beta, one AppImage (2026-12-25, done; asked for by the user)

`tools/build-appimage.sh` makes `dist/Terraria-port-beta-x86_64.AppImage` (37 MB, not committed). It needs `~/.cache/trs-appimage` (the AppImage
project's `appimagetool` and `runtime`, downloaded with the user's OK, with checksums). Nothing of Terraria's content is in it.

**What starts:** `rust/crates/trs_setup` (program `terraria-rs`).
1. No complete data folder: a window (SDL's own 2D drawing, no Vulkan, no fonts) asks for the source, "My Steam copy" or "Another folder". Nothing is
   searched or copied before the player chooses. `--setup` shows it again, `--from FOLDER` does it without a window.
2. The folder is checked (content complete, `Terraria.exe` there, version). Tried: 1.4.5.8 and 1.4.6.2; another 1.4 gives a warning.
3. Copied: `Content`; the English texts out of `Terraria.exe` (`trs_assets::dotnet`); `menu.wld`, a plain world for the host behind the menu. The tables of
   names and numbers (`idfields.tsv`, `netids.tsv`) come with the package. `setup.txt` is written last.
4. `trs_client` starts with sound, the menu, a free port, and `Saves` in the data folder. If it breaks, a box shows the end of `last-run.log`.

The data folder is `~/.local/share/terraria-rs` (or `TRS_DATA`). Vanilla's saves are not read or written; to use a character or world, copy it into
`Saves/Players` or `Saves/Worlds`.

**"Compiling" on the player's side:** the code is compiled when the package is made, as in the recompilation projects; only the assets are prepared there.

**Found and fixed on the way:** the underworld's pictures had wrong names (`Images/Underworld_9` for `Images/Backgrounds/Underworld 9`, `BlackTile` for
`Black_Tile`), and a picture without a size made `underworld_layer` loop for ever: reaching the underworld froze the client. Every other image name in the
source was compared with the files: all there. Host command words may be quoted (folders with spaces). The host and the server find the texts by
`TRS_DATA` and `XDG_DATA_HOME` too.

**Limits:** needs glibc 2.43 or newer (built on this computer; an older base system would widen that), x86_64, Vulkan. Only the Linux Steam copy was tried. English
only. The black background of the main menu is an old gap (visual parity).
