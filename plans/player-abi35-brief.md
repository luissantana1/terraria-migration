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
- Census gaps left for the gate: 594 KillMeForGood (not reached: it deletes the character's save file when it is not a server-side character, so no census reach; a gate reach needs ServerSideCharacter or a file-free path), 641..644 conch/shellphone/teleport-potion item uses (not reached by the item phases). The static spawn helpers 628..630 are dropped from the gap list: they are native helpers of unit 39 (called inline from the instance ports, no hook), decided by the coordinator.

## C: unit 37 hurt (done 2026-12-01)

Ported and admitted: `Hurt` 592 (player/u37_hurt.rs `hurt`), `KillMe` 593, `KillMeForGood` 594, `KillMe_DustExplosion` 595. CALLs 720..767 (player.rs `PLAYER_CALL_HURT_*` / `PLAYER_CALL_KILL_*`, executors in `csharp/common/PortDiag/PlayerHurtCalls.cs`, dispatched from PlayerCalls.cs). The phase maps are in the u37 file. Managed Player methods that the bodies call are CALLs of side effects (StopVanityActions, PlayHurtSound, DropItems, DropTombstone, ...), not ported here; the ABI 35 audit (gate D) lists them as exceptions. `Hurt`'s bools pack into one int (bit order in player.rs). CALL 627 calls the `Hurt` wrapper, which runs native as a nested entry.
Census 7,000 ticks: 48/48 phases, failures 0, ready=1, unit 37 native 416 (Hurt 332, KillMe 2, KillMe_DustExplosion 82), managed 0 for 37. The phase outcomes match the run without native Hurt. RollLuck's census count (entry 563) varies between runs of the same code (3036, 2004, 1880, 1181; managed 0), so it is not a deterministic signal. Hurt makes no RollLuck call (the pristine callers are chest loot, Chest.cs), and the count is not traced further.
Census exception (documented, unit-tested): KillMeForGood (594) is not reached by any census phase, because it deletes the character's save file when the character is not server side. Its test `kill_me_for_good_is_an_exception_to_the_census` checks the admission.

Follow-up (2026-12-01, before unit 38): the damage taken (727 retired) is native (`trs_calc_damage_players_take` with the world's master and expert flags; the PvP variant `calc_damage_players_take_in_pvp` in lib.rs). GetRespawnTime (756 retired) is native (`get_respawn_time`); its boss and other-player scans are one getter CALL (768). The immunity sets (721 retired) are a native table (pristine ID/ImmunityCooldownID.cs: General and BossNoCheese in Counter and TeamDamageShare; Retaliate adds PaladinsShield; ImmuneTimerOnlyLimitsEffects is PaladinsShield). Census after the follow-up: 48/48, failures 0, ready=1, 37-hurt 332+2 (KillMe 2) native 0 managed 0, 600-tick arms equal mybase (live native 56933).
600-tick arms: default and PLAYER_LIVE both equal to oracle/mybase.txt (live native 58413, managed 12, failures 0).
- Phase C (the ports, one unit at a time) and phase D (the gate and `trs_player_update_all`) follow.

## C: unit 38 dodge_dead_ghost (done 2026-12-01)

Ported and admitted: `ShadowDodge` 608, `BrainOfConfusionDodge` 609, `NinjaDodge` 610, `UpdateDead` 611 (with its helper UpdateSunScorchValues, native counter, sizzle sound in CALL 776), `Ghost` 612, `SetOrRequestSpectating` 613. CALLs 769..783 (player.rs `PLAYER_CALL_DODGE_*` / `DEAD_*` / `GHOST_*` / `SPECTATE_*` / `SURVIVE_HARDCORE`; executors in `csharp/common/PortDiag/PlayerDodgeCalls.cs`). Existing CALLs reused: 551 SetImmuneTimeForAllTypes, 65 ResetEffects, 104 ResetVisibleAccessories; entry CALLs 1000+624 (Spawn), 1000+199 (UpdateNetOffset: row added to PlayerItems.cs).
Census 7,000 ticks: 48/48, failures 0, ready=1, unit 38 native 879 managed 0.
600-tick arms: default and PLAYER_LIVE equal oracle/mybase.txt (live native 56825, managed 0, failures 0).

## C: unit 39 spawn (done 2026-12-01)

Ported and admitted: `Spawn` 624, `Spawn_SetPositionAtWorldSpawn` 625, `Spawn_SetPosition` 626, `Spawn_SetPositionAtTeamSpawn` 627, `FindSpawn` 631, `RemoveSpawn` 632, `ChangeSpawn` 633. CALLs 784..804 (player.rs `PLAYER_CALL_SPAWN_*`; executors in `csharp/common/PortDiag/PlayerSpawnCalls.cs`). Reused CALLs: 742 StopVanityActions, 746 KillMe_NOTIFY_DEATH (owner Main.NotifyOfEvent(SpawnOrDeath)), 773 DEAD_SET_TALK_NPC.
Deviations from the brief (decided here, for the audit):
- The static helpers `Spawn_ForceClearArea` (38273), `CheckSpawn` (55321) and `CheckSpawn_Internal` (55330) have no entry and no hook. They are CALLs inline (794 is the tile writes; 787 is CheckSpawn with its messages and WorldGen.StartRoomCheck, and sets Main.maxQ). Their bodies are not native, because the world writes and the room check are managed (the coordinator's native-helper design holds for the arithmetic only). Entries 628..630 are not admitted.
- The spawn list (spN, spI, spX, spY) is per-player instance state on Player (`public string[] spN`), not statics. The list accesses (786, 803, 804) pass the player.
- `Spawn_GetPositionAtWorldSpawn` / `Spawn_GetPositionAtSpawn` / `Spawn_IsAreaValidSpawn` are read in 792 and 793 (managed helpers with ref parameters).
Census 7,000 ticks: 48/48, failures 0, ready=1, unit 39 native 324 managed 0 (Spawn 2, Spawn_SetPositionAtWorldSpawn 1, team 1, SetPosition 80, FindSpawn 80, RemoveSpawn 80, ChangeSpawn 80). 600-tick arms equal mybase (live native 56930, managed 0, failures 0).

Correction (follow-up to 532d27d, 2026-12-01): CheckSpawn and CheckSpawn_Internal are native: the bounds (the pristine `y > maxTilesX - 10` kept), the tile reads from the native grid, the `tileSolid[379]` override, and the 3 x 3 obstruction test. Only the messages (815 BedObstructed, 817 the room failure message) and `WorldGen.StartRoomCheck` (816, with `roomCheckFailureReason` in ints[1]) are CALLs. Spawn_ForceClearArea is native: the loop and the tile tests are reads; KillTile is the native tile command (the u12 `kill_tile`, not a CALL); the liquid write with `WorldGen.SquareTileFrame` is one CALL per tile (818). Retired whole-body CALLs: 787 (CheckSpawn) and 794 (ForceClearArea). `Main.maxQ = true` (was after CheckSpawn in pristine) is set in 785: nothing reads maxQ in between.
Checks after the correction: cargo test 1128; build-server and build-host csc exit=0 errors=0; census 48/48, failures 0, ready=1, unit 39 native 324 managed 0; 600-tick default and live arms equal mybase (live native 57248).
Note for the audit: the bed-check and force-clear branches are not reached by the census (the synthetic player does not spawn into a bed); they run only in the owner's spawn with a spawn point set.

## C: unit 40 teleport (PARTIAL, 2026-12-01)

Ported and admitted: `Teleport` 640 (rust/crates/terraria_rs/src/player/u40_teleport.rs `teleport`) and `Shellphone_Spawn` 642 (`shellphone_spawn`, using CALL 792 and the force clear of unit 39, and Teleport through the entry CALL 1000 + 640). CALLs 819..825 (player.rs `PLAYER_CALL_TP_*`, `PLAYER_CALL_TELEPORT_NET`; executors in `csharp/common/PortDiag/PlayerTeleportCalls.cs`). Reused: 530 RemoveAllGrapplingHooks, 742 StopVanityActions, 567 SetOrRequestSpectating, 790 DoUnbreakableWallScan, 796 shadows, entry 450 ClearBuff. Teleport's try/catch is not mirrored: an exception in a CALL is a native failure and the managed body (with its catch) runs.
NOT ported (blocker): `MagicConch` 641, `DemonConch` 643, `TeleportationPotion` 644. Their bodies use `Utils.CheckForGoodTeleportationSpot` (Utils.cs 518-649 plus helpers) and `TeleportHelpers.RequestMagicConchTeleportPosition` (GameContent/TeleportHelpers.cs 49-239 plus helpers). Those are not Player methods of the split, and plan 58 decision 1 keeps only the room check, impending doom and eye statics managed, so they need a native port of their own (a sub-unit). These three entries stay un-admitted and run managed through their wrappers. Unit 40 is not complete until they are ported.
Census 7,000 ticks: 48/48, failures 0, ready=1, Teleport native 81, Shellphone native 1 (reached by the entry-reach phase at tick 10: Shellphone_Spawn is not reached by the item phases). 600-tick arms equal mybase (live native 58862, managed 0).
