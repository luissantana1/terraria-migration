//! Plan 72, 10b-4a part 1: `Main.UpdateTime` (pristine Main.cs 66321-66672) natively, the first tick phase run in Rust.
//!
//! The world values UpdateTime reads and writes travel in [`WorldTimeRecord`]. Everything that belongs to another system (the
//! rain and slime-rain starts and stops, the event clocks, spawns, `StartDay`/`StartNight`, the town NPC spawns, and the questions
//! about players and NPCs) is one host operation ([`op`]): the host copies the record into its world before the operation and
//! back after it, so a system that changes a world value is seen here at once. `Main.rand` is drawn through the host too
//! ([`op::RAND_NEXT`]): vanilla's single stream and its order are kept exactly (plan 72 Q13).

/// The world values of `Main.UpdateTime`. Booleans are `i32` (0 or 1). Layout-checked by the host (`trs_world_time_layout`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldTimeRecord {
    pub time: f64,
    pub slime_rain_time: f64,
    pub world_surface: f64,
    pub cloud_bg_active: f32,
    pub max_raining: f32,
    pub old_max_raining: f32,
    pub day_rate: i32,
    pub num_clouds: i32,
    pub lady_bug_rain_boost: i32,
    pub rain_time: i32,
    pub moon_lord_countdown: i32,
    pub spawn_hard_boss: i32,
    pub spawn_tile_y: i32,
    pub net_mode: i32,
    pub day_time: i32,
    pub pumpkin_moon: i32,
    pub snow_moon: i32,
    pub blood_moon: i32,
    pub eclipse: i32,
    pub raining: i32,
    pub slime_rain: i32,
    pub remix_world: i32,
    pub game_menu: i32,
    pub ded_serv: i32,
    pub tax_collector: i32,
    pub travel_npc: i32,
    pub spawn_eye: i32,
    pub hard_mode: i32,
    pub expert_mode: i32,
    pub downed_slime_king: i32,
    pub downed_deerclops: i32,
    pub skyblock_low_tiles: i32,
    pub tile_block_light_718: i32,
    // Part 2 (StartDay, StartNight).
    pub moon_phase: i32,
    pub moondial_cooldown: i32,
    pub sundial_cooldown: i32,
    pub invasion_delay: i32,
    pub invasion_type: i32,
    pub altar_count: i32,
    pub prioritized_town_npc_type: i32,
    pub check_for_spawns: i32,
    pub fast_forward_to_dusk: i32,
    pub fast_forward_to_dawn: i32,
    pub spawn_meteor: i32,
    pub downed_boss1: i32,
    pub downed_boss2: i32,
    pub no_altars: i32,
    pub downed_mech_boss1: i32,
    pub downed_mech_boss2: i32,
    pub downed_mech_boss3: i32,
    pub get_good_world: i32,
    pub tenth_anniversary_world: i32,
    pub drunk_world: i32,
    pub crimson: i32,
    pub shadow_orb_smashed: i32,
    pub downed_goblins: i32,
    pub downed_pirates: i32,
    // 10b-4b (SpawnTownNPCs): the town NPC counts of the scan, by vanilla's local number (`num2` .. `num40`; 0, 1 and 41 unused).
    pub town_counts: [i32; 42],
}

impl Default for WorldTimeRecord {
    fn default() -> Self {
        // SAFETY: every field is a number or an array of numbers; all zero bits is a valid value for each.
        unsafe { std::mem::zeroed() }
    }
}

