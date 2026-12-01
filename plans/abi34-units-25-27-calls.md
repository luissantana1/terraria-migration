# ABI 34 units 25-27: verified boundaries, statement counts, CALL inventory

Written 2026-11-30 for `plans/abi34-units-25-27-plan.md` steps 1-2. Source: pristine `Player.cs`, `UpdateBuffs` 9942-12155.
Nothing is ported here; this file is the input to the port. **Outcome (`6cd518c`):** every callee below is native or a CALL; the new ids are 602-612, plus 613-629 for the reads and writes that replaced the stops (list in `plans/player-abi34-brief.md`). The `GetProjectileSource_*` sources are built by the 602 executor (kind 0 general, kind 1 item-sourced); `TorchGodsFlavor` is CALL 612.

## Boundaries (verified by reading the lines)

- Prologue 9942-9951: `soulDrain` AddBuff, `Main.dontStarveWorld` UpdateStarvingState; loop head `for (int j = 0; j < maxBuffs; j++)`.
- Segment A (unit 25): 9942-10687. Loop head, the `buffType[j] == 1` branch and the MountType chain up to `== 134`. Line 10687 closes that branch.
- Segment B (unit 26): 10688-11393. `else if (buffType[j] == 135)` at 10688; line 11393 closes the last branch of B.
- Segment C (unit 27): 11394-12131. `else if (buffType[j] == 40)` at 11394; the chain closes at 12131 (after `== 79`).
- Post-loop epilogue (after the loop, once per UpdateBuffs call): 12133-12154 (`UpdateHungerBuffs()`, the luck sync, the lava vision and opacity clamps). 12132 closes the `for`.
- 12155 closes the method. The epilogue is the only code after the loop.

Correction (this version supersedes the earlier one). Brace matching (depth profile from 9942) puts the loop body's closing brace at 12132. The tail 12133-12154 is at method-body depth: it is the post-loop epilogue, run once per call, not per buff. The earlier per-iteration reading was wrong, and so was the boundary the earlier `buffs.rs` note gave (12080-12155). The design in `buffs.rs` is right: a matched branch ends with `next_buff`, and the loop end runs the epilogue at `AFTER_LOOP` (2900).

## Statement counts (regex count over the verified ranges; approximate)

| range | assignments and declarations | if-heads | continue | switch | call-only lines | CALL sites |
|---|---|---|---|---|---|---|
| A 9942-10687 | 192 | 150 | 4 | 0 | 34 | 40 |
| B 10688-11393 | 102 | 145 | 0 | 2 (11360, 11373) | 86 | 93 |
| C 11394-12131 | 252 | 137 | 4 | 1 (11415) | 38 | (in B/C/tail total 70) |
| C epilogue 12133-12154 (after the loop) | 6 | 5 | 0 | 0 | 1 | (in the 70) |

The 40/93/70 site counts are per call, from a line-numbered scan of method calls: 203 sites in total.
The `switch` statements are nested inside branches (not in the chain), so the chain itself is an if/else-if chain.

## CALL inventory

