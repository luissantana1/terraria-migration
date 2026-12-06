# Plan 65: SDL3 window, Vulkan bootstrap and the `Renderer` trait (platform step 3)

`PLATFORM_ARCHITECTURE.md` §5, §6.1 and §11 step 3. This is the first piece of the native client that replaces FNA.
It draws no game content yet: textures are step 4, the world step 5, input actions step 9.

**Done when** (§11): a window and swapchain, and a frame with zero validation messages, on Linux. Windows and macOS
are tested later on real hardware; the portability rules hold from the start.

## Crates (new, in the `rust/` workspace)

| Crate | Role | Depends on |
|---|---|---|
| `trs_platform` | SDL3: window, HiDPI drawable size, events, frame limiter, Vulkan instance extensions and surface | `sdl3`, `ash` |
| `trs_render` | the `Renderer` trait, `Scene`, `FrameStatus`, `FrameStats`; no Vulkan, no SDL | — |
| `trs_render_vk` | the Vulkan implementation (`ash`, `gpu-allocator`); shaders compiled by `naga` in `build.rs` | `trs_render`, `ash`, `gpu-allocator`, `naga` (build) |
| `trs_client` | the binary: opens the window and draws a test scene | all three |

Rules:
- No SDL type leaves `trs_platform`; no Vulkan type leaves `trs_render_vk` except through `ash` handles passed to
  the platform for surface creation. A fallback (sdl2, winit, `wgpu`) stays a one-crate change.
- SDL video and event calls only on the main thread. Step 3 renders on the main thread too; the render thread comes
  with the simulation thread (step 11).
- SDL is linked from the system library for development. Building it from source and linking statically
  (`sdl3/build-from-source-static`) is the `trs_platform` feature `static-sdl`, for release builds.
- The workspace's `default-members` is still only `terraria_rs`, so a plain `cargo build` / `cargo test` (every
  `tools/*.sh` script) builds what it built before and needs no SDL. The client builds with `cargo build -p trs_client`;
  all tests run with `cargo test --workspace`.

## Pieces

1. **Platform:** `Platform::new(title, w, h)`, `poll_events`, `drawable_size` (pixels), `vulkan_instance_extensions`,
   `create_surface`, window modes (windowed, borderless, fullscreen), `FrameLimiter` (60/120/144/240/none).
   Events are our own type. Key events carry the SDL scancode value as a plain number (USB HID usage) until step 9
   ports vanilla's input layer (`Terraria/GameInput`) as the action layer.
2. **Vulkan base:** instance (Vulkan 1.1 baseline; portability enumeration on macOS; `VK_EXT_debug_utils` and
   `VK_LAYER_KHRONOS_validation` when present and asked for), the debug messenger counting errors and warnings,
   device choice (graphics+present queue, swapchain, dynamic rendering; discrete > integrated > other), one queue.
   Devices without dynamic rendering are rejected with a clear error.
3. **Swapchain:** B8G8R8A8 UNORM/SRGB, FIFO by default, MAILBOX or IMMEDIATE when vsync is off; recreated on
   out-of-date, suboptimal and resize; size 0 (minimized) skips frames.
4. **Frames in flight:** 2, each with a command pool and buffer, an image-available semaphore and a fence; one
   render-finished semaphore per swapchain image.
5. **Memory:** `gpu-allocator`; device-local buffers filled through a staging buffer; per-frame host-visible buffers
   for per-frame data.
6. **Shaders:** GLSL 450 in `trs_render_vk/shaders/`, compiled to SPIR-V by `naga` in `build.rs`, embedded with
   `include_bytes!`. Known workarounds (§6.1): no `ADJUST_COORDINATE_SPACE`; separate `texture2D` + `sampler`;
   `naga`'s `wgsl-in` feature for the GLSL frontend to compile. Tests run `spirv-val` when installed.
7. **Test pipeline:** solid rectangles in pixel coordinates, instanced from a per-frame buffer (the first piece of the
   2D sprite layer, §9). The unit quad is a device-local buffer uploaded through the staging path.