/// The host operations: questions (an answer), the `Main.rand` draw, and calls into the managed systems (0).
pub mod op {
    pub const LANTERNS_UP: i32 = 1; // LanternNight.LanternsUp
    pub const NEXT_NIGHT_LANTERN: i32 = 2; // LanternNight.NextNightIsLanternNight
    pub const FREEZE_RAIN: i32 = 3; // CreativePowers.FreezeRainPower.Enabled
    pub const ANY_PLAYER_LIFE_120: i32 = 4; // any active player with statLifeMax >= 120
    pub const BUSY_INVASION: i32 = 5; // NPC.BusyWithAnyInvasionOfSorts()
    pub const KING_SLIME_READY: i32 = 6; // AnyPlayerReadyToFightKingSlime()
    pub const FAST_FORWARD: i32 = 7; // IsFastForwardingTime()
    pub const WORLD_UPDATE_RATE: i32 = 8; // WorldGen.GetWorldUpdateRate()
    pub const TOWN_NPC_COUNT: i32 = 9; // active town NPCs other than 37 and 453
    pub const ANY_BOSS: i32 = 10; // any active NPC with boss
    pub const SPAWN_PLAYER: i32 = 11; // the first player of the eye and hard-boss loops, or -1
    pub const DEERCLOPS_PLAYER: i32 = 12; // the first player of the deerclops loop, or -1
    pub const EVENTS_STOPPED: i32 = 13; // ShouldNormalEventsBeAbleToStart()
    pub const MECHDUSA: i32 = 14; // SpecialSeedFeatures.Mechdusa
    pub const MOON_LORD_TARGET: i32 = 15; // Player.FindClosest(world centre top, 0, 0)
    pub const RAND_NEXT: i32 = 20; // Main.rand.Next(a)
    pub const STOP_SLIME_RAIN: i32 = 30;
    pub const STOP_RAIN: i32 = 31;
    pub const CHANGE_RAIN: i32 = 32;
    pub const START_RAIN: i32 = 33;
    pub const START_SLIME_RAIN: i32 = 34;
    pub const SEND_WORLD_DATA: i32 = 35; // NetMessage.SendData(7)
    pub const UPDATE_TIME_RATE: i32 = 36;
    pub const EVENT_CLOCKS: i32 = 37; // CultistRitual, BirthdayParty, LanternNight, Sandstorm, DD2Event, CreditsRollEvent, mysticLogsEvent UpdateTime; PylonSystem.Update
    pub const MOON_LORD_SHAKE: i32 = 38; // the client's MoonLordShake filter (not on a dedicated server)
    pub const SPAWN_ON_PLAYER: i32 = 39; // NPC.SpawnOnPlayer(a, b)
    pub const TAX_TICK: i32 = 40; // the local player's tax timer and CollectTaxes
    pub const SLIME_RAIN_WARNING: i32 = 41;
    pub const UNSPAWN_TRAVEL_NPC: i32 = 42;
    pub const SPAWN_TRAVEL_NPC: i32 = 43;
    pub const UNSPAWN_HOMELESS_NPC: i32 = 44;
    pub const SPAWN_HOMELESS_NPC: i32 = 45;
    pub const SPAWN_MECH_QUEEN: i32 = 46; // NPC.SpawnMechQueen(a)
    pub const STOP_MOON_EVENT: i32 = 47;
    pub const METEOR_FALL: i32 = 48; // HandleMeteorFall()
    pub const START_DAY: i32 = 49; // UpdateTime_StartDay(ref a): returns the new stopEvents
    pub const START_NIGHT: i32 = 50; // UpdateTime_StartNight(ref a): returns the new stopEvents
    pub const SPAWN_TOWN_NPCS: i32 = 51; // UpdateTime_SpawnTownNPCs()
    // Part 2.
    pub const BOSSES_KEEP_SPAWNING: i32 = 16; // SpecialSeedFeatures.BossesKeepSpawning
    pub const ANY_PLAYER_LIFE_200_DEFENSE_10: i32 = 17; // any active player with statLifeMax >= 200 and statDefense > 10
    pub const TOWN_NPC_COUNT_ALL: i32 = 18; // every active town NPC
    pub const DD2_ONGOING: i32 = 19; // DD2Event.Ongoing
    pub const DOWNED_MECH_BOSS_ANY: i32 = 21; // NPC.downedMechBossAny
    pub const ANY_PLAYER_LIFE_OVER_120: i32 = 22; // any active player with statLifeMax > 120
    pub const NIGHT_SETUP: i32 = 52; // ResetBadgerHatTime, freeCake = false, Star.NightSetup, setFireFlyChance, BirthdayParty and LanternNight CheckNight, mysticLogsEvent.StartNight
    pub const NOTIFY_PROGRESSION: i32 = 53; // AchievementsHelper.NotifyProgressionEvent(a)
    pub const BROADCAST_MISC: i32 = 54; // ChatHelper.BroadcastChatMessage(Lang.misc[a], World)
    pub const RESET_TREE_SHAKES: i32 = 55; // WorldGen.ResetTreeShakes
    pub const MORNING_SETUP: i32 = 56; // AnglerQuestSwap, BirthdayParty and LanternNight CheckMorning
    pub const MOON_EVENTS_SETUP: i32 = 57; // CheckForMoonEventsScoreDisplay, ...StartingTemporarySeasons, checkXMas, checkHalloween, stopMoonEvent
    pub const START_INVASION: i32 = 58; // StartInvasion(a)
    // 10b-4b (SpawnTownNPCs).
    pub const TOWN_FLAGS_A: i32 = 23; // bit mask, see `town`
    pub const TOWN_FLAGS_B: i32 = 24; // bit mask, see `town`
    pub const TOWN_RESET: i32 = 59; // townNPCCanSpawn[all] = false
    pub const TOWN_SCAN: i32 = 60; // QuickFindHome for the housed town NPCs and the counts into `town_counts`
    pub const SPAWN_OLD_MAN: i32 = 61; // the Old Man at the dungeon (NewNPC 37, home set)
    pub const SET_CAN_SPAWN: i32 = 62; // townNPCCanSpawn[a] = true
}

/// The bits of [`op::TOWN_FLAGS_A`] and [`op::TOWN_FLAGS_B`].
pub mod town {
    pub const A_MERCHANT: u32 = 0;
    pub const A_ARMS_DEALER: u32 = 1;
    pub const A_NURSE: u32 = 2;
    pub const A_DYE_TRADER: u32 = 3;
    pub const A_DEMOLITIONIST: u32 = 4;
    pub const A_BESTIARY_TENTH: u32 = 5; // GetBestiaryProgressReport().CompletionPercent >= 0.1f
    pub const A_DOWNED_BOSS3: u32 = 6;
    pub const A_DUNGEON_SET: u32 = 7; // dungeonX >= 0 && dungeonY >= 0
    pub const A_PARTY_GIRL: u32 = 8;
    pub const A_GENUINE_PARTY: u32 = 9;
    pub const A_SLIME_GREEN: u32 = 10;
    pub const A_INFECTED_SEED: u32 = 11;
    pub const A_DOWNED_BOSS1: u32 = 12;
    pub const A_DOWNED_BOSS2: u32 = 13;
    pub const A_STYLIST: u32 = 14;
    pub const A_ANGLER: u32 = 15;
    pub const A_GOBLIN: u32 = 16;
    pub const A_TAX_COLLECTOR: u32 = 17;
    pub const A_WIZARD: u32 = 18;
    pub const A_MECH: u32 = 19;
    pub const A_DOWNED_FROST: u32 = 20;
    pub const A_XMAS: u32 = 21;
    pub const A_DOWNED_MECH_ANY: u32 = 22;
    pub const A_DOWNED_QUEEN_BEE: u32 = 23;
    pub const A_DOWNED_PIRATES: u32 = 24;
    pub const A_DOWNED_PLANT: u32 = 25;
    pub const A_BARTENDER: u32 = 26;
    pub const A_GOLFER: u32 = 27;
    pub const A_VAMPIRE_SEED: u32 = 28;
    pub const A_CAT: u32 = 29;
    pub const A_DOG: u32 = 30;
    pub const B_BUNNY: u32 = 0;
    pub const B_SLIME_BLUE: u32 = 1;
    pub const B_SLIME_OLD: u32 = 2;
    pub const B_SLIME_PURPLE: u32 = 3;
    pub const B_SLIME_RAINBOW: u32 = 4;
    pub const B_SLIME_RED: u32 = 5;
    pub const B_SLIME_YELLOW: u32 = 6;
    pub const B_SLIME_COPPER: u32 = 7;
    pub const B_PRINCESS: u32 = 8;
}

