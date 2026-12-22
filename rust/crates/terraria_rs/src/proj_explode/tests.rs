use super::*;
use std::collections::HashMap;

/// A small world: tiles (type, active), walls, a log of the writes.
#[derive(Default)]
struct World {
    tiles: HashMap<(i32, i32), (i32, bool)>,
    walls: HashMap<(i32, i32), i32>,
    dungeon: Vec<i32>,
    cracked: Vec<i32>,
    log: Vec<String>,
    rand: Vec<i32>,
}

impl ExplodeEnv for World {
    fn rand_next(&mut self, max: i32) -> i32 {
        let v = if self.rand.is_empty() { 0 } else { self.rand.remove(0) };
        self.log.push(format!("rand {max}={v}"));
        v
    }
    fn tile(&mut self, i: i32, j: i32) -> Option<Tile> {
        let (ty, active) = *self.tiles.get(&(i, j)).unwrap_or(&(0, false));
        Some(Tile { ty, active, nactive: active, ..Tile::default() })
    }
    fn tile_strict(&mut self, i: i32, j: i32) -> Tile {
        self.tile(i, j).unwrap()
    }
    fn wall_strict(&mut self, i: i32, j: i32) -> i32 {
        self.wall(i, j).unwrap()
    }
    fn wall(&mut self, i: i32, j: i32) -> Option<i32> {
        Some(*self.walls.get(&(i, j)).unwrap_or(&0))
    }
    fn frame_y(&mut self, _: i32, _: i32) -> i32 {
        0
    }
    fn dungeon_or_chest(&mut self, t: i32) -> bool {
        self.dungeon.contains(&t)
    }
    fn cracked(&mut self, t: i32) -> bool {
        self.cracked.contains(&t)
    }
    fn kill_tile(&mut self, i: i32, j: i32) {
        self.log.push(format!("kill {i},{j}"));
        self.tiles.remove(&(i, j));
    }
    fn kill_wall(&mut self, i: i32, j: i32) {
        self.log.push(format!("killwall {i},{j}"));
        self.walls.remove(&(i, j));
    }
    fn send_tile(&mut self, kind: i32, i: i32, j: i32, extra: i32) {
        self.log.push(format!("send {kind} {i},{j} {extra}"));
    }
    fn place_tile(&mut self, i: i32, j: i32, t: i32) -> bool {
        self.log.push(format!("place {i},{j} {t}"));
        self.tiles.insert((i, j), (t, true));
        true
    }
    fn slope_tile(&mut self, i: i32, j: i32) {
        self.log.push(format!("slope {i},{j}"));
    }
    fn block_below_makes_sand_fall(&mut self, _: i32, _: i32) -> bool {
        false
    }
    fn solid_tile3(&mut self, _: i32, _: i32) -> bool {
        true
    }
    fn far_from_closest_player(&mut self) -> bool {
        false
    }
    fn request_item(&mut self, t: i32, stack: i32, flags: i32) {
        self.log.push(format!("item {t}x{stack} f{flags}"));
    }
    fn convert(&mut self, i: i32, j: i32, conversion: i32) {
        self.log.push(format!("convert {i},{j} {conversion}"));
    }
    fn set_mining(&mut self, on: bool) {
        self.log.push(format!("mining {on}"));
    }
    fn sound_item127(&mut self) {
        self.log.push("sound127".into());
    }
    fn dust16(&mut self, t: i32) {
        self.log.push(format!("dust {t}"));
    }
}

fn bomb(ty: i32, x: f32, y: f32) -> ExplodeCtx {
    ExplodeCtx { ty, flags: flag::MINE, max_tiles_x: 1000, max_tiles_y: 1000, underworld_layer: 800, pos_x: x, pos_y: y, center_x: x + 11.0, center_y: y + 11.0, width: 22, height: 22, ..ExplodeCtx::default() }
}

#[test]
fn not_mine_does_nothing() {
    let mut w = World::default();
    let mut c = bomb(28, 1600.0, 1600.0);
    c.flags = 0;
    kill_explode_tiles(&c, &mut w);
    assert!(w.log.is_empty());
}

