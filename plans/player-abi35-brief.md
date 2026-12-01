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

## C: unit 40 teleport, complete (2026-12-01; steps 40b-1 to 40b-3)

The three entries that were blocked are native and admitted: `MagicConch` 641, `DemonConch` 643, `TeleportationPotion` 644. Unit 40 is now complete: Teleport 640, Shellphone_Spawn 642 and the three conches (five entries).
- 40b-1 (missing primitives, rust/crates/terraria_rs/src/player/teleport_search.rs): `Collision.AnyHurtingTiles` = `collision_remaining::hurt_tiles` (good = getGoodWorld, starve = dontStarveWorld, no player); `UnbreakableWallScan.InsideUnbreakableWalls` (LineScan, wall 350, colour >= 16); `Framing.GetTileSafely`; `WorldGen.SolidOrSlopedTile`; `Collision.CanTileHurt` (the touch tables and the world flags; fireWalk from the record); `TileIsDangerous`; `IsInSolidTilesExtended`; `Main.wallDungeon` (constant 7, 8, 9, 94..=99); `WorldGen.SolidTileAllowBottomSlope` through `tile_grid::worldgen_solid_tile` (made pub(crate)). The generic collision primitives (tile_collision, slope_collision, solid_collision, wet_collision, lava_collision, hurt_tiles) are the tile grid's, called over the held grid.
- Flags: `NPC.downedPlantBoss`, `NPC.downedBoss3`, `Main.dualDungeonsSeed`, `WorldGen.Skyblock.lowTiles` come from getter CALL 826 (PlayerTeleportCalls.cs); `UnderworldLayer = maxTilesY - 200` is computed from the input.
- 40b-2: `check_for_good_spot` (Utils.CheckForGoodTeleportationSpot) and `request_magic_conch` (TeleportHelpers.RequestMagicConchTeleportPosition), pure native functions over the held grid and the Main.rand draws (UnifiedRandom next_range, the coin toss of the demon conch by next_range(0,2)).
- 40b-3: MagicConch (style 5), DemonConch (style 7), TeleportationPotion (style 2): phases 0 flags (826), 1 search and Teleport (entry 640), 2 velocity and netcode (CALL 825 when netMode 2), 3 DONE.
- Specialized conditions: null for all three callers (CheckForGood is called with no specializedConditions and no tilesToAvoid). Confirmed in the pristine calls (Utils.cs 589, MagicConch/DemonConch/TeleportationPotion bodies).
- Discarded SlopeCollision in the fall loop: its only writes are the Collision statics stair, stairFall and sloping; each is reset by the next SlopeCollision before any read, so the native search skips it (recorded as a difference, see teleport_search.rs). WetCollision writes honey and shimmer statics the same way (not written natively).
- Differences: a null tile that pristine materialises as `new Tile()` is read as empty and not written (teleport_search.rs module comment).
- Bug found and fixed in this step: `projectile_worldgen_solid` takes the grid lock, so calling it from the search deadlocked (the census hung in entry-reach). The bottom-slope rule now reads the held grid through `worldgen_solid_tile`.
- Census reach: entry-reach phase at ticks 12 (MagicConch), 14 (DemonConch), 16 (TeleportationPotion) and 10 (Shellphone_Spawn). Census 7,000 ticks: 48/48, failures 0, ready=1, 40-teleport 88/0/0 (Teleport 84, MagicConch 1, Shellphone 1, DemonConch 1, Potion 1).
- Tests: teleport_search (9 + 1 fixed-layout tests: flags and tile decoding, null and out-of-grid tiles, solid-or-sloped rules, all-air and all-solid worlds, seed determinism, the unbreakable-wall box, the solid-top path, the magic conch's walk off an all-air world (pristine throws)). cargo test 1140 passed.
- 600-tick arms equal mybase (live native 58774, managed 0, failures 0).

## C: unit 41 status (done 2026-12-01)

Ported and admitted: `StatusFromNPC` 656, `StatusToNPC` 657, `StatusToPlayerPvP` 658 (player/u41_status.rs). Each method makes its `Main.rand` draws in pristine order in a plan (the AddBuff calls as pairs in `locals`), then drives the pairs: this player's AddBuff is `buffs::add_buff` (a net message yields), the other objects' AddBuff are the existing CALL 604 (`Main.npc[i]`) and CALL 603 (`Main.player[i]`). No new CALL id. The plan is capped at 16 pairs (a native failure above that, which runs the managed body). `SelectRandom(0, 148, 30)` is `choices[Next(3)]`; `SlimeCanContainItems` is the set {1, 59, 147, 184, 537}. The item-drop block of StatusFromNPC returns before the later rules, as in pristine.
Census 7,000 ticks (`reports/run-server-438502.log`): 48/48, failures 0, declined none, ready=1; unit 41 native 240 / managed 0 (656: 80, 657: 80, 658: 80). Units 37..40 unchanged (416, 883, 324, 88; managed 0).
600-tick arms: default equal `oracle/mybase.txt` (`reports/run-server-439516.log`); `PLAYER_LIVE=1` equal (`reports/run-server-439975.log`, native 58273, managed 0, failures 0).
Tests: cargo test 1145 passed (5 new in u41_status).

## C: unit 42 onhit_contact (done 2026-12-01)

Ported and admitted: `OnHit` 672, `CollideWithNPCs` 673, `ApplyDamageToNPC` (8 args) 674 (a delegation to 675), `ApplyDamageToNPC` (6 args) 675, `GiveImmuneTimeForCollisionAttack` 676, `CanNPCBeHitByPlayerOrPlayerProjectile` 677 (player/u42_onhit_contact.rs). CALLs 827..839 (player.rs `PLAYER_CALL_ONHIT_*`; executors in `csharp/common/PortDiag/PlayerOnHitCalls.cs`, dispatched from PlayerCalls.cs).
Design: the Entity arguments (OnHit's victim, the identifier string) are handles (PlayerArgs.Obj). CALL 827 reads the victim (kind, index, type, flags, Center, velocity); CALL 831 pushes an NPC as a handle for the OnHit entry call. NPC facts that the rows lack are getters: the immune mask for all NPCs (833, read once per CollideWithNPCs; the loop breaks at the first hit), the NPC info (834: defense, armor flags, banner type and sample, Center), the noTileCollide flag (832). Projectile spawns with an OnHit / SetBonus / InheritSource source are one CALL (829). `Utils.GetChaseResults`/`SolveQuadratic` are native (pure). CritterThatCanTurnOnPlayers and CountsAsCritter are Rust tables from NPCID.cs. The crystal leaf damage 100 and knockback 10 are the pristine constants (static, never assigned).
Documented deviations: `OnKillNPC(ref attempt, null)` (called by ApplyDamageToNPC when the NPC died) has no effect with a null source, so it is not run. The statements of OnHit that pass the NPC's Center are read at the same point as pristine (CALL 834 after the handle push).
Census 7,000 ticks (`reports/run-server-444255.log`): 48/48, failures 0, declined none, managed 0 (all units); unit 42 native 3,313 / managed 0 (672: 240, 673: 80, 674: 80, 675: 160, 676: 80, 677: 2,673). Units 37..41 unchanged (416, 883, 324, 88, 240).
600-tick arms: default equal `oracle/mybase.txt` (`scratchpad/abi35c/default600b.txt`); `PLAYER_LIVE=1` equal (native 57062, managed 0, failures 0).
Tests: cargo test 1151 passed (6 new in u42_onhit_contact). Build: release ok; build-server and build-host csc exit=0 errors=0.

## D: audit of units 37..42 (the I9 audit of ABI 34, for ABI 35; 2026-12-01)

Question (plan 58 gate D2): which CALLs emitted by units 37..42 run a whole Player method body managed, rather than a side effect (sound, dust, combat text, emote, achievement, netcode, spawn/kill, other-entity read or write, unpacked state)?

Ported natively in this step (the whole body is now native, the CALL keeps only what must stay managed):
| CALL | was | now |
|---|---|---|
| 551 SetImmuneTimeForAllTypes (units 38 dodges) | whole body | native `set_immune_time_for_all_types` (unit 37); the CALL is no longer emitted |
| 722 DoMysticSashDodge (unit 37) | whole body | immune time native; CALL 722 runs the dust and gore only (`SashDodgeEffects`) |
| 728 ConsumeSolarFlare (unit 37) | whole body (DelBuff, AddBuff) | native `consume_solar_flare` (buffs::del_buff, buffs::add_buff; the owner never forwards, so no yield) |
| 753 HardcoreDeathPenalty (unit 37) | whole body | native: CALL 778 (surviveHardcoreDeath) → statLifeMax native → CALL 844 (the achievement, only when it survives with life > 0) or entry 594 (KillMeForGood, native) |
| 780 SpectateNextClosestPlayer (unit 38) | whole body | CALL 842 (getter: ClosestSpectatablePlayerTo(SpectatingCameraPosition)) then entry 613 (SetOrRequestSpectating, native) |
| 795 ResetFallDamage (unit 39, 40 via Spawn) | whole body | native (fallStart, fallStart2) |
| 796 ResetAdvancedShadows (units 39, 40) | whole body | native reset; CALL 796 is now only the UpdateSocialShadow x3 |
| 799 AutoFinchStaff (unit 39) | whole body | CALL 843 (getter: buffType of FindItem(4281)), then native AddBuff(type, 3600) |
| 790 DoUnbreakableWallScan (units 39, 40) | whole body | native `unbreakable_wall_scan` (record cooldown and last position, the native scan over the held grid); the world flags come from getter 826 (bit 2 = dualDungeonsSeed); CALL 848 is the net broadcast (BroadcastChange) when the state changed on a server |
| 823 StartCameraTransition + UpdateBiomesIfMovedEnoughForBlackFade + map part (unit 40) | whole body | CALL 823 is the camera only; the fade distance is getter 845 (Main.BlackFadeDist); the scene scan is CALL 846 (UpdateSceneMetrics, managed SceneMetrics object); UpdateBiomes is entry 570 (native); the map part is CALL 847 |

Kept as CALLs, with the reason (side effect or managed state, not a logic body of the record):
- Side effects and netcode: 738 PlayHurtSound, 739 blink, 740 hit dust, 743/801 minion respawner, 744/745/747/746 achievements and death notification, 749 DropCoins/coin counts (the getter 749 reads the inventory), 751, 752 DropItems, 754 death sound, 755 tenth-anniversary effects, 758 death text broadcast, 759 DropCoins, 760 SendPlayerDeath, 762 DropTombstone, 763 WorldGen.saveToonWhilePlaying, 764 practice report, 766 save-file delete, 781/782 spectate netcode, 788 SendData, 798 camera and netcode, 800 world entry block, 802 PlayerConnect, 815-818 messages and WorldGen (room check, liquid frame, per plan 58 decision 1), 819/820/821/822/824/825 teleport effects, sounds and netcode, 722 (the dust/gore of the sash), 725/726/729/731/733-737 projectile kills and spawns, retaliate block (NPC buff writes, projectile spawns, item reads), 530 RemoveAllGrapplingHooks (projectile kills), 782, 796 (UpdateSocialShadow: presentation arrays not in the record).
- Managed-object state (the same class as 771): 771 DEAD_CLEAR (shimmerUnstuckHelper.Clear, ownedLargeGems), 783 tileEntityAnchor.Clear, 789 rabbitOrderFrame.Reset and DamageTracker.Reset, 742 StopVanityActions (petting, sitting and sleeping objects: their own methods), 804/786/803 the spawn list (managed statics), 773 SetTalkNPC (managed shopping and bestiary state), 772/774/776/777/775 owner chat and input blocks, 797 npcChatCornerItem.
- Getters (reads of other entities or of world state): 720 AllowShimmerDodge (NPC and projectile sets), 779 CanSpectate, 730 paladin search, 768 respawn scan, 778 surviveHardcoreDeath, 757 ChildSafety, 791-793 spawn positions, and the spawn list reads listed in player.rs.

OPEN (not ported; documented exceptions for the owner):
1. CALL 750 `EndOngoingTorchGodEvent` (unit 37, owner): a whole Player method. Its native equivalent is a phase of the torch state machine (torch.rs, RelightTorches at P_RELIGHT), not an entry, so KillMe cannot call it without routing into the torch sub-machine. Left managed; the census reaches it only when the torch god event is ongoing at death (not in the census).
2. Not ported: `trs_player_update_all` (plan 58 "ABI 35", the one-call walk with a snapshot, entry 16 and commit per player). This step does not build it (see the report); the default and PLAYER_LIVE arms are the per-player bridge.

Census 7,000 ticks after this step (`reports/run-server-455429.log`): 48/48, failures 0, declined none, managed 0 for all units; units 37..42 native 416, 883, 324, 88, 240, 3,313 (unchanged).
