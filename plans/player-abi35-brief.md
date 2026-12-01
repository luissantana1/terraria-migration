# Player ABI 35 brief: hurt, death, respawn, teleport, status, contact (units 37..42)

Scope: plan 58 "ABI 35" and its "Size" paragraph. Pristine line numbers are in `terraria-reference/decompiled-pristine/Terraria/Player.cs`
(read only; never committed). Measured 2026-11-30 by matching braces.

## B1: the split (units 37..42)

| Unit | Name | Methods (pristine lines, count) | Lines |
|------|------|--------------------------------|-------|
| 37 | hurt | `Hurt` 38556-38953 (398); `KillMe` 39193-39348 (156); `KillMeForGood` 39175-39191 (17); `KillMe_DustExplosion` 39416-39446 (31) | 602 |
| 38 | dodge_dead_ghost | `ShadowDodge` 38382-38398 (17); `BrainOfConfusionDodge` 38405-38414 (10); `NinjaDodge` 38478-38524 (47); `UpdateDead` 17035-17194 (160); `Ghost` 6714-6849 (136); `SetOrRequestSpectating` 17344-17387 (44) | 414 |
| 39 | spawn | `Spawn` 37893-38069 (177); `Spawn_SetPositionAtWorldSpawn` 38165-38175 (11); `Spawn_SetPosition` 38346-38350 (5); `Spawn_SetPositionAtTeamSpawn` 38352-38370 (19); `Spawn_ForceClearArea` 38273-38294 (22); `CheckSpawn` 55321-55328 (8); `CheckSpawn_Internal` 55330-55378 (49); `FindSpawn` 55380-55397 (18); `RemoveSpawn` 55399-55421 (23); `ChangeSpawn` 55423-55459 (37) | 369 |
| 40 | teleport | `Teleport` 37772-37854 (83); `MagicConch` 56889-56953 (65); `Shellphone_Spawn` 56955-56972 (18); `DemonConch` 56974-57054 (81); `TeleportationPotion` 57056-57095 (40) | 287 |
| 41 | status | `StatusFromNPC` 22513-22791 (279); `StatusToNPC` 6500-6616 (117); `StatusToPlayerPvP` 6618-6712 (95) | 491 |
| 42 | onhit_contact | `OnHit` 6912-7033 (122); `CollideWithNPCs` 20534-20567 (34) and its helpers (to be listed in B2, the NPC contact attacks) | 156 + helpers |

Units 37..42 measure 2,319 lines of the named methods, plus the helpers that B2 lists (parry helpers, the CollideWithNPCs
helpers). The "about 3,300" of the plan includes those helpers. `Update_NPCCollision` is NPC unit 8: not duplicated.

The `Hurt`, `KillMe` and `OnHit` bodies call managed services (combat text, sounds, dust, netcode, damage tracker,
`PlayerDeathReason`). Those stay CALLs (the existing ids 96, 146, 606, 627 are reused where they exist).

Each unit is a file `rust/crates/terraria_rs/src/player/u37_hurt.rs` .. `u42_onhit_contact.rs`, with entries 592.. (16 per unit,
`PLAYER_ENTRY_*` from 592) and a C# partial `csharp/common/PortDiag/PlayerUnit37Hurt.cs` .. `PlayerUnit42OnhitContact.cs`.

## Status

- B1 (this commit): the split above. Nothing is ported yet.
- B2 (ids 592..677, stubs, C# rows and partials), B3 (ABI 35), B4 (31 rewriter hooks; the static spawn helpers 628..630 are not hooked, decided at unit 39), B5 (census phases: teleport items, NPC contact, entry-reach extended), B6 (checks: test 1113, census 48/48 phases, failures 0, native 0, both 600-tick arms match mybase): done in the scaffolding commit.
- Census gaps left for the gate: 594 KillMeForGood, 628..630 static helpers, 641..644 conch/shellphone/teleport-potion item uses (not reached by the item phases).
- Phase C (the ports, one unit at a time) and phase D (the gate and `trs_player_update_all`) follow.
