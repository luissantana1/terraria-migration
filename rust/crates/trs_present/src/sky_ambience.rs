//! Plan 69 (7f7a): `Terraria.GameContent.Ambience.AmbienceServer` (pristine `AmbienceServer.cs`, 204 lines), ported literally.
//! It decides which ambient sky entity a player sees, every `dayRate`-scaled tick, and asks for it through the spawn packet
//! (`NetAmbienceModule.SerializeSkyEntitySpawn`: one `Main.rand.Next()` for the seed). The client then calls
//! `AmbientSky.Spawn` with that seed (`sky_ambient::spawn_on_registry`).
//!
//! The random draws are vanilla's `Main.rand` (the simulation's stream), in vanilla's order. The conditions are the
//! insertion order of the `_spawnConditions` dictionary (the enumeration order vanilla's `Where` sees). Sounds are not here.

use crate::sky_ambient::SkyEntityType;
use crate::sky_registry::SkyPlayer;
use trs_world::rng::UnifiedRandom;

/// `AmbienceServer.AmbienceSpawnInfo`: a forced spawn, `targetPlayer` -1 for any player that can see the ambience.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpawnInfo {
    pub ty: SkyEntityType,
    pub target_player: i32,
}

/// One spawn request as the server sends it: the player index, the type and the seed the packet carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spawn {
    pub player: usize,
    pub ty: SkyEntityType,
    pub seed: i32,
}

/// The world inputs the server reads (`Main` fields, `NPC` statics and the player records).
#[derive(Clone, Debug, PartialEq)]
pub struct AmbienceWorld {
    pub day_time: bool,
    pub time: f64,
    pub raining: bool,
    pub eclipse: bool,
    pub blood_moon: bool,
    pub pumpkin_moon: bool,
    pub snow_moon: bool,
    pub hard_mode: bool,
    pub happy_windy_day: bool,
    pub too_windy_for_butterflies: bool,
    pub butterfly_chance: i32,
    pub tenth_anniversary_world: bool,
    pub underworld_layer: i32,
    pub world_surface: f64,
    /// `Main.dayRate`.
    pub day_rate: i32,
    /// `Main.player` (all slots; `active` decides).
    pub players: Vec<SkyPlayer>,
}

/// The types in `_spawnConditions`' insertion order (the constructor's order).
pub const CONDITION_ORDER: [SkyEntityType; 17] = [
    SkyEntityType::BirdsV,
    SkyEntityType::Wyvern,
    SkyEntityType::Airship,
    SkyEntityType::AirBalloon,
    SkyEntityType::Eyeball,
    SkyEntityType::Butterflies,
    SkyEntityType::LostKite,
    SkyEntityType::Vulture,
    SkyEntityType::Bats,
    SkyEntityType::PixiePosse,
    SkyEntityType::Seagulls,
    SkyEntityType::SlimeBalloons,
    SkyEntityType::Gastropods,
    SkyEntityType::Pegasus,
    SkyEntityType::EaterOfSouls,
    SkyEntityType::Crimera,
    SkyEntityType::Hellbats,
];

fn is_sunny_day(w: &AmbienceWorld) -> bool {
    !w.raining && w.day_time && !w.eclipse
}

fn is_sunset(w: &AmbienceWorld) -> bool {
    w.day_time && w.time > 40500.0
}

fn is_calm_night(w: &AmbienceWorld) -> bool {
    !w.raining && !w.day_time && !w.blood_moon && !w.pumpkin_moon && !w.snow_moon
}

/// The spawn condition of each type (`_spawnConditions`).
pub fn condition(ty: SkyEntityType, w: &AmbienceWorld) -> bool {
    use SkyEntityType::*;
    match ty {
        BirdsV => is_sunny_day(w),
        Wyvern => is_sunny_day(w) && w.hard_mode,
        Airship => is_sunny_day(w) && w.happy_windy_day,
        AirBalloon => is_sunny_day(w) && !w.happy_windy_day,
        Eyeball => !w.day_time,
        Butterflies => is_sunny_day(w) && !w.happy_windy_day && !w.too_windy_for_butterflies && w.butterfly_chance < 6,
        LostKite => w.day_time && !w.eclipse && w.happy_windy_day,
        Vulture => is_sunny_day(w),
        Bats => (is_sunset(w) && is_sunny_day(w)) || is_calm_night(w),
        PixiePosse => is_sunny_day(w) || is_calm_night(w),
        Seagulls => is_sunny_day(w),
        SlimeBalloons => is_sunny_day(w) && w.happy_windy_day,
        Gastropods => is_calm_night(w),
        Pegasus => is_sunny_day(w),
        EaterOfSouls => is_sunny_day(w) || is_calm_night(w),
        Crimera => is_sunny_day(w) || is_calm_night(w),
        Hellbats => true,
        BoneSerpent | Meteor => false,
    }
}