#[test]
fn bomb_kills_a_disc_of_radius_four_and_spares_the_dungeon() {
    let mut w = World { dungeon: vec![41], ..World::default() };
    for i in 90..111 {
        for j in 90..111 {
            w.tiles.insert((i, j), (if i == 100 && j == 101 { 41 } else { 1 }, true));
        }
    }
    kill_explode_tiles(&bomb(28, 1600.0, 1600.0), &mut w);
    let kills = w.log.iter().filter(|l| l.starts_with("kill ")).count();
    // Tiles with sqrt(di^2 + dj^2) < 4 around (100, 100): 45 cells, minus the dungeon brick.
    assert_eq!(kills, 44);
    assert!(w.tiles.contains_key(&(100, 101)));
    assert!(!w.log.iter().any(|l| l.starts_with("killwall")));
    assert_eq!(w.log.first().map(String::as_str), Some("mining true"));
    assert_eq!(w.log.last().map(String::as_str), Some("mining false"));
}

#[test]
fn open_air_in_the_blast_explodes_walls() {
    let mut w = World::default();
    for i in 95..106 {
        for j in 95..106 {
            if (i, j) != (100, 100) {
                w.walls.insert((i, j), 4);
            }
        }
    }
    let c = bomb(28, 1600.0, 1600.0);
    assert!(should_wall_explode(&mut w, 1600.0, 1600.0, 4, 96, 104, 96, 104));
    kill_explode_tiles(&c, &mut w);
    assert!(w.log.iter().any(|l| l == "killwall 100,101"));
    w.walls.insert((50, 50), 4);
    assert!(!should_wall_explode(&mut w, 800.0, 800.0, 0, 50, 50, 50, 50));
}

#[test]
fn can_explode_tile_rules() {
    let mut w = World::default();
    let mut c = bomb(28, 0.0, 0.0);
    w.tiles.insert((1, 1), (107, true));
    assert!(!can_explode_tile(&c, &mut w, 1, 1, false));
    assert!(can_explode_tile(&c, &mut w, 1, 1, true));
    w.tiles.insert((1, 1), (77, true));
    assert!(can_explode_tile(&c, &mut w, 1, 799, false));
    w.tiles.insert((1, 800), (77, true));
    assert!(!can_explode_tile(&c, &mut w, 1, 800, false));
    c.flags |= flag::HARD_MODE;
    assert!(can_explode_tile(&c, &mut w, 1, 800, false));
    w.walls.insert((2, 2), 350);
    w.tiles.insert((2, 2), (1, true));
    assert!(!can_explode_tile(&c, &mut w, 2, 2, false));
}

#[test]
fn sand_ball_places_its_block_or_drops_the_item() {
    let mut w = World::default();
    let mut c = bomb(31, 1600.0, 1600.0);
    c.ai_style = 10;
    c.net_mode = 2;
    kill_explode_tiles(&c, &mut w);
    assert_eq!(w.log, vec!["place 100,100 53", "send 1 100,100 53"]);
    let mut w = World::default();
    w.tiles.insert((100, 100), (1, true));
    kill_explode_tiles(&c, &mut w);
    assert_eq!(w.log, vec!["item 169x1 f0"]);
}

#[test]
fn ammo_return_and_convert() {
    let mut w = World::default();
    let mut c = bomb(171, 1600.0, 1600.0);
    c.ai1 = 3.0;
    kill_explode_tiles(&c, &mut w);
    assert_eq!(w.log, vec!["item 965x7 f2"]);
    let mut w = World::default();
    kill_explode_tiles(&bomb(69, 1600.0, 1600.0), &mut w);
    assert_eq!(w.log, vec!["convert 100,100 2"]);
}

#[test]
fn cs_int_matches_cvttss2si() {
    assert_eq!(cs_int(f32::NAN), i32::MIN);
    assert_eq!(cs_int(3e9), i32::MIN);
    assert_eq!(cs_int(-3.7), -3);
}
