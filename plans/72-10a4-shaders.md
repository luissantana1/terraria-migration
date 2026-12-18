# Plan 72, 10a.4: shader check (the user's "Check in 10a.4")

Date: 2026-12-18. Scope: the shader part of 10a.4 only. The tile feed (trs_client world files, `HostTransport.cs`) is another agent's work and is not touched here; plan 72 is not edited. No Rust, GLSL or C# file changed; nothing was built into a new pipeline, because nothing vanilla binds is missing.

## Result

- **Every PixelShader pass that vanilla binds is covered.** 57 passes are bound in pristine: 16 misc (`misc/m00-m15`), 40 armour dye (`dye/p00-p39`), and pass 0 `Default` (the sprite path, through `sprite.frag`). The 7 other passes are unbound in vanilla (ArmorSilverTrim 6, ArmorPlaid 19 and 21, ArmorDev 20, ArmorBasicColor 23, ArmorForceField 45, FinalFractal 54). Nothing needs porting.
- **TileShader:** passes 0-43 are bound and have GLSL (`tile/p00-p43`) with device checks (`tile_gpu.rs`, families A-C). Pass 44 is unbound. The tree-top and cage-top family (T) is not a shader gap: the same passes and their settings exist, but the port does not draw tree tops, branches or the cage lid yet (a draw-path gap, plan 67).
- **ScreenShader:** unchanged (23 bound passes covered; 0, 1, 2, 9 unbound).
- Build: `cargo build --release --offline --workspace` finished with 0 errors (the warnings are the existing ones). No tests were added or run, since no crate was touched.

## Table: PixelShader.xnb (the eight names)

Pristine: `pristine/Terraria`. Name lookup is by pass name (`ShaderData.Apply`: `CurrentTechnique.Passes[_passName]`, the first pass of that name). Searched every text file in `pristine/Terraria` (C#, data files) for each literal name, and for computed keys (`"Armor" +`, `BindShader(... + ...)`), and checked every `Passes[` index use.

| Effect | Pass | Used by vanilla? | Where (pristine) | Rust shader | Status after |
|---|---|---|---|---|---|
| PixelShader | 0 `Default` | yes | `Passes[0].Apply()` at `UI/ItemSlot.cs` 2533, `Graphics/Shaders/HairShaderDataSet.cs` 35 (no-dye hair), `Graphics/EmpressBladeDrawer.cs` 30, `RainbowRodDrawer.cs` 20, `Renderers/FlameParticle.cs` 67, `LightDiscDrawer.cs` 20, `Renderers/MapHeadRenderer.cs` 72, `GemStaffShotDrawer.cs` 27; `GameContent/Dyes/TeamArmorShaderData.cs` 25 (team colour 0) | `sprite.frag` (`texture * v_color`) | covered by reading (see below); no GPU check run |
| PixelShader | 6 `ArmorSilverTrim` | no | no literal or computed key (the bound pass is 5 `ArmorColoredAndSilverTrim`) | none | not ported (nothing binds it) |
| PixelShader | 19, 21 `ArmorPlaid` (duplicate name) | no | none | none | not ported |
| PixelShader | 20 `ArmorDev` | no | none | none | not ported |
| PixelShader | 23 `ArmorBasicColor` | no | none | none | not ported |
| PixelShader | 45 `ArmorForceField` | no | none (the bound pass is 47 `ForceField`, misc) | none | not ported |
| PixelShader | 54 `FinalFractal` (fragment) | no | `Initializers/DyeInitializer.cs` 475: `Misc["FinalFractal"]` is `new MiscShaderData(pixelShaderRef, "FinalFractalVertex")`, so the bound pass is 55 | none for 54 | not ported; pair 55 is `misc/m01.frag` (generated; `misc_gpu.rs` covers all 16 misc passes) |

Other PixelShader rows for reference: misc 16 (`m00-m15`, all bound), dye 40 (`dye/p00-p39`, all bound; `dye_gpu.rs` covers the 40). The 40 dye passes are every bound non-misc pass except `Default` and `FinalFractal`: 46 non-misc passes minus the 6 unbound armour passes.

### How pass 0 `Default` was checked

- The disassembly (`~/.cache/xnb-shaders/work-7g1b/PixelShader.asm`, the block under `technique 0, pass 0, state 0`, blob size 224, equal to the status file's `ps_bytes` 224 for pass 0): `ps_2_0`, `texld r0, t0, s0`, `mul r0.xyzw, r0.xyzw, v0.xyzw`, `mov oC0, r0`. The next block (pass 1 `ColorOnly`) multiplies by `r0.w` instead, so the two are different and the header order is as read.
- `sprite.frag` (the port's default sprite path): `out_color = texture(atlas, v_uv) * v_color`. Same operations, same order, no uniforms, no constants. Vanilla's `Default` is the "no dye" path (`HairShaderDataSet` applies pass 0 when `shaderId` is 0), so the port's plain sprite draw matches it.
- Verified by reading only: no GPU run and no CPU-reference run was done for pass 0. The FNA/XNA SpriteBatch default effect is not `PixelShader.xnb` at all, so the port does not need a separate pass 0 pipeline. The only risk is a difference in the sprite vertex colour path, which is outside this table.

## Table: TileShader.xnb (family T and the rest)

| Effect | Pass | Used by vanilla? | Rust shader | Status after |
|---|---|---|---|---|
| TileShader | 0-27 (family A) | yes (paints 31, 1-27) | `tile/p00-p27` | covered (`tile_gpu.rs`, family A) |
| TileShader | 28-39 (family B) | yes (special-group tiles) | `tile/p28-p39` | covered (family B) |
| TileShader | 40-43 (family C) | yes (paints 28-30, wall hacks) | `tile/p40-p43` | covered (family C) |
| TileShader | 44 | no (`ConvertPaintIdToTileShaderIndex` never selects it) | none | not ported |
| TileShader | T: tree tops, branches, cage tops (passes 0-43 with the tree/cage settings) | yes, by the special draws | the same tile passes; settings in `trs_world/src/draw/paint.rs` and `paint_settings.rs` | **blocked on the draw path, not on a shader**: the port draws neither tree tops nor branches (plan 67 open items, "tree tops and the other special passes"), and the cage lid is not ported (`trs_world/src/draw/tiles.rs` 673). Shader work for T is done when those draws land. |

## Table: ScreenShader.xnb

23 bound passes (3-8, 10-26) have `screen/s03-s26` (less `s09`). Passes 0, 1, 2 and 9 are unbound in pristine (plan 69 s1). Unchanged.

## Needs the user

- Nothing to decide for 10a.4 shaders: no unbound pass is ported, and no pass is missing.
- Plan 67's tree-top and cage-lid draws are the gate for family T; that is a world-draw decision, not a shader one.
- The sprite pass 0 equality is by reading; if the user wants a numeric check, a CPU-reference run of pass 0 against `sprite.frag` is a small add (not done, no crate changed).