Status meanings: "native" means a ported Rust function already in `player/buffs.rs` or elsewhere, so no CALL; "existing" means an id already in `player.rs` (C# executor in `PlayerCalls.cs` or an armor file); "NEW" means an id that must be added (602 upward).

| callee | sites | segment | pristine lines (first 12) | status |
|---|---|---|---|---|
| BuffHandle_SpawnPetIfNeededAndSetTime | 56 | B | 11122, 11126, 11130, 11134, 11138, 11142, 11146, 11150, 11154, 11158, 11162, 11166 ... | native spawn_pet_if_needed_and_set_time (buffs.rs:480); host effect returned as a command |
| DelBuff | 44 | ABC | 10437, 10446, 10456, 10472, 10481, 10491, 10502, 10511, 10523, 10569, 10584, 10600 ... | native del_buff (buffs.rs:222) |
| Projectile.NewProjectile | 31 | BC | 10799, 11103, 11117, 11352, 11391, 11405, 11453, 11462, 11476, 11490, 11504, 11518 ... | NEW family (31 sites in B/C; argument shapes to group; a host spawn) |
| GetProjectileSource_Buff | 30 | BC | 11103, 11117, 11352, 11391, 11405, 11453, 11462, 11476, 11490, 11504, 11518, 11532 ... | NEW or native: no port found (30 sites) |
| AddBuff | 7 | AC | 9946, 11418, 11421, 11424, 11427, 11430, 11433 | native add_buff (buffs.rs:268) on this player; `player.AddBuff` (other object) is NEW |
| Lighting.AddLight | 4 | A | 10082, 10302, 10403, 10553 | existing CALL 596 (tile x/y ints, r/g/b floats); argument forms per site to check |
| UpdateBuffs_NebulaBuffs | 3 | A | 10533, 10537, 10542 | native nebula_buffs (buffs.rs:440) |
| Main.rand.Next | 3 | C | 11411, 11413, 11414 | native draw (equip.rs) |
| Vector2.Distance | 2 | A | 10314, 10333 | pure |
| UpdateBuffs | 1 | A | 9942 | the method header (9942), not a call |
| UpdateStarvingState | 1 | A | 9950 | NEW (managed method, withEmote: true) |
| mount.SetMount | 1 | A | 9970 | existing CALL 180 (MOUNT_SET_MOUNT) |
| Utils.Clamp | 1 | A | 10007 | pure |
| CanNPCBeHitByPlayerOrPlayerProjectile | 1 | A | 10314 | existing CALL 136 (CAN_NPC_BE_HIT) |
| nPC.FindBuffIndex | 1 | A | 10316 | NEW (NPC object) |
| nPC.AddBuff | 1 | A | 10318 | NEW (NPC object) |
| ApplyDamageToNPC | 1 | A | 10322 | existing CALL 135 (APPLY_DAMAGE_TO_NPC) |
| player.FindBuffIndex | 1 | A | 10337 | native find_buff_index (buffs.rs:209) |
| player.AddBuff | 1 | A | 10339 | NEW (other player object) |
| PlayerDeathReason.ByOther | 1 | A | 10343 | pure value (argument of KillMe, CALL 146) |
| player.Hurt | 1 | A | 10344 | existing CALL 96 (HURT_BY_OTHER) if the arguments match; per site |
| NetMessage.SendPlayerHurt | 1 | A | 10347 | NEW (network message) |
| FindItem | 1 | B | 10795 | existing CALL 565 (FIND_ITEM) |
| GetProjectileSource_Item | 1 | B | 10799 | NEW or native: no port found (1 site) |
| UpdateAbigailStatus | 1 | B | 10961 | NEW (managed method) |
| UpdateStormTigerStatus | 1 | B | 10981 | NEW (managed method) |
| TorchGodsFlavor | 1 | B | 11084 | ported in u21_place_tiles.rs as a private fn; needs a pub entry point to reuse |
| Kill | 1 | C | 11756 | existing CALL 146 (KILL_ME_BY_OTHER) if the arguments match; per site |
| WorldGen.SolidTile3 | 1 | C | 11898 | NEW (world read; no world input field for it) |
| Vector2 | 1 | C | 11955 | pure |
| RemoveAllGrapplingHooks | 1 | C | 11967 | existing CALL 530 |
| UpdateHungerBuffs | 1 | C | 12133 | NEW (managed method) |

## Notes for the port

- Thirteen callees need new ids: `player.AddBuff` (other object), `nPC.AddBuff`, `nPC.FindBuffIndex`, `NetMessage.SendPlayerHurt`, `UpdateStarvingState`, `UpdateHungerBuffs`, `UpdateStormTigerStatus`, `UpdateAbigailStatus`, `Projectile.NewProjectile` (a family), `GetProjectileSource_Buff`, `GetProjectileSource_Item`, `WorldGen.SolidTile3`, `TorchGodsFlavor` (if reused as a call).
- `Projectile.NewProjectile` (31 sites, B and C) is the largest item: it needs an argument-shape decision before any port.
- The body is a `for` loop with `continue`; the port needs loop flattening in the generator (the loop variable `j` persisted in `state.locals`, `continue` as the next-buff hop), which the equip generator did not have.
- Existing ids with per-site argument checks: `Lighting.AddLight` (596), `player.Hurt` (96), `Kill` (146).
- Pure: `Vector2.Distance`, `Vector2`, `Utils.Clamp`, `PlayerDeathReason.ByOther`.