/// `_secondarySpawnConditionsPerPlayer`: the zone a type needs as a second condition (`None`: the type has none).
pub fn secondary(ty: SkyEntityType, p: &SkyPlayer) -> Option<bool> {
    use SkyEntityType::*;
    match ty {
        Vulture => Some(p.zone_desert),
        PixiePosse => Some(p.zone_hallow),
        Seagulls => Some(p.zone_beach),
        Gastropods => Some(p.zone_hallow),
        Pegasus => Some(p.zone_hallow),
        EaterOfSouls => Some(p.zone_corrupt),
        Crimera => Some(p.zone_crimson),
        Bats => Some(p.zone_jungle),
        _ => None,
    }
}

/// `IsPlayerInAPlaceWhereTheyCanSeeAmbienceSky`.
fn can_see_sky(p: &SkyPlayer, w: &AmbienceWorld) -> bool {
    (p.position[1] as f64) <= w.world_surface * 16.0 + 1600.0
}

/// `IsPlayerInAPlaceWhereTheyCanSeeAmbienceHell`.
fn can_see_hell(p: &SkyPlayer, w: &AmbienceWorld) -> bool {
    p.position[1] >= ((w.underworld_layer - 100) * 16) as f32
}

fn can_see(p: &SkyPlayer, w: &AmbienceWorld) -> bool {
    can_see_sky(p, w) || can_see_hell(p, w)
}

/// `IsPlayerAtRightHeightForType`.
fn at_height(ty: SkyEntityType, p: &SkyPlayer, w: &AmbienceWorld) -> bool {
    if ty == SkyEntityType::Hellbats { can_see_hell(p, w) } else { can_see_sky(p, w) }
}

/// `AmbienceServer`: the spawn timer, the conditions and the forced spawns.
#[derive(Clone, Debug, PartialEq)]
pub struct AmbienceServer {
    updates_until_next_attempt: i32,
    forced: Vec<SpawnInfo>,
}

impl AmbienceServer {
    /// The constructor: `ResetSpawnTime()` (one `Main.rand.Next(600, 7200)`).
    pub fn new(w: &AmbienceWorld, rand: &mut UnifiedRandom) -> Self {
        let mut s = AmbienceServer { updates_until_next_attempt: 0, forced: Vec::new() };
        s.reset_spawn_time(w, rand);
        s
    }

    /// `ResetSpawnTime()`.
    pub fn reset_spawn_time(&mut self, w: &AmbienceWorld, rand: &mut UnifiedRandom) {
        self.updates_until_next_attempt = rand.next_range(600, 7200);
        if w.tenth_anniversary_world {
            self.updates_until_next_attempt /= 2;
        }
    }

    /// `ForceEntitySpawn(info)`.
    pub fn force_entity_spawn(&mut self, info: SpawnInfo) {
        self.forced.push(info);
    }

    pub fn updates_until_next_attempt(&self) -> i32 {
        self.updates_until_next_attempt
    }

    /// `FindPlayerThatCanSeeBackgroundAmbience`: the players that can see it, one drawn with `Main.rand.Next(count)`.
    fn find_player(w: &AmbienceWorld, rand: &mut UnifiedRandom) -> Option<usize> {
        let seen: Vec<usize> = (0..w.players.len()).filter(|&i| w.players[i].active && can_see(&w.players[i], w)).collect();
        let num = seen.len() as i32;
        if num != 0 {
            let k = rand.next_max(num) as usize;
            Some(seen[k])
        } else {
            None
        }
    }

    /// `SpawnForPlayer`: the packet's seed is `Main.rand.Next()` (NetAmbienceModule.SerializeSkyEntitySpawn).
    fn spawn_for(player: usize, ty: SkyEntityType, rand: &mut UnifiedRandom) -> Spawn {
        let seed = rand.next();
        Spawn { player, ty, seed }
    }

