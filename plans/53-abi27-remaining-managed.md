# Plan 53: ABI 27, the projectile gameplay still decided in managed code (P27-007..010)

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

## Moved to Rust in P27-010

New host commands 430-443, presentations 1250-1258 (`projectile/managed_ports.rs`, `csharp/common/PortDiag/ProjectileManagedPorts.cs`),
scheduler kinds 208/209, rewriter adapters `__PortDiagPostMovementPresentation` / `__PortDiagPostDamageSwitchTiles`.

| Kind | What moved | What stays in C# |
|---|---|---|
| AI 103 | 1058's petal cadence (localAI[2], Next(3,6)), Next(45,65), the NextDouble spread (raw 184) | spawn (4) |
| AI 105 | 346's five 347s: the four draws each and the speed normalisation | spawn (4) |
| AI 69 | 367's Next(1,4) count, three NextFloat scales, Next(3) type, Next(30,150) timeLeft (drawn before the spawn; pristine after) | spawn with timeLeft (430) |
| AI 49 | 708's NextVector2Square draws (overridden as pristine), the animation direction, Next(4) speed | spawn (4) |
| AI 121 | 1090's RotatedByRandom(pi/6) and the attack's NextVector2CircularEdge(4,4) | nothing |
| AI 48 | smolstar recoil's NextVector2CircularEdge | presentation 1250 (sound, two dusts) |
| AI 107 | 1035's clone direction (mouse + reverse gravity), NextFloatDirection | spawn with ai[2] (430) |
| AI 110 | 957's floor probe (`WorldGen.SolidTileAllowBottomSlope` on the native grid, new `tile_grid::projectile_worldgen_solid`) | nothing |
| AI 116 | 653's lava counter and Kill | 431: the private static scream cooldown and its sound |
| AI 11 | style 87's duplicate check over the context peer table | nothing |
| AI 96 | dead: C# case and its reflection field deleted | - |
| AI 54 | Medusa's cadence (new input `mp_slow_magic_scalar`), the sight search, the target search/sort (top 3), the angle, the four spread draws, ai[0]/netUpdate | 432 CheckMana(pay), 433 the 536 child (strike via Damage() or plain spawn) |
| AI 82 | axe fairy tree search (tile flag 16 = `IsShakeable`, `WorldGen.SolidTile`), the shake gate, Next(100)/Next(20)/Next(5) drop roll | presentation 1251 (tile dust/sound), 434 KillTile_DropItems |
| AI 85/87/88 | Digtoise death/noBuilding Kill and sync pulse (inputs `mp_owner_no_building`, `mp_update_mod60`), the SolidTile3 probes, the dig cells and "blocked" | 435 section/loaded check + petting, 436 one PickTile cell (power from `mp_best_pick`) |
| DMG 236 | flail sibling check over a damage peer table | 437 packs the peers (`trs_projectile_set_damage_peers`) |
| AI 118 | `AI_067_TigerSpecialAttack` (candidates, nearest picks, Next(count) draws, 818 chain, head writes; input `mp_owned_831`) | spawn (4) |
| AI 119 | `TryAssigningHelp`'s writes | 438 the owner's IntentionGuesser + SmartCursorHelper step (player systems) |
| AI 120 | `HitIntention`'s tile test and reset | 436 the pick (power 41), presentation 1253 |
| AI 73 | 644's resize/penetrate/friendly dance around the damage pump (command 13) | presentation 1252 (DoRainbowCrystalStaffExplosion) |
| AI 102 | 1047's frames, tileCollide/ai[1], the Next(4) play-area gate and the owner's Next(180) | 440 `RainbowBoulder_PerformSmartBounce` (needs ore-finder tile data and Utils.GetChaseResults), presentations 1255/1256 |
| AI 51 | the carried turret's first collision (ai[0] = 1, netUpdate) | 51 placement, presentation 1254 (HitTiles/sounds/gores), 439 HeavySlingReposition |
| AI 77 | already native (180-182); dead C# case and `ExecuteStyle121Body` deleted | - |
| AI 92 | spray contact: which NPCs/players the box meets, the Kills, the liquid Kill and which cells toggle | 441 buffs, 442 TryToggleLight, 443 the biome-torch restyle |
| AI 111/112 | tentacle 650's spelunker search (Next(15), Next(8) per cell, tile flag 32 = `tileSpelunker` + 185/186 frames) and the eye (new NPC field `raw_chaseable`, `immortal` packed for AI) | presentations 1257/1258 (dusts) |
| SCH 206 | magicQuiver `extraUpdates = 1` (new scheduler input `owner_magic_quiver`) | 208 `__PortDiagPostMovementPresentation` (ProjLight, dusts) |
| SCH 207 | 434's first-update writes | 209 `__PortDiagPostDamageSwitchTiles` (issued only for the switch types, net mode != 1) |
| DMG 235 (part) | Colliding for aiStyle 137 (lightning aura: Rectangle.Distance and AI_137_LightningAura_CanHit over the native grid) and aiStyle 19 (the spear extension boxes) | the rest of 235 (below) |

## Still managed after P27-010

| Kind | Line | Why it stays / what a port needs |
|---|---|---|
| AI 67 | `AI_147_Explosion` | presentation only (dust, gores, CreateGroundExplosion's tile dust): managed by design |
| AI 72 | `AI_009_MagicMissiles_Old` (type 491, reflection) | 227-line legacy block; port it as its own slice |
| AI 71 / 28 | sentry backpack carry (style 53, style 138 reposition) | `AI_Sentries_HeavySlingReposition` is player-geometry placement like host 55 (MountedCenter, RotatedRelativePoint, mounts); the Kill on !accSentryBackpack could move |
| AI 97 | style 84 laser anchoring | NPC-owned beams read NPC localAI; needs NPC fields |
| AI 76 / pres 666 | style 190 / 165 per-type effects | presentation interleaved with spawns and reflection (chlorophyte spores); split per type |
| AI 98 | RC car jump toggle | input bits are managed; the toggle could move |
| AI 117 | cube darkness bite | reads `Lighting.GetColor` (managed until lighting is native) |
| SCH 202/1/4 | Stardust Dragon chain repair (adapter `__PortDiagMinionDragonRepair`) | peer writes: a service like 181/182 |
| DMG 235 | `Projectile.Colliding` | still managed: whips (FillWhipControlPoints needs the whip settings and the owner's arm as inputs, plus the segment walk), 871's pellet storms (AI_172 storm info), aiStyle 203 (StormLightningCollisionCheck), and 15/697/707 when the owner is outside the packed players (the owner's MountedCenter) |
| DMG 239+ | the P26-004 service list | see LOG P26-004; each is a separate small port |

## Managed by design (not gameplay decisions of the projectile)

Presentation ids (kind 3, all of `ExecuteStyle*Presentation`), sounds/tracked loops (52, 99, 108), owner writes
(37-42, 50, 62, 68, 95, 114, 115, 29/30, 84), world edits and their sync (32, 35, 43, 44, 58-60, 74, 75, 78, 79, 101, 16),
NPC effects (6, 7, 23, 25, 81, 89, 91), player effects (8, 10, 12, 15, 18, 22, 65), net messages, key lookups (14, 180),
peer writes ordered by Rust (17, 20, 53, 80, 181, 182, 380), spawns (4, 56, 61, 106, 133, 150), the golf tee (45) and
cancel (47), held-out placement from body frames (55), CheckSectionsInCaseOwnerIsWatching (100), spelunker spots (104),
the RC input cache (98's bits), and the DMG services that strike/hurt/heal/buff (257, 270-288).
