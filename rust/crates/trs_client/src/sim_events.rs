//! Step 11a (plan 73): the one-time data of a sim tick, split from the state the newest snapshot replaces.
//!
//! A snapshot may be skipped by the draw loop (from 11c on), so anything that happens once must not live only in it. The sim
//! thread takes such data out of each tick's down-frame ([`TickEvents::take_from`]) and queues it in tick order; the draw loop
//! gets every tick's events, once ([`EventReader::take_until`]). What the host sends whole every tick (the chat lines, the
//! houses, the assignment counter, ...) stays in the frame: the newest copy says it all.

use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::Receiver;

use terraria_rs::sim::effect::Effect;
use terraria_rs::sim::nearby::NearbyChest;
use terraria_rs::sim::snapshot::LightRow;

use crate::creative_feed::HostResearch;
use crate::hit_feed::HostHitFeed;
use crate::host_link::{HostPopupFeed, SnapshotFrame, TileBlock};
use crate::hover_facts::SetPiece;
use crate::progress_feed::{AchievementRec, BestiaryRow};

/// `Player.TryOpeningFullscreenMap` ran in the tick: the values the map opens with (the town feed, kind 0x95).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MapOpen {
    pub pylon_tile: [i16; 2],
    pub reset_map: bool,
    pub map_pos: [f32; 2],
    pub map_scale: f32,
}

/// The parts the host sends only when they changed. The client keeps the newest of each.
#[derive(Clone, Debug, Default)]
pub struct Changed {
    pub nearby: Option<Vec<NearbyChest>>,
    pub research: Option<Vec<HostResearch>>,
    pub achievement_list: Option<Vec<AchievementRec>>,
    pub bestiary: Option<Vec<BestiaryRow>>,
    pub sets: Option<HashMap<i32, SetPiece>>,
}

impl Changed {
    /// Takes over what `newer` changed.
    pub fn merge(&mut self, newer: Changed) {
        fn take<T>(a: &mut Option<T>, b: Option<T>) {
            if b.is_some() {
                *a = b;
            }
        }
        take(&mut self.nearby, newer.nearby);
        take(&mut self.research, newer.research);
        take(&mut self.achievement_list, newer.achievement_list);
        take(&mut self.bestiary, newer.bestiary);
        take(&mut self.sets, newer.sets);
    }

    /// Puts the parts back where the client reads them, in the newest frame.
    pub fn put_into(self, f: &mut SnapshotFrame) {
        f.nearby = self.nearby;
        if let Some(c) = &mut f.creative {
            c.research = self.research;
        }
        if let Some(p) = &mut f.progress {
            p.achievement_list = self.achievement_list;
            p.bestiary = self.bestiary;
        }
        if let Some(h) = &mut f.hover {
            h.sets = self.sets;
        }
    }
}

/// What happened once in one tick.
#[derive(Debug, Default)]
pub struct TickEvents {
    /// The sim thread's count of ticks (from 1). The host's own tick is `tick`.
    pub seq: u64,
    pub tick: u64,
    /// The client-effect rows, in emission order.
    pub effects: Vec<Effect>,
    /// The tick's `Lighting.AddLight` calls: vanilla's light engine gets those of every update before its next pass.
    pub lights: Vec<LightRow>,
    pub popups: Option<HostPopupFeed>,
    pub hits: Option<HostHitFeed>,
    /// The answer to this tick's tile request. A delta: skipping one would leave stale tiles.
    pub tiles: Option<TileBlock>,
    pub map_open: Option<MapOpen>,
    /// `Main.ItemIconCacheUpdate` ran, with this item id.
    pub icon_cache: Option<i32>,
    pub changed: Changed,
    /// Pings of other players, in tiles.
    pub pings: Vec<[f32; 2]>,
    /// What the server lets cross the sky.
    pub sky: Vec<crate::online::InSky>,
    pub sounds: Vec<crate::sound_effects::FxSound>,
    /// A crafting station was used or left.
    pub station: Option<crate::station::StationNews>,
    pub particles: Vec<(i32, trs_present::particles::Settings)>,
}