8. **`Renderer` trait:** `resize(w, h)` ((0, 0) = minimized), `render(&Scene) -> FrameStatus` (Rendered | Skipped),
   `stats() -> FrameStats` (frames, skipped frames, swapchain rebuilds, validation errors and warnings).
   `VulkanRenderer::new_headless` renders to an offscreen image and `read_pixels` reads it back, for tests.

## Checks

- `cargo test --release` for the new crates: SPIR-V validity (`naga` and `spirv-val`), the frame limiter, the
  rectangle packing, and a headless render read back pixel by pixel with zero validation messages (skipped when no
  Vulkan device exists, required with `TRS_REQUIRE_GPU=1`).
- `trs_client` with `TRS_EXIT_AFTER_SECS`, `TRS_TEST_RESIZE=1` (scripted resize, minimize, restore) and validation
  on: frames drawn, swapchain rebuilt, zero validation errors or warnings; exit status 1 otherwise.
- The existing `terraria_rs` tests still pass (the workspace grows; nothing in it changes).
- No gameplay test: nothing in the simulation changes.

## Not in step 3

| Item | Step |
|---|---|
| XNB textures, fonts, atlas | 4 |
| Tile, wall and liquid layers | 5 |
| Vanilla input actions (`GameInput`) on SDL | 9 |
| Audio stream | 8 |
| Render thread | 11 |
| Windows and macOS runs on real hardware | later, by the user |

## Result (2026-12-05)

Built as planned, in 2,256 lines (Rust, GLSL and tests):
- `trs_platform`: window, events, `FrameLimiter`;
- `trs_render`: the trait;
- `trs_render_vk`: `context.rs` (instance and device), `swapchain.rs`, `lib.rs` (frames, buffers, the rectangle
  pipeline, the headless target) and `shaders/rect.vert|frag`;
- `trs_client`: the binary.

Plan 66 (step 4) replaced the rectangle pipeline with textured sprites from the atlas; a solid rectangle is now a
sprite of the white texel.

**Run the client:**
```
cd rust && cargo build -p trs_client
TRS_EXIT_AFTER_SECS=8 TRS_TEST_RESIZE=1 TRS_VALIDATION=1 ./target/debug/trs_client
```

**Evidence** (Intel Iris Xe, Mesa 26.2.5, validation layer 1.4.363):
- Tests: the whole workspace passes in release (`terraria_rs` 1,509, unchanged; 11 new).
  - 3 platform: the frame limiter.
  - 5 backend: format, present mode and extent choice; rectangle layout and clipping.
  - 3 smoke: a headless frame read back pixel by pixel (overlap and half-transparent blending); an empty scene and the
    overflow count; both shaders through `spirv-val`. They ran with the validation layer on and `TRS_REQUIRE_GPU=1`:
    0 errors, 0 warnings.
- Wayland, debug build, validation on, `TRS_TEST_RESIZE=1`: 276 frames, 4 swapchain rebuilds, 0 validation errors
  or warnings, exit status 0. HiDPI: a 1280×720 window has a 1408×792 drawable (scale 1.1).
- X11 (`SDL_VIDEODRIVER=x11`), same script: 442 frames, 5 rebuilds, 0 messages; after the restore it is back at
  60 fps.
- Vsync off: about 4,300 fps uncapped (debug build); `TRS_FPS_CAP=144` holds 145 fps.

**Found and fixed while testing:** a minimized window has nothing to draw and no vsync to pace the loop, so the
client spun at about 250,000 skipped frames a second. It now sleeps 10 ms per loop while minimized (100 event polls a
second).

**Known limits:**
- **Wayland cannot un-minimize a window from the program** (xdg-shell has no such request; the donor engine hit the
  same). The scripted restore takes effect only when the compositor reconfigures the window, and after it the
  compositor paced the window at about 30 fps. On X11 the restore works at once. A player restores the window from
  the desktop, so this only affects the scripted test.
- Windows and macOS (MoltenVK) have not run it: the portability parts (enumeration flag, `portability_subset`) are in
  place but untested until the user has the hardware.
- The release build with SDL built from source (`static-sdl`) has not been built yet; it needs the SDL source build
  (CMake) and is only needed for distribution.
