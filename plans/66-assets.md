# Plan 66: assets: XNB textures, fonts, the atlas (platform step 4)

`PLATFORM_ARCHITECTURE.md` §7, §6.4 and §11 step 4. The game's content is read from the user's own install at runtime
and never redistributed; the repository holds no game data, and the tests build their XNB files by hand.

**Done when** (§11): world sheets load in the background with no frame over the spike budget. The spike budget here
is **33.3 ms** (two frames at 60 Hz), the donor's worst first-second frame after its 4 MB upload budget was 23-25 ms.

## What the install holds (measured)

`cargo run --release -p trs_assets --example survey` decodes all 16,005 XNB files with the real readers:
- 15,134 `Texture2D`, all in the `Color` format (premultiplied RGBA8): 550 Mpx in total, 2.2 GB as RGBA. So
  nothing loads everything: textures are streamed on demand.
- 863 `SoundEffect`, all 16-bit PCM (playback is step 8).
- 5 fonts, all **ReLogic's `DynamicSpriteFont`**, not XNA's `SpriteFont`: 38,636 glyphs on about 160 pages each
  (most pages are CJK). Their reader and layout were decompiled from `ReLogic.dll` (`DynamicSpriteFontReader`,
  `InternalDrawFast`, `MeasureString`); font pages load on demand like any texture.
- 3 compiled effects (only a reference for the GLSL rewrite, step 7).
- Tile and wall sheets: 1,131 files, 87 Mpx (`examples/sizes.rs`). A world uses about 245 of them (20 Mpx, donor).

## Pieces