impl TickEvents {
    /// Moves the one-time data out of a down-frame.
    pub fn take_from(seq: u64, f: &mut SnapshotFrame, tiles: Option<TileBlock>) -> Self {
        Self {
            seq,
            tick: f.tick,
            effects: std::mem::take(&mut f.snapshot.client_fx.rows),
            lights: std::mem::take(&mut f.snapshot.lights),
            popups: f.popups.take(),
            hits: f.hits.take(),
            tiles,
            map_open: f.town.as_ref().filter(|t| t.open_map).map(|t| MapOpen {
                pylon_tile: t.pylon_tile,
                reset_map: t.reset_map,
                map_pos: t.map_pos,
                map_scale: t.map_scale,
            }),
            pings: f.others.as_mut().map(|o| std::mem::take(&mut o.pings)).unwrap_or_default(),
            sky: f.others.as_mut().map(|o| std::mem::take(&mut o.sky)).unwrap_or_default(),
            sounds: f.heard.as_mut().map(|h| std::mem::take(&mut h.sounds)).unwrap_or_default(),
            particles: f.looks.as_mut().map(|l| std::mem::take(&mut l.particles)).unwrap_or_default(),
            station: f.station.take(),
            icon_cache: f.interact.as_ref().filter(|i| i.cache_updated).map(|i| i.cache_item_id),
            changed: Changed {
                nearby: f.nearby.take(),
                research: f.creative.as_mut().and_then(|c| c.research.take()),
                achievement_list: f.progress.as_mut().and_then(|p| p.achievement_list.take()),
                bestiary: f.progress.as_mut().and_then(|p| p.bestiary.take()),
                sets: f.hover.as_mut().and_then(|h| h.sets.take()),
            },
        }
    }
}

/// The draw loop's end of the event queue. The sim thread sends a tick's events before it publishes the tick's snapshot, so the
/// events of a published tick are always there; events of a tick newer than the snapshot in hand wait for their snapshot.
pub struct EventReader {
    rx: Receiver<TickEvents>,
    waiting: VecDeque<TickEvents>,
}

impl EventReader {
    pub fn new(rx: Receiver<TickEvents>) -> Self {
        Self { rx, waiting: VecDeque::new() }
    }

    /// Replaces `out` with the events of every tick up to `seq` not taken before, oldest first.
    pub fn take_until(&mut self, seq: u64, out: &mut Vec<TickEvents>) {
        out.clear();
        self.waiting.extend(self.rx.try_iter());
        while self.waiting.front().is_some_and(|e| e.seq <= seq) {
            out.extend(self.waiting.pop_front());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(seq: u64) -> TickEvents {
        TickEvents { seq, ..Default::default() }
    }

    #[test]
    fn every_tick_is_given_once_in_order_and_newer_ones_wait() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut r = EventReader::new(rx);
        let mut out = Vec::new();
        for k in 1..=4 {
            tx.send(ev(k)).unwrap();
        }
        // The snapshot in hand is tick 3's: tick 4's events wait for their snapshot.
        r.take_until(3, &mut out);
        assert_eq!(out.iter().map(|e| e.seq).collect::<Vec<_>>(), [1, 2, 3]);
        r.take_until(3, &mut out);
        assert!(out.is_empty());
        tx.send(ev(5)).unwrap();
        r.take_until(5, &mut out);
        assert_eq!(out.iter().map(|e| e.seq).collect::<Vec<_>>(), [4, 5]);
    }

    #[test]
    fn a_change_survives_a_later_tick_without_one() {
        let row = |item| HostResearch { item, have: 0, needed: 1, order: 0 };
        let mut c = Changed::default();
        c.merge(Changed { research: Some(vec![row(1)]), nearby: Some(Vec::new()), ..Default::default() });
        c.merge(Changed { research: Some(vec![row(2)]), ..Default::default() });
        c.merge(Changed::default());
        assert_eq!(c.research.unwrap()[0].item, 2);
        assert!(c.nearby.is_some() && c.bestiary.is_none());
    }
}
