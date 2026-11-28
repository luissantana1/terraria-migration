# Plan 53: ABI 27, the projectile gameplay still decided in managed code (P27-007..009)

Scope: every host command or service in `csharp/common/PortDiag/` that the native projectile pumps call and that runs a
*projectile gameplay decision* in C# (targeting, a lifted pristine block, an `Invoke` of a private Projectile method that
decides projectile state, a style still delegating a whole block). Excluded as legitimate host work: presentation (dust,
sound, light, particles, gore), net sync, and effects on other entities/the player/the world that belong to those systems.
Not re-audited here (already settled): `ProjectileStyle*.cs`, `ProjectileFishing.cs`, `ProjectileGolf.cs`,
`ProjectileShimmer.cs`, `ProjectileCensus.cs` (P25/P27-001..006), and the ABI 24 Kill commands (`ExecuteKillCommand`,
mostly world/item effects and `Reference*` tapes).

Line numbers are `csharp/common/PortDiag/ProjectileBridge.cs` as of P27-009 unless noted. "AI" = the context AI pump
(`ExecuteSchedulerContextAi` -> `ExecuteStyle7Command`), "DMG" = the damage pump, "SCH" = the scheduler.

## Moved to Rust in P27-007..009

| Kind | Where (before) | What it decided | Now |
|---|---|---|---|
| Player.cs -> `Projectile.IsInterruptible/Interrupt` | pristine Projectile.cs 22372-22393 | whether the held projectile can be interrupted; Kill + owner resets | `targeting.rs` `trs_projectile_is_interruptible/interrupt`; rewriter redirects the two bodies to `ProjectileBridge.IsInterruptible/Interrupt` (ProjectileTargeting.cs) |
| AI 70 | 3324 | `Player.FindClosest` (styles 14, 25, 102, 108) | `find_closest_player_for`, inline in each style |
| AI 109 | 3173 | 75's "any live player within 40" (Kill) | `any_player_near` (+ `ProjectileAiPlayer.ghost`) |
| AI 83 | 3257 | storm orb 465: which players (<= 5, CanHit, < 2000) and the spread of each 466 | `storm_orb_targets` + ai88 phases 40-43 (Next(100), two raw NextDouble samples via 184, spawn 4) |
| AI 93 | 3111 | yoyo lifetime: localAI[0], second-yoyo Next(10,31), the recall of all the owner's yoyos | ai99 phases 0/460-462; peers recalled by new host 380 |
| AI 94 | 3119 | Amarok 603's 604: the kick draws and the target search | ai99 phases 450-454 + `amarok_target`; spawn by 4 |
| DMG 266 | adapter `__PortDiagDamageHit` (Rewriter.cs) | `FindTargetWithLineOfSight` after a hit (HT2 == 2 path, 931/1039) | `npc_target_los` in damage_hit.rs; CanBeChasedBy now packed in the damage NPC table (`chaseable`, refreshed for the victim after the strike) |

## Still managed: projectile gameplay decisions (the next slice)

Ordered roughly by how mechanical the port is. "Small" = a few phases over data Rust already has.