1. **`trs_assets`** (new crate, no Vulkan or SDL):
   - `AssetRoot`: `TRS_CONTENT` or the usual Steam paths; keys such as `Images/Tiles_1`; exact case, then a cached
     case-insensitive scan; `..`, empty parts and absolute paths rejected; a missing install lists the paths tried.
   - `xnb`: versions 4 and 5, LZX via `lzxd` with XNB's block framing; generic reader names reduced to their short
     name (`ListReader`1`). Every read bounds-checked.
   - `Texture` (Color, plus DXT1/3/5 decoded in software in case), `Font` (DynamicSpriteFont, with `layout` and
     `measure` as vanilla does them), `Sound` (PCM16).
   - `stream`: one asset thread reads, decodes and pads (edge extrusion) textures; results come back on a channel.
   - `atlas`: shelf packer, tallest first per batch, on 4096² pages, with 2 px extruded padding.
2. **`trs_render`**: the scene becomes ordered **sprites** (texture, source rectangle, destination rectangle,
   premultiplied tint); a solid rectangle is a sprite of a white texel. `Renderer` gains `add_texture` (queued) and
   `texture_ready`.
3. **`trs_render_vk`**: the atlas as 4096² page images (see "Decision" below), uploads through per-frame staging
   buffers, **at most 4 MB per frame**, split by rows so a large sheet spreads over frames; nearest sampling,
   premultiplied blending (`One, InvSrcAlpha`, vanilla's `BlendState.AlphaBlend`).
4. **`trs_client`**: `TRS_LOAD=tiles,walls` streams those sheets while drawing; a font draws text; frame times are
   recorded, and the exit report gives the worst frame while loading.

## Checks

- Unit tests: XNB header and truncation, LZX (a stored block built by hand), textures (Color, DXT1), the font
  (reader, layout, measure, truncation), sounds (PCM, ADPCM rejected), key resolution, the packer (no overlap, in
  bounds, padding, determinism), extrusion, the streaming thread.
- Headless smoke test: textured sprites from a synthetic texture read back pixel by pixel, with an upload split over
  frames; validation clean.
- The install survey: 0 failures.
- The gate: the client streams all tile and wall sheets with validation on; worst frame under 33.3 ms; 0 validation
  messages.

## Decision: atlas pages are separate images, not one array texture

§6.4 says "4096² pages of a 2D array texture". Built that way first, the gate failed: growing an array texture means
recreating it and copying every old layer, and streaming the tile and wall sheets grew it 8 times (up to 9 layers,
512 MB copied), giving 6 frames over budget, the worst 175 ms. Each page is now its own image with its own descriptor
set. A new page is one allocation; its clear is recorded into the next frame with the uploads, so there is no copy
and no wait. Sprites are drawn in runs of the same page, as vanilla's SpriteBatch starts a new batch at each texture
change. Step 5's tile layers draw one run per page and layer. This is a renderer-internal choice: nothing outside
`trs_render_vk` sees it, and it changes nothing anyone sees on screen.

## Result (2026-12-05)

2,328 new lines (`trs_assets`, `trs_render::atlas`, `trs_render_vk/src/atlas.rs`, `trs_client/src/content.rs`, the
examples) plus 412 changed in the renderer, its smoke tests and the client.

**Run it:**
```
cd rust && cargo build --release -p trs_client
TRS_LOAD=tiles,walls TRS_EXIT_WHEN_LOADED=2 TRS_VALIDATION=1 ./target/release/trs_client
cargo run --release -p trs_assets --example survey
cargo run --release -p trs_client --example snapshot -- /tmp/out.png
```

**Evidence** (Intel Iris Xe, Mesa 26.2.5, release build, validation layer on):
- **The gate**, all 1,131 tile and wall sheets streamed while the window draws, three runs: loaded in 1.59-1.61 s
  (0.49-0.55 s of decoding on the asset thread), worst frame **28.4 / 26.1 / 25.4 ms** against the 33.3 ms budget,
  0 frames over, 0 validation errors or warnings. 360 MB uploaded, at most 4.19 MB in one frame.
- **The survey**: all 16,005 XNB files decode with the real readers, 0 failures (5 s).
- **Tests**: `trs_assets` 16 (XNB, LZX stored block, textures, DXT1, the font's reader, layout and measure, sounds,
  key resolution and escapes, extrusion, the streaming thread), `trs_render` 3 (the packer), `trs_render_vk` 5 unit
  and 7 smoke: solid sprites and blending; textured sprites sampling the right texels (1:1, scaled, tinted); a 9 MB
  texture uploaded over at least 3 frames under the budget, drawn only once complete; textures on two pages; bad
  texture data rejected; overflow counted; both shaders through `spirv-val`. Every smoke test asserts 0 validation
  messages.
- **A look at the output** (`examples/snapshot.rs`, PNG kept outside the repository): the dirt, stone and dirt-wall
  sheets in their real colours, an item, and a line of text in `Mouse_Text` with vanilla's border; an underline drawn
  at the measured width matches the text.

**Known limits:**
- **Packing while streaming is looser than in one batch:** arrivals are packed tallest first per frame, so the 1,131
  sheets took 11 pages (704 MB) where the earlier array build packed them into 9. A world needs about 245 sheets
  (2 pages); repacking or evicting unused sheets is a later optimisation if memory matters.
- **Sampling is nearest only.** Vanilla draws parts of the UI with linear filtering at UI scales other than 1; the
  second sampler comes with the UI (step 8).
- **Font pages load whole into the atlas on first use** (each page is one texture). Latin text uses one page; CJK text
  would add pages as it is drawn.
- No world is drawn yet (step 5): the client shows the sheets as a contact sheet.

## Extract once (2026-12-10)

The user needs Steam only for the asset extraction; after that the port must run without it. `trs-extract-assets`
(`rust/crates/trs_assets/src/bin/`, logic in `src/extract.rs`) copies the install's `Content/` (source: `TRS_CONTENT`
or the Steam paths, never the copy itself) to `owned_content_dir()`: `$TRS_DATA/Content`, else `terraria-rs/Content`
under `$XDG_DATA_HOME` / `~/.local/share` (macOS `~/Library/Application Support`, Windows `%APPDATA%`). It copies to
`Content.partial` and renames into place when every size checks; `--force` replaces an existing copy. Lookup order of
`AssetRoot::find`: `TRS_CONTENT`, the copy, the Steam paths.

Checked: 16,008 files (705 MB) copied, `diff -rq` against the install shows only the added `EXTRACTED.txt`; with
`HOME=/nonexistent` (no Steam path reachable) and `TRS_DATA` set, the `sizes` example decodes every `Images/` texture
from the copy. Unit tests in `extract.rs`. Nothing is decoded or converted yet (audio conversion, if wanted, is step 8).