/// The host side of [`update_time`].
pub trait WorldTimeHost {
    /// Runs `op` with the arguments on the host's world (after copying `r` into it) and copies the world back into `r`.
    fn op(&mut self, op: i32, a: i32, b: i32, r: &mut WorldTimeRecord) -> i32;
}

fn yes(h: &mut dyn WorldTimeHost, op: i32, r: &mut WorldTimeRecord) -> bool {
    h.op(op, 0, 0, r) != 0
}

fn call(h: &mut dyn WorldTimeHost, op: i32, a: i32, b: i32, r: &mut WorldTimeRecord) {
    h.op(op, a, b, r);
}

fn rand(h: &mut dyn WorldTimeHost, max: i32, r: &mut WorldTimeRecord) -> i32 {
    h.op(op::RAND_NEXT, max, 0, r)
}

/// `Main.UpdateTime` (66321-66672), statement for statement (the `TimeLogger` calls have no effect on the world and are left out).
pub fn update_time(r: &mut WorldTimeRecord, h: &mut dyn WorldTimeHost) {
    if yes(h, op::LANTERNS_UP, r) {
        r.cloud_bg_active = 0.0;
        if r.num_clouds > 30 {
            r.num_clouds = 30;
        }
    }
    if r.lady_bug_rain_boost > 0 {
        r.lady_bug_rain_boost -= r.day_rate;
    }
    if r.pumpkin_moon != 0 {
        r.blood_moon = 0;
        r.snow_moon = 0;
    }
    if r.snow_moon != 0 {
        r.blood_moon = 0;
    }
    if ((r.net_mode != 1 && r.game_menu == 0) || r.net_mode == 2) && (r.world_surface > 50.0 || r.remix_world != 0) {
        if r.slime_rain_time > 0.0 {
            r.slime_rain_time -= f64::from(r.day_rate);
            if r.slime_rain_time <= 0.0 {
                call(h, op::STOP_SLIME_RAIN, 0, 0, r);
            }
        } else if r.slime_rain_time < 0.0 {
            r.slime_rain_time += f64::from(r.day_rate);
            if r.slime_rain_time > 0.0 {
                r.slime_rain_time = 0.0;
            }
        }
        if r.raining != 0 {
            if !yes(h, op::FREEZE_RAIN, r) {
                if yes(h, op::LANTERNS_UP, r) {
                    call(h, op::STOP_RAIN, 0, 0, r);
                } else {
                    r.rain_time -= r.day_rate;
                    if r.day_rate > 0 {
                        let num = 86400 / r.day_rate / 24;
                        if r.rain_time <= 0 {
                            call(h, op::STOP_RAIN, 0, 0, r);
                        } else if rand(h, num * 2, r) == 0 {
                            call(h, op::CHANGE_RAIN, 0, 0, r);
                        }
                    }
                }
            }
        } else if r.slime_rain == 0 && !yes(h, op::LANTERNS_UP, r) && !yes(h, op::NEXT_NIGHT_LANTERN, r) {
            let mut num2 = 86400;
            num2 /= if r.day_rate == 0 { 1 } else { r.day_rate };
            let mut flag = !yes(h, op::FREEZE_RAIN, r) && r.day_rate != 0;
            if flag && !yes(h, op::ANY_PLAYER_LIFE_120, r) {
                flag = false;
            }
            if flag {
                if rand(h, (f64::from(num2) * 5.75) as i32, r) == 0 {
                    call(h, op::START_RAIN, 0, 0, r);
                } else if r.cloud_bg_active >= 1.0 && rand(h, (f64::from(num2) * 4.25) as i32, r) == 0 {
                    call(h, op::START_RAIN, 0, 0, r);
                } else if r.lady_bug_rain_boost > 0 && rand(h, num2, r) == 0 {
                    call(h, op::START_RAIN, 0, 0, r);
                }
            }
            if r.raining == 0 && !yes(h, op::BUSY_INVASION, r) && r.day_time != 0 && r.time < 27000.0 && r.day_rate > 0 {
                let mut num3 = (450000.00000000006 / f64::from(r.day_rate)) as i32;
                if r.downed_slime_king == 0 {
                    num3 /= 2;
                    if r.skyblock_low_tiles != 0 {
                        num3 /= 5;
                    }
                } else if r.hard_mode != 0 {
                    num3 = (f64::from(num3) * 1.5) as i32;
                }
                let flag3 = yes(h, op::KING_SLIME_READY, r);
                if !flag3 {
                    num3 *= 5;
                }
                if num3 > 0 && (flag3 || r.expert_mode != 0) && rand(h, num3, r) == 0 {
                    call(h, op::START_SLIME_RAIN, 0, 0, r);
                }
            }
        }
    }
    if r.max_raining != r.old_max_raining {
        if r.net_mode == 2 {
            call(h, op::SEND_WORLD_DATA, 0, 0, r);
        }
        r.old_max_raining = r.max_raining;
    }
    call(h, op::UPDATE_TIME_RATE, 0, 0, r);
    let num4 = r.time;
    r.time += f64::from(r.day_rate);
    call(h, op::EVENT_CLOCKS, 0, 0, r);
    if r.ded_serv == 0 {
        call(h, op::MOON_LORD_SHAKE, 0, 0, r);
    }
    if r.moon_lord_countdown > 0 {
        r.moon_lord_countdown -= 1;
        if r.moon_lord_countdown <= 0 && r.net_mode != 1 {
            let target = h.op(op::MOON_LORD_TARGET, 0, 0, r);
            call(h, op::SPAWN_ON_PLAYER, target, 398, r);
        }
    }
    if r.tax_collector != 0 && r.net_mode != 2 && r.game_menu == 0 {
        call(h, op::TAX_TICK, 0, 0, r);
    }
    if r.net_mode != 1 {
        call(h, op::SLIME_RAIN_WARNING, 0, 0, r);
    }
    if r.net_mode != 1 {
        if r.travel_npc != 0 {
            if r.day_time == 0 || r.time > 48600.0 {
                call(h, op::UNSPAWN_TRAVEL_NPC, 0, 0, r);
            }
        } else if !yes(h, op::FAST_FORWARD, r) && r.day_time != 0 && r.time < 27000.0 {
            let num6 = r.day_rate.max(1);
            let num7 = (27000.0 / f64::from(num6)) as i32 * 4;
            if rand(h, num7, r) == 0 && h.op(op::TOWN_NPC_COUNT, 0, 0, r) >= 2 {
                call(h, op::SPAWN_TRAVEL_NPC, 0, 0, r);
            }
        }
        r.travel_npc = 0;
    }
    if r.net_mode != 1 {
        if r.day_time == 0 || r.time > 48600.0 {
            call(h, op::UNSPAWN_HOMELESS_NPC, 0, 0, r);
        } else if r.day_time != 0 && r.time < 27000.0 && !yes(h, op::FAST_FORWARD, r) && h.op(op::WORLD_UPDATE_RATE, 0, 0, r) > 0 {
            let num9 = r.day_rate.max(1);
            let max_value = (27000.0 / f64::from(num9)) as i32;
            if rand(h, max_value, r) == 0 {
                call(h, op::SPAWN_HOMELESS_NPC, 0, 0, r);
            }
        }
    }
    let mut stop_events = yes(h, op::EVENTS_STOPPED, r);
    if r.day_time == 0 {
        r.eclipse = 0;
        if !yes(h, op::FAST_FORWARD, r) && !stop_events {
            if r.spawn_eye != 0 && r.net_mode != 1 && r.time > 4860.0 {
                let k = h.op(op::SPAWN_PLAYER, 0, 0, r);
                if k >= 0 {
                    call(h, op::SPAWN_ON_PLAYER, k, 4, r);
                    r.spawn_eye = 0;
                }
            }
            if r.spawn_hard_boss > 0 && r.net_mode != 1 && r.time > 4860.0 {
                if !yes(h, op::ANY_BOSS, r) {
                    let m = h.op(op::SPAWN_PLAYER, 0, 0, r);
                    if m >= 0 {
                        if yes(h, op::MECHDUSA, r) {
                            call(h, op::SPAWN_MECH_QUEEN, m, 0, r);
                        } else if r.spawn_hard_boss == 1 {
                            call(h, op::SPAWN_ON_PLAYER, m, 134, r);
                        } else if r.spawn_hard_boss == 2 {
                            call(h, op::SPAWN_ON_PLAYER, m, 125, r);
                            call(h, op::SPAWN_ON_PLAYER, m, 126, r);
                        } else if r.spawn_hard_boss == 3 {
                            call(h, op::SPAWN_ON_PLAYER, m, 127, r);
                        }
                    }
                }
                r.spawn_hard_boss = 0;
            }
            if r.net_mode != 1 {
                let num10 = 16200.0;
                let num11 = num4 < num10 && r.time >= num10;
                let flag5 = r.raining != 0;
                if num11 && flag5 && (r.downed_deerclops == 0 || rand(h, 4, r) == 0) {
                    let n = h.op(op::DEERCLOPS_PLAYER, 0, 0, r);
                    if n >= 0 {
                        call(h, op::SPAWN_ON_PLAYER, n, 668, r);
                    }
                }
            }
        }
        if r.time > 32400.0 {
            start_day(r, h, &mut stop_events);
        }
        call(h, op::METEOR_FALL, 0, 0, r);
    } else {
        r.spawn_hard_boss = 0;
        r.spawn_eye = 0;
        r.blood_moon = 0;
        call(h, op::STOP_MOON_EVENT, 0, 0, r);
        if r.time > 54000.0 {
            start_night(r, h, &mut stop_events);
        }
        spawn_town_npcs(r, h);
    }
    let _ = stop_events;
    r.tile_block_light_718 = i32::from(r.day_time == 0);
}