| Kind | Line | What C# decides | Why it is still here / what the port needs |
|---|---|---|---|
| AI 103 | 3190 | Flower Pow 1058: petal cadence (localAI[2], Next(3,6)), petal velocity and spread | small: two draws + NextDouble (184) + spawn |
| AI 105 | 3185 | 346's five 347s (draw order, speed normalisation) | small: draws + spawns |
| AI 69 | 3325 | 367 spear: count Next(1,4), per-shot NextFloat scaling, timeLeft Next(30,150) | small; needs a spawn-then-timeLeft command (106 exists) |
| AI 49 | 3068 | Monk staff 708 shot: direction by animation frame, NextVector2Square, speed draw | small |
| AI 121 / 48 | 3158 / 3418 | random velocity (RotatedByRandom / NextVector2CircularEdge) for 1090/967 and smolstar recoil | small: raw samples (184) |
| AI 107 | 3175 | whip 1035 clone volley direction toward the mouse | small: mouse is in the input; NextFloatDirection |
| AI 110 | 3161 | 957's floor probe (SolidTileAllowBottomSlope x5) | small: native grid reader for slopes |
| AI 116 | 3136 | companion cube 653: lava counter, Kill, scream cooldown (private static array) | the cooldown array is Projectile static state; keep it as a service, move the counter/Kill |
| AI 11 (inline 1139) | 1139 | duplicate check over Main.projectile | peer table has type/owner/timeLeft: small |
| DMG 236 | 965 | sibling 35/26 check | peer data in the damage pump: needs a peer table there |
| AI 54 | 3360 | Medusa 535: gaze cadence, NPC search + distance sort (top 3), CheckMana(pay), child 536 strikes via `Damage()` | search/sort can move; the child strikes need a "spawn and Damage()" service |
| AI 82 | 3268 | axe fairy 1050: tree search, shake gate, drop roll | needs `TileID.Sets.IsShakeable` in the tile flags; drop stays a service |
| AI 85/87/88 | 3081-3100 | Digtoise 1123/…: prologue bits, SolidTile3 probes, PickTile dig and "blocked" | probes are grid reads (SolidTile3 flag import); PickTile stays a world service |
| AI 102 | 3205 | rainbow boulder 1047: tileCollide/ai[1], smart bounce (private `RainbowBoulder_GetAreas/PerformSmartBounce`) | port the two private methods |
| AI 118/119/120 | 3155-3157 | `AI_067_TigerSpecialAttack`, `AI_067_FreakingPirates_TryAssigningHelp/HitIntention` (reflection) | large private methods over NPCs/peers; port each |
| AI 72 | 3317 | `AI_009_MagicMissiles_Old` (type 491, reflection), whole legacy block | port the block (style 9 already native otherwise) |
| AI 73 | 3307 | 644 blast: `DoRainbowCrystalStaffExplosion` (reflection) + 60x60 `Damage()` | explosion is presentation + Damage; the resize/penetrate dance could move |
| AI 67 | 3333 | `AI_147_Explosion` | small block, port |
| AI 96 | 3242 | `AI_099_1_Counterweights` (reflection) | dead: Rust no longer issues 96 (ai99 phase 300 is native); delete the C# case |
| AI 77 | 3300 | Stardust Dragon segment branch (`ExecuteStyle121Body`, lifted pristine) | port; 180-182 services exist for the parent link |
| AI 97 | 3237 | style 84 laser anchoring (`ExecuteStyle84Anchor`, lifted; NPC-owned beams read NPC localAI) | NPC localAI not packed; needs NPC fields |
| AI 92 | 3244 | style 60 spray contact: who it touches (NPCs/players) and the Kills | intersect decision can move; buffs stay services |
| AI 111/112 | 3167-3168 | tentacle 650: spelunker search, eye look target | port; spelunker spot stays presentation |
| AI 76 / pres 666 | 3302 / 3479 | style 190 per-type effects (chlorophyte spore placement via reflection) and style 165 whip per-type effects (lifted, mixed presentation and spawns) | split presentation from the spawns/decisions |
| AI 71 / 51 / 28 | 3319 / 3404 / 1139 | sentry backpack carry: `AI_Sentries_HeavySlingReposition`, `AI_197_HandleTileCollision` (reflection), style 138 reposition | port the two private methods; player headgear offsets are packed already |
| AI 98 | 3219 | RC car: jump toggles swim (ai[0] bit 5) | input bits are managed by nature; the toggle can move |
| AI 117 | 3145 | cube darkness bite: reads `Lighting.GetColor`, hurts the owner | depends on lighting (presentation data); stays until lighting is native |
| SCH 206 | adapter `__PortDiagPostMovement` | magicQuiver `extraUpdates = 1` for arrows (+ ProjLight/dusts) | needs a new adapter name (adapters are never replaced in place) to split the decision from the presentation |
| SCH 207 | adapter `__PortDiagPostDamage` | 434's first-update state (extraUpdates, velocity, localAI, netUpdate) + SwitchTiles | same: move the 434 writes, keep SwitchTiles |
| SCH 202/1/4 | adapter `__PortDiagMinionDragonRepair` | Stardust Dragon chain repair (peer writes, Invariant) | peer writes: a service like 181/182 |
| DMG 235 | 963 | `Projectile.Colliding` per-type hit shapes | large (every special hitbox); next ABI |
| DMG 239+ | adapter `__PortDiagDamageHit` | the P26-004 service list (876 chaos block, ReflectProjectile is retired, javelins, 699/728/477 …) | see LOG P26-004; each is a separate small port |

## Managed by design (not gameplay decisions of the projectile)

Presentation ids (kind 3, all of `ExecuteStyle*Presentation`), sounds/tracked loops (52, 99, 108), owner writes
(37-42, 50, 62, 68, 95, 114, 115, 29/30, 84), world edits and their sync (32, 35, 43, 44, 58-60, 74, 75, 78, 79, 101, 16),
NPC effects (6, 7, 23, 25, 81, 89, 91), player effects (8, 10, 12, 15, 18, 22, 65), net messages, key lookups (14, 180),
peer writes ordered by Rust (17, 20, 53, 80, 181, 182, 380), spawns (4, 56, 61, 106, 133, 150), the golf tee (45) and
cancel (47), held-out placement from body frames (55), CheckSectionsInCaseOwnerIsWatching (100), spelunker spots (104),
the RC input cache (98's bits), and the DMG services that strike/hurt/heal/buff (257, 270-288).
