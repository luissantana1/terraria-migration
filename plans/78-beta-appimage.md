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

The data folder is `Terraria-port-data` beside the program (see the end; until 2026-12-26 `~/.local/share/terraria-rs`), or `TRS_DATA`. Vanilla's saves are not read or written; to use a character or world, copy it into
`Saves/Players` or `Saves/Worlds`.

**"Compiling" on the player's side:** the code is compiled when the package is made, as in the recompilation projects; only the assets are prepared there.

**Found and fixed on the way:** the underworld's pictures had wrong names (`Images/Underworld_9` for `Images/Backgrounds/Underworld 9`, `BlackTile` for
`Black_Tile`), and a picture without a size made `underworld_layer` loop for ever: reaching the underworld froze the client. Every other image name in the
source was compared with the files: all there. Host command words may be quoted (folders with spaces). The host and the server find the texts by
`TRS_DATA` and `XDG_DATA_HOME` too.

**Limits:** needs glibc 2.43 or newer (built on this computer; an older base system would widen that), x86_64, Vulkan. Only the Linux Steam copy was tried. English
only. The menu lacks the original's social links and Resource Packs row (old gaps).

**The scene behind the menu (2026-12-26, asked for by the user):** `trs_client/src/menu_scene.rs`: sky, sun, moon, stars, clouds and hills pass by, with
the original's clock (a day in 27 s), its change of hills out of sight, and the sun and moon that can be dragged; after a world its own sky and hills go
on. `trs_present/src/bg_horizon.rs` adds the colours of sunrise and sunset, in worlds too, and mirrored background pictures are now mirrored. Compared with
the original at the same moments: `CAP_SCENE=title` of `reference/capture/VanillaCaptureProbe.cs`, with the lines `[menu scene]` the client prints at each
grab. Not there: the lens flare, the special looks while a secret-seed world is made, and the achievement for dragging the sun.

**After the first test on another computer (2026-12-26, asked for by the user):**
- **The port's folder is beside the program:** `Terraria-port-data` next to the AppImage (`$APPIMAGE`, only when the program runs from its `$APPDIR`) or `terraria-rs.exe`.
  The first-start window shows the path before it copies, and "Other place" makes that folder inside another one; `Terraria-port-folder.txt` beside the program
  remembers it (in the user's data folder when the program's folder cannot be written; then that is also the default). A complete folder from before in
  `~/.local/share/terraria-rs` or `%APPDATA%\terraria-rs` is offered to be moved; across drives it is copied and the old one stays. `--to FOLDER` for `--from`.
  `TRS_DATA` still orders a place, and nothing is written down then. Code: `trs_setup/src/place.rs`.
- **Wrong music at the start:** the hidden world behind the menu was heard (track 36, the underworld). The menu now has its own: 50 while everything loads, then 51;
  6 after the sun or moon was dragged, 89 on the credits page. For that, a track plays once and the game starts it again, as in the original (simple XACT sounds have
  no loop count; the player looped them for ever, so 50 never ended, nor 102). The music in play is written to `last-run.log`.
- **No pointer in the menu:** `DrawMenu`'s `DrawCursor` was never called. Also, SDL's mouse positions are now turned into pixels: with a screen scale of 110 %
  or 125 % the pointer did not reach the right and the lower edge, in worlds too.
- **Full screen:** without a saved choice the game starts in full screen (the user's decision); the menu's own full screen row works now.