/// `Main.UpdateTime_StartNight` (66714-66868), statement for statement.
pub fn start_night(r: &mut WorldTimeRecord, h: &mut dyn WorldTimeHost, stop_events: &mut bool) {
    if r.fast_forward_to_dusk != 0 {
        r.fast_forward_to_dusk = 0;
        call(h, op::UPDATE_TIME_RATE, 0, 0, r);
    }
    if r.moondial_cooldown > 0 {
        r.moondial_cooldown -= 1;
    }
    call(h, op::NIGHT_SETUP, 0, 0, r);
    r.prioritized_town_npc_type = 0;
    r.check_for_spawns = 0;
    if rand(h, 50, r) == 0 && r.net_mode != 1 && r.downed_boss2 != 0 {
        r.spawn_meteor = 1;
    }
    if !(r.world_surface > 50.0) {
        r.spawn_meteor = 0;
    }
    if yes(h, op::LANTERNS_UP, r) {
        *stop_events = true;
    }
    if r.eclipse != 0 && r.net_mode != 1 {
        call(h, op::NOTIFY_PROGRESSION, 3, 0, r);
    }
    r.eclipse = 0;
    if r.net_mode != 1 {
        call(h, op::NOTIFY_PROGRESSION, 0, 0, r);
    }
    if !yes(h, op::FAST_FORWARD, r) && !*stop_events {
        if (r.downed_boss1 == 0 || yes(h, op::BOSSES_KEEP_SPAWNING, r) || r.no_altars != 0) && r.net_mode != 1 {
            let flag = yes(h, op::ANY_PLAYER_LIFE_200_DEFENSE_10, r);
            let max_value = if r.skyblock_low_tiles != 0 { 10 } else { 3 };
            if flag && rand(h, max_value, r) == 0 && h.op(op::TOWN_NPC_COUNT_ALL, 0, 0, r) >= 4 {
                r.spawn_eye = 1;
                call(h, op::BROADCAST_MISC, 9, 0, r);
            }
        }
        if r.net_mode != 1
            && r.pumpkin_moon == 0
            && !yes(h, op::DD2_ONGOING, r)
            && r.snow_moon == 0
            && (r.altar_count > 0 || r.skyblock_low_tiles != 0)
            && r.hard_mode != 0
            && r.spawn_eye == 0
            && rand(h, 10, r) == 0
            && !yes(h, op::ANY_BOSS, r)
            && (r.downed_mech_boss1 == 0 || r.downed_mech_boss2 == 0 || r.downed_mech_boss3 == 0 || yes(h, op::BOSSES_KEEP_SPAWNING, r))
        {
            if r.remix_world != 0 && r.get_good_world != 0 {
                if rand(h, 2, r) == 0 {
                    r.spawn_hard_boss = rand(h, 3, r) + 1;
                    call(h, op::BROADCAST_MISC, 108, 0, r);
                }
            } else {
                for _ in 0..1000 {
                    let num2 = rand(h, 3, r) + 1;
                    let (downed, line) = match num2 {
                        1 => (r.downed_mech_boss1, 28),
                        2 => (r.downed_mech_boss2, 29),
                        _ => (r.downed_mech_boss3, 30),
                    };
                    if num2 <= 3 && (downed == 0 || yes(h, op::BOSSES_KEEP_SPAWNING, r)) {
                        r.spawn_hard_boss = num2;
                        call(h, op::BROADCAST_MISC, line, 0, r);
                        break;
                    }
                }
            }
        }
        let max_value2 = if r.tenth_anniversary_world != 0 { 6 } else { 9 };
        if r.spawn_eye == 0 && r.moon_phase != 4 && rand(h, max_value2, r) == 0 && r.net_mode != 1 {
            if yes(h, op::ANY_PLAYER_LIFE_OVER_120, r) {
                r.blood_moon = 1;
            }
            if r.blood_moon != 0 {
                r.sundial_cooldown = 0;
                r.moondial_cooldown = 0;
                call(h, op::NOTIFY_PROGRESSION, 4, 0, r);
                call(h, op::BROADCAST_MISC, 8, 0, r);
            }
        }
    }
    r.time = 0.0;
    r.day_time = 0;
    if r.net_mode == 2 {
        call(h, op::SEND_WORLD_DATA, 0, 0, r);
    }
}