    /// `SpawnForcedEntities()`: the forced list in reverse order, each removed after it is handled.
    fn spawn_forced(&mut self, w: &AmbienceWorld, rand: &mut UnifiedRandom, out: &mut Vec<Spawn>) {
        if self.forced.is_empty() {
            return;
        }
        for num in (0..self.forced.len()).rev() {
            let info = self.forced[num];
            let player = if info.target_player == -1 {
                Self::find_player(w, rand)
            } else {
                Some(info.target_player as usize)
            };
            if let Some(p) = player {
                if p < w.players.len() && at_height(info.ty, &w.players[p], w) {
                    out.push(Self::spawn_for(p, info.ty, rand));
                }
            }
            self.forced.remove(num);
        }
    }

    /// `Update()`: the forced spawns, the timer, then one random spawn when a player can see one. Returns the spawns this
    /// tick, in order.
    pub fn update(&mut self, w: &AmbienceWorld, rand: &mut UnifiedRandom) -> Vec<Spawn> {
        let mut out = Vec::new();
        self.spawn_forced(w, rand, &mut out);
        if self.updates_until_next_attempt > 0 {
            self.updates_until_next_attempt -= w.day_rate;
            return out;
        }
        self.reset_spawn_time(w, rand);
        let source: Vec<SkyEntityType> = CONDITION_ORDER.iter().copied().filter(|&t| condition(t, w)).collect();
        if source.is_empty() {
            return out;
        }
        let Some(pi) = Self::find_player(w, rand) else {
            return out;
        };
        let p = w.players[pi].clone();
        let mut source2: Vec<SkyEntityType> = source
            .iter()
            .copied()
            .filter(|&t| at_height(t, &p, w) && secondary(t, &p) == Some(true))
            .collect();
        let mut num = source2.len() as i32;
        if num == 0 || rand.next_max(5) < 3 {
            source2 = source.iter().copied().filter(|&t| at_height(t, &p, w) && secondary(t, &p).unwrap_or(true)).collect();
            num = source2.len() as i32;
        }
        if num != 0 {
            let ty = source2[rand.next_max(num) as usize];
            out.push(Self::spawn_for(pi, ty, rand));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sky_registry::SkyPlayer;

    fn world() -> AmbienceWorld {
        AmbienceWorld {
            day_time: true,
            time: 27000.0,
            raining: false,
            eclipse: false,
            blood_moon: false,
            pumpkin_moon: false,
            snow_moon: false,
            hard_mode: false,
            happy_windy_day: false,
            too_windy_for_butterflies: false,
            butterfly_chance: 0,
            tenth_anniversary_world: false,
            underworld_layer: 400,
            world_surface: 150.0,
            day_rate: 1,
            players: vec![SkyPlayer { active: true, position: [100.0, 100.0], center: [110.0, 121.0], ..Default::default() }],
        }
    }

    #[test]
    fn spawn_timer_is_drawn_from_600_to_7200() {
        let mut rand = UnifiedRandom::new(7);
        let w = world();
        let s = AmbienceServer::new(&w, &mut rand);
        assert!((600..7200).contains(&s.updates_until_next_attempt()));
    }

    #[test]
    fn tenth_anniversary_world_halves_the_timer() {
        let mut a = UnifiedRandom::new(7);
        let mut b = UnifiedRandom::new(7);
        let plain = AmbienceServer::new(&world(), &mut a).updates_until_next_attempt();
        let mut tenth = world();
        tenth.tenth_anniversary_world = true;
        let halved = AmbienceServer::new(&tenth, &mut b).updates_until_next_attempt();
        assert_eq!(halved, plain / 2);
    }

    #[test]
    fn conditions_follow_the_day_and_night() {
        let mut w = world();
        assert!(condition(SkyEntityType::BirdsV, &w));
        assert!(!condition(SkyEntityType::Eyeball, &w));
        w.day_time = false;
        assert!(condition(SkyEntityType::Eyeball, &w));
        assert!(!condition(SkyEntityType::BirdsV, &w));
        assert!(condition(SkyEntityType::Hellbats, &w));
    }

    #[test]
    fn a_forced_spawn_is_handled_once_in_reverse_order() {
        let mut rand = UnifiedRandom::new(11);
        let w = world();
        let mut s = AmbienceServer::new(&w, &mut rand);
        s.force_entity_spawn(SpawnInfo { ty: SkyEntityType::BirdsV, target_player: 0 });
        s.force_entity_spawn(SpawnInfo { ty: SkyEntityType::Hellbats, target_player: 0 });
        let out = s.update(&w, &mut rand);
        // Hellbats needs the underworld height; the player sits above it, so only the sky type spawns.
        assert_eq!(out.iter().filter(|x| x.ty == SkyEntityType::BirdsV).count(), 1);
        assert!(out.iter().all(|x| x.player == 0));
        assert!(s.forced.is_empty());
    }
}
