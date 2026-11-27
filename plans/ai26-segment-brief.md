# Style 26 segment port: shared brief

Terraria's projectile AI is being ported from C# to Rust. Policy right now is "port first, validate later": the port
must build and run without crashing; exact parity is checked in a later pass, but aim for it (same arithmetic, same
order of random draws).

Style 26 (pristine `Projectile.AI_026`, lines 59104-66072 of
`/home/luis/games/Terraria-port-decomp/terraria-reference/decompiled-pristine/Terraria/Projectile.cs`) is split into
segments. **Read the contract comment above `fn ai26_advance` in
`/home/luis/games/Terraria-port-decomp/terraria-migration/rust/crates/terraria_rs/src/projectile.rs` first** (phase
ranges, the `AI26_NEXT` hand-off, the shared `scratch_2` bits and `num`, scratch/extra slots, command and presentation
id ranges). The entry section (phases 0-99), the leash (300) and the tail (1000) are already written there.

## Your files (edit only these)
- Rust: `rust/crates/terraria_rs/src/projectile/ai26_<seg>.rs`, function `ai26_seg_<seg>` (a child module of
  `projectile`, so `use super::*;` gives you every private helper and type in projectile.rs).
- C#: `csharp/common/PortDiag/ProjectileStyle26<SEG>.cs`, method `ExecuteStyle26<SEG>Command(Projectile p, ref
  NativeProjectileKillCommand command, ref NativeProjectileSchedulerHostResult result)`: return true only for your own
  host command kinds and your own presentation ids (`command.Kind==3`, `command.Ints[0]` in your range); false otherwise.
  For your host commands always end with `Pack(p,ref result.Record,ref result.Aux);result.HasProjectileDelta=1;` (the
  pump treats every kind 122-179 as returning the projectile). Return values: `result.IntValue/FloatValue/BoolValue`.

## How the pump works
- Your function is called with `state.phase` in your range. Run pristine's logic on `state.record` (a
  `ProjectileRecord`; flags_0 bits: 8 friendly, 12 netUpdate, 15 tileCollide, 21 hide; flags_1 bit 4 shouldFallThrough).
  Owner: `players[state.record.owner as usize]` (`ProjectileAiPlayer`); NPCs: `npcs` (`ProjectileAiNpc`, `chaseable` =
  CanBeChasedBy); other projectiles: `peers` (`ProjectileAiContextPeer`). Per-tick facts: `state.input`
  (`ProjectileAiContextInput`; e.g. `ai67_petting` = flag9, `projectile_frames`, `my_player`, `net_mode`,
  `time_for_visual_effects`, `max_tiles_x/y`).
- Whenever pristine needs the host, yield: set `state.phase` to where to resume, `state.waiting=kind`, return
  `Ok(command)` built with `p25_ai_command(kind)`. The result comes back on resume as `host_value` (int), `host_float`,
  `host_bool`, and for host commands the projectile delta already applied to `state.record`. Kinds:
  - `P25_AI_RNG_RANGE` (1): `ints[0..2]` = a,b → `host_value = Main.rand.Next(a,b)`.
  - `P25_AI_RNG_FLOAT` (5): `host_float = Main.rand.NextFloat()`. (Draws that need a double, e.g. `RotatedByRandom`,
    `NextVector2Circular*`, `Next(int)` used as `NextDouble`, must happen in C#: put them in a host command.)
  - `P25_AI_KILL` (2): C# calls `Kill()`; code after it continues if pristine continues.
  - `P25_AI_PRESENTATION` (3): `ints[0]` = your id, `ints[1..]`/`floats[..]` = parameters. C# sees the projectile in its
    current state. Use for dust, gore, sound, light, particles; random draws inside them are fine and stay in order.
  - `P25_AI_SPAWN` (4): `ints` type, damage, owner; `floats` x, y, vx, vy, knockback, ai0, ai1 (`NewProjectile`).
  - Your host commands: anything touching the player, the world, other entities, or random draws that need doubles.
    Queries for facts not in the inputs (an owner field, a tile property) are fine as host commands returning
    IntValue/FloatValue/BoolValue.
- Locals that must survive a yield go in `state.scratch_0/1` and `state.extra[0..6]` (f32 via `to_bits`). Locals from
  earlier segments: use the `scratch_2` accessors (`ai26_bit`, `ai26_set_bit`, `ai26_num`) and `Ai26::of(type)`.
  If pristine assigns one of those shared locals (flag2/flag3/flag4/flag5/flag29/flag30, num), write it back.
- When your pristine range ends without a `return`, set `state.phase` to the next segment's first phase and return
  `Err(AI26_NEXT)`. A pristine `return` is `return Ok(KillCommand::default())`. Use `Err(-4)` for an impossible phase.

## Pristine semantics to keep
- `Center` = position + (width/2f, height/2f) (float halves); explicit `(float)(width / 2)` stays an integer half.
- FNA `Vector2 / float` is a reciprocal multiply (`v * (1f/d)`); `Vector2.Normalize` = `xna_normalize_f32`;
  `SafeNormalize` = `safe_normalize_or`; `ToRotation` = `to_rotation` (double atan2); `Math.Sqrt` on floats is computed
  in double and cast back; `(double)x < 0.1` compares in double; `MathHelper.Clamp` = `clamp_xna`; `Math.Sign` =
  `math_sign`; `AngleTowards` = `angle_towards`; `AngleLerp` = `angle_lerp`; `MoveTowards` = `move_towards`;
  `GetLerpValue(clamped)` = `p25_lerp_value`; `RotatedBy` = `rotated_by`; `ToRotationVector2` = `to_rotation_vector`.
- Native world readers (crate::tile_grid / crate::collision_remaining): `projectile_solid_collision`,
  `projectile_tile_collision_basic` (Collision.TileCollision without fall-through), `projectile_step_up` (StepUp; see
  its use in projectile.rs), `projectile_worldgen_solid_tile` (WorldGen.SolidTile), `projectile_tile_bits` (Main.tile:
  present, active, inActive, halfBrick, slope, platform), `projectile_can_hit`, `projectile_can_hit_line`,
  `projectile_world_point_solid`. Grep projectile.rs for more helpers (`minion_in_range`, `can_hit_with_own_body`,
  `p25_chase_velocity`, ...). If something is missing, write it in your own file.
- Look at `ai67_advance` and `ai62_advance` in projectile.rs for the house style (dense one-line phases, closures for
  `cmd`/`present`, borrow patterns).

## Build and report
- `cd /home/luis/games/Terraria-port-decomp/terraria-migration/rust && cargo build --release` must finish with no errors.
- C#: `flock /tmp/claude-1000/-home-luis-games-Terraria-port-decomp/5726d07d-f77e-4464-b95f-cfab9cdc28a3/scratchpad/build.lock /home/luis/games/Terraria-port-decomp/terraria-migration/tools/build-server.sh`
  must report `errors=0` (errors in other people's files: wait a minute and rerun; other agents are editing in
  parallel).
- Do not run the game/oracle, do not commit, do not edit files other than yours.
- Report concisely: phases used, host commands and presentation ids with what they do, anything approximated or
  skipped, shared locals you wrote, and anything in the contract that did not fit.