/// `Main.UpdateTime_StartDay` (66869-66971), statement for statement.
pub fn start_day(r: &mut WorldTimeRecord, h: &mut dyn WorldTimeHost, stop_events: &mut bool) {
    call(h, op::RESET_TREE_SHAKES, 0, 0, r);
    if r.fast_forward_to_dawn != 0 {
        r.fast_forward_to_dawn = 0;
        call(h, op::UPDATE_TIME_RATE, 0, 0, r);
    }
    call(h, op::MORNING_SETUP, 0, 0, r);
    if r.invasion_delay > 0 {
        r.invasion_delay -= 1;
    }
    r.prioritized_town_npc_type = 0;
    r.check_for_spawns = 0;
    r.time = 0.0;
    if r.blood_moon != 0 && r.net_mode != 1 {
        call(h, op::NOTIFY_PROGRESSION, 5, 0, r);
    }
    r.blood_moon = 0;
    call(h, op::MOON_EVENTS_SETUP, 0, 0, r);
    r.day_time = 1;
    if r.sundial_cooldown > 0 {
        r.sundial_cooldown -= 1;
    }
    r.moon_phase += 1;
    if r.moon_phase >= 8 {
        r.moon_phase = 0;
    }
    if r.drunk_world != 0 && r.net_mode != 1 {
        r.crimson = i32::from(r.crimson == 0);
    }
    if r.net_mode == 2 {
        call(h, op::SEND_WORLD_DATA, 0, 0, r);
    }
    if r.net_mode == 1 {
        return;
    }
    call(h, op::NOTIFY_PROGRESSION, 1, 0, r);
    if *stop_events {
        return;
    }
    if r.hard_mode != 0 && yes(h, op::DOWNED_MECH_BOSS_ANY, r) && rand(h, 20, r) == 0 {
        r.sundial_cooldown = 0;
        r.moondial_cooldown = 0;
        r.eclipse = 1;
        call(h, op::NOTIFY_PROGRESSION, 2, 0, r);
        if r.eclipse != 0 {
            call(h, op::BROADCAST_MISC, if r.remix_world != 0 { 106 } else { 20 }, 0, r);
        }
        if r.net_mode == 2 {
            call(h, op::SEND_WORLD_DATA, 0, 0, r);
        }
    } else {
        if r.snow_moon != 0 || r.pumpkin_moon != 0 || yes(h, op::DD2_ONGOING, r) {
            return;
        }
        if r.shadow_orb_smashed != 0 {
            if r.downed_goblins == 0 {
                if rand(h, 3, r) == 0 {
                    call(h, op::START_INVASION, 1, 0, r);
                }
            } else if (r.hard_mode != 0 && rand(h, 60, r) == 0) || (r.hard_mode == 0 && rand(h, 30, r) == 0) {
                call(h, op::START_INVASION, 1, 0, r);
            }
        }
        if r.invasion_type == 0
            && r.hard_mode != 0
            && (r.altar_count > 0 || r.skyblock_low_tiles != 0)
            && ((r.downed_pirates != 0 && rand(h, 60, r) == 0) || (r.downed_pirates == 0 && rand(h, 30, r) == 0))
        {
            call(h, op::START_INVASION, 3, 0, r);
        }
    }
}

/// `Main.UpdateTime_SpawnTownNPCs` (67046-67619), statement for statement. The count of active players vanilla takes first is
/// not used by anything, so it is not taken.
pub fn spawn_town_npcs(r: &mut WorldTimeRecord, h: &mut dyn WorldTimeHost) {
    let world_update_rate = h.op(op::WORLD_UPDATE_RATE, 0, 0, r);
    if r.net_mode == 1 || world_update_rate <= 0 {
        return;
    }
    r.check_for_spawns += 1;
    if r.check_for_spawns < 7200 / world_update_rate {
        return;
    }
    r.check_for_spawns = 0;
    call(h, op::TOWN_RESET, 0, 0, r);
    r.prioritized_town_npc_type = 0;
    r.town_counts = [0; 42];
    call(h, op::TOWN_SCAN, 0, 0, r);
    if r.prioritized_town_npc_type != 0 {
        return;
    }
    let c = r.town_counts;
    let fa = h.op(op::TOWN_FLAGS_A, 0, 0, r) as u32;
    let fb = h.op(op::TOWN_FLAGS_B, 0, 0, r) as u32;
    let a = |bit: u32| fa & (1 << bit) != 0;
    let b = |bit: u32| fb & (1 << bit) != 0;
    use town::*;
    let (flag, flag2, flag3, flag4, flag5) = (a(A_MERCHANT), a(A_ARMS_DEALER), a(A_NURSE), a(A_DYE_TRADER), a(A_DEMOLITIONIST));
    let tenth = r.tenth_anniversary_world != 0 && r.get_good_world == 0;
    let hard = r.hard_mode != 0;
    if !a(A_DOWNED_BOSS3) && c[7] == 0 && a(A_DUNGEON_SET) {
        call(h, op::SPAWN_OLD_MAN, 0, 0, r);
    }
    let flag6 = rand(h, 40, r) == 0;
    let mut flag7 = flag6 && c[40] >= 20;
    if a(A_PARTY_GIRL) {
        flag7 = true;
    }
    let mut flag8 = a(A_GENUINE_PARTY);
    if a(A_SLIME_GREEN) {
        flag8 = true;
    }
    let infected = a(A_INFECTED_SEED);
    let vampire = a(A_VAMPIRE_SEED);
    let any_early_boss = a(A_DOWNED_BOSS1) || a(A_DOWNED_BOSS2) || a(A_DOWNED_BOSS3);
    let can = |t: i32, ok: bool, r: &mut WorldTimeRecord, h: &mut dyn WorldTimeHost| {
        if ok {
            call(h, op::SET_CAN_SPAWN, t, 0, r);
        }
    };
    can(22, c[6] < 1, r, h);
    can(17, flag && c[2] < 1, r, h);
    can(18, flag3 && c[3] < 1 && c[2] > 0, r, h);
    can(19, flag2 && c[5] < 1, r, h);
    can(20, (infected || any_early_boss) && c[4] < 1, r, h);
    can(38, flag5 && c[2] > 0 && c[8] < 1, r, h);
    can(353, a(A_STYLIST) && c[22] < 1, r, h);
    can(369, a(A_ANGLER) && c[23] < 1, r, h);
    can(54, a(A_DOWNED_BOSS3) && c[9] < 1, r, h);
    can(107, a(A_GOBLIN) && c[11] < 1, r, h);
    can(441, a(A_TAX_COLLECTOR) && c[24] < 1, r, h);
    can(108, a(A_WIZARD) && c[10] < 1, r, h);
    can(124, a(A_MECH) && c[12] < 1, r, h);
    can(142, a(A_DOWNED_FROST) && c[13] < 1 && a(A_XMAS), r, h);
    can(178, (tenth || a(A_DOWNED_MECH_ANY)) && c[15] < 1, r, h);
    can(207, flag4 && c[16] < 1 && c[40] >= 4, r, h);
    can(228, a(A_DOWNED_QUEEN_BEE) && c[20] < 1, r, h);
    can(229, a(A_DOWNED_PIRATES) && c[21] < 1, r, h);
    can(160, c[14] < 1 && hard, r, h);
    can(209, hard && a(A_DOWNED_PLANT) && c[18] < 1, r, h);
    can(227, c[40] >= 8 && c[19] < 1, r, h);
    can(208, flag7 && c[17] < 1, r, h);
    can(550, a(A_BARTENDER) && c[25] < 1, r, h);
    can(588, a(A_GOLFER) && c[26] < 1, r, h);
    can(633, ((vampire && !infected) || a(A_BESTIARY_TENTH)) && c[27] < 1, r, h);
    can(637, a(A_CAT) && c[28] < 1, r, h);
    can(638, a(A_DOG) && c[29] < 1, r, h);
    can(656, b(B_BUNNY) && c[30] < 1, r, h);
    can(670, b(B_SLIME_BLUE) && c[31] < 1, r, h);
    can(678, flag8 && c[32] < 1, r, h);
    can(679, b(B_SLIME_OLD) && c[33] < 1, r, h);
    can(680, b(B_SLIME_PURPLE) && c[34] < 1, r, h);
    can(681, b(B_SLIME_RAINBOW) && c[35] < 1, r, h);
    can(682, b(B_SLIME_RED) && c[36] < 1, r, h);
    can(683, b(B_SLIME_YELLOW) && c[37] < 1, r, h);
    can(684, b(B_SLIME_COPPER) && c[38] < 1, r, h);
    let mut flag9 = [2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27].iter().all(|&n| c[n] > 0);
    if tenth {
        flag9 = true;
    }
    if b(B_PRINCESS) {
        flag9 = true;
    }
    can(663, flag9 && c[39] < 1, r, h);
    // The priority chain, in vanilla's order: the first that holds picks the type.
    let rules: [(i32, bool); 39] = [
        (20, infected && c[4] < 1),
        (633, vampire && !infected && c[27] < 1),
        (22, c[6] < 1),
        (17, flag && c[2] < 1),
        (18, flag3 && c[3] < 1 && c[2] > 0),
        (19, flag2 && c[5] < 1),
        (107, a(A_GOBLIN) && c[11] < 1),
        (108, a(A_WIZARD) && c[10] < 1),
        (20, any_early_boss && c[4] < 1),
        (38, flag5 && c[2] > 0 && c[8] < 1),
        (228, a(A_DOWNED_QUEEN_BEE) && c[20] < 1),
        (178, a(A_DOWNED_MECH_ANY) && c[15] < 1),
        (124, a(A_MECH) && c[12] < 1),
        (369, a(A_ANGLER) && c[23] < 1),
        (209, hard && a(A_DOWNED_PLANT) && c[18] < 1),
        (229, a(A_DOWNED_PIRATES) && c[21] < 1),
        (54, a(A_DOWNED_BOSS3) && c[9] < 1),
        (353, a(A_STYLIST) && c[22] < 1),
        (207, c[40] >= 4 && flag4 && c[16] < 1),
        (227, c[40] >= 8 && c[19] < 1),
        (208, flag7 && c[17] < 1),
        (142, a(A_DOWNED_FROST) && c[13] < 1 && a(A_XMAS)),
        (550, a(A_BARTENDER) && c[25] < 1),
        (588, a(A_GOLFER) && c[26] < 1),
        (441, a(A_TAX_COLLECTOR) && c[24] < 1),
        (160, hard && c[14] < 1),
        (633, a(A_BESTIARY_TENTH) && c[27] < 1),
        (663, flag9 && c[39] < 1),
        (684, b(B_SLIME_COPPER) && c[38] < 1),
        (670, b(B_SLIME_BLUE) && c[31] < 1),
        (678, flag8 && c[32] < 1),
        (679, b(B_SLIME_OLD) && c[33] < 1),
        (680, b(B_SLIME_PURPLE) && c[34] < 1),
        (682, b(B_SLIME_RED) && c[36] < 1),
        (683, b(B_SLIME_YELLOW) && c[37] < 1),
        (681, b(B_SLIME_RAINBOW) && c[35] < 1),
        (656, b(B_BUNNY) && c[30] < 1),
        (637, a(A_CAT) && c[28] < 1),
        (638, a(A_DOG) && c[29] < 1),
    ];
    r.prioritized_town_npc_type = rules.iter().find(|(_, ok)| *ok).map_or(0, |(t, _)| *t);
}

/// The host's operation, as the C ABI passes it.
pub type HostOp = extern "C" fn(op: i32, a: i32, b: i32, r: *mut WorldTimeRecord) -> i32;

struct FfiHost(HostOp);

impl WorldTimeHost for FfiHost {
    fn op(&mut self, op: i32, a: i32, b: i32, r: &mut WorldTimeRecord) -> i32 {
        (self.0)(op, a, b, r as *mut WorldTimeRecord)
    }
}

/// The record's size, for the host's layout check.
#[no_mangle]
pub extern "C" fn trs_world_time_layout() -> i32 {
    std::mem::size_of::<WorldTimeRecord>() as i32
}

/// Runs `Main.UpdateTime` on `record` with `host` answering the operations. 0 on success, 1 for a bad argument, 2 for a panic.
#[no_mangle]
pub extern "C" fn trs_world_update_time(record: *mut WorldTimeRecord, host: Option<HostOp>) -> i32 {
    let (Some(host), false) = (host, record.is_null()) else { return 1 };
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // SAFETY: the host passes its own record for the duration of the call.
        let r = unsafe { &mut *record };
        update_time(r, &mut FfiHost(host));
    }));
    if res.is_ok() { 0 } else { 2 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A host that records the operations and answers from a table; `rand` returns the queued values.
    struct Fake {
        log: Vec<(i32, i32, i32)>,
        answers: std::collections::HashMap<i32, i32>,
        rands: Vec<i32>,
    }

    impl WorldTimeHost for Fake {
        fn op(&mut self, op: i32, a: i32, b: i32, r: &mut WorldTimeRecord) -> i32 {
            self.log.push((op, a, b));
            match op {
                op::RAND_NEXT => self.rands.remove(0),
                op::START_RAIN => {
                    r.raining = 1;
                    0
                }
                op::START_DAY => {
                    r.day_time = 1;
                    r.time = 0.0;
                    a
                }
                _ => *self.answers.get(&op).unwrap_or(&0),
            }
        }
    }

    fn base() -> WorldTimeRecord {
        WorldTimeRecord { time: 1000.0, world_surface: 300.0, day_rate: 1, day_time: 1, num_clouds: 200, net_mode: 2, ded_serv: 1, ..Default::default() }
    }

    fn fake(rands: Vec<i32>) -> Fake {
        let mut answers = std::collections::HashMap::new();
        answers.insert(op::ANY_PLAYER_LIFE_120, 1);
        answers.insert(op::TOWN_NPC_COUNT, 0);
        answers.insert(op::SPAWN_PLAYER, -1);
        answers.insert(op::DEERCLOPS_PLAYER, -1);
        answers.insert(op::WORLD_UPDATE_RATE, 1);
        Fake { log: Vec::new(), answers, rands }
    }

    #[test]
    fn a_dry_day_tick_advances_the_clock_and_draws_in_vanilla_order() {
        let mut r = base();
        // Rain roll (num2 * 5.75), slime rain (not ready: num3 * 5, then the expert gate skips the draw), travel, homeless.
        let mut h = fake(vec![1, 1, 1]);
        update_time(&mut r, &mut h);
        assert_eq!(r.time, 1001.0);
        let draws: Vec<i32> = h.log.iter().filter(|e| e.0 == op::RAND_NEXT).map(|e| e.1).collect();
        assert_eq!(draws, vec![(86400.0 * 5.75) as i32, 27000 * 4, 27000]);
        assert_eq!(r.tile_block_light_718, 0);
        assert_eq!(r.check_for_spawns, 1, "the town spawn check runs natively and counts the tick");
    }

    #[test]
    fn a_rain_start_roll_of_zero_starts_rain() {
        let mut r = base();
        let mut h = fake(vec![0, 1, 1]);
        update_time(&mut r, &mut h);
        assert_eq!(r.raining, 1);
        assert_eq!(h.log.iter().filter(|e| e.0 == op::START_RAIN).count(), 1);
    }

    #[test]
    fn night_past_32400_starts_the_day_and_blocks_light_only_at_night() {
        let mut r = WorldTimeRecord { time: 32400.0, day_time: 0, ..base() };
        // The rain roll still draws at night; the slime-rain, travel and homeless rolls are day-only.
        let mut h = fake(vec![1]);
        update_time(&mut r, &mut h);
        // StartDay runs natively now: the tree shakes reset, the moon advances, the clock restarts.
        assert!(h.log.iter().any(|e| e.0 == op::RESET_TREE_SHAKES));
        assert_eq!(r.day_time, 1);
        assert_eq!(r.moon_phase, 1);
        assert_eq!(r.tile_block_light_718, 0);
        assert!(h.log.iter().any(|e| e.0 == op::METEOR_FALL));
    }

    #[test]
    fn day_past_54000_starts_the_night_with_the_meteor_and_blood_moon_rolls() {
        // Night start: meteor roll (50), then the blood moon roll (9) since nothing else gates it; the travel and homeless
        // rolls are not reached (time past 48600 unspawns instead).
        let mut r = WorldTimeRecord { time: 54000.0, downed_boss2: 1, downed_boss1: 1, ..base() };
        let mut h = fake(vec![1, 0, 0]);
        h.answers.insert(op::ANY_PLAYER_LIFE_OVER_120, 1);
        update_time(&mut r, &mut h);
        let draws: Vec<i32> = h.log.iter().filter(|e| e.0 == op::RAND_NEXT).map(|e| e.1).collect();
        assert_eq!(draws, vec![(86400.0 * 5.75) as i32, 50, 9]);
        assert_eq!(r.spawn_meteor, 1);
        assert_eq!(r.blood_moon, 1);
        assert_eq!(r.day_time, 0);
        assert_eq!(r.time, 0.0);
        assert!(h.log.contains(&(op::BROADCAST_MISC, 8, 0)));
    }

    #[test]
    fn town_spawns_wait_for_the_check_counter_then_pick_the_guide_first() {
        // The counter reaches 7200 / rate (rate 1): the scan runs, the Guide (22) is missing, so it is marked and prioritised.
        let mut r = WorldTimeRecord { check_for_spawns: 7199, ..base() };
        let mut h = fake(vec![1]);
        spawn_town_npcs(&mut r, &mut h);
        assert_eq!(r.check_for_spawns, 0);
        assert!(h.log.contains(&(op::TOWN_SCAN, 0, 0)));
        assert!(h.log.contains(&(op::SET_CAN_SPAWN, 22, 0)));
        assert_eq!(r.prioritized_town_npc_type, 22);
        // One tick short of the threshold: only the counter moves.
        let mut r2 = WorldTimeRecord { check_for_spawns: 10, ..base() };
        let mut h2 = fake(vec![]);
        spawn_town_npcs(&mut r2, &mut h2);
        assert_eq!(r2.check_for_spawns, 11);
        assert!(!h2.log.iter().any(|e| e.0 == op::TOWN_SCAN));
    }

    #[test]
    fn the_merchant_comes_before_the_nurse_once_the_guide_lives() {
        let mut r = WorldTimeRecord { check_for_spawns: 7199, ..base() };
        r.town_counts[6] = 1; // the Guide lives (the fake scan leaves the counts as set here)
        let mut h = fake(vec![1]);
        h.answers.insert(op::TOWN_FLAGS_A, (1 << town::A_MERCHANT) | (1 << town::A_NURSE));
        // The native side clears the counts before the scan; the fake scan writes them back.
        struct Scan(Fake, [i32; 42]);
        impl WorldTimeHost for Scan {
            fn op(&mut self, op: i32, a: i32, b: i32, r: &mut WorldTimeRecord) -> i32 {
                if op == op::TOWN_SCAN {
                    r.town_counts = self.1;
                }
                self.0.op(op, a, b, r)
            }
        }
        let counts = r.town_counts;
        let mut s = Scan(h, counts);
        spawn_town_npcs(&mut r, &mut s);
        assert_eq!(r.prioritized_town_npc_type, 17);
        assert!(s.0.log.contains(&(op::SET_CAN_SPAWN, 17, 0)));
        assert!(!s.0.log.contains(&(op::SET_CAN_SPAWN, 18, 0)), "no nurse before a merchant lives");
    }

    #[test]
    fn the_moon_lord_countdown_spawns_at_zero() {
        let mut r = WorldTimeRecord { moon_lord_countdown: 1, ..base() };
        let mut h = fake(vec![1, 1, 1]);
        h.answers.insert(op::MOON_LORD_TARGET, 3);
        update_time(&mut r, &mut h);
        assert_eq!(r.moon_lord_countdown, 0);
        assert!(h.log.contains(&(op::SPAWN_ON_PLAYER, 3, 398)));
    }
}
