//! Storage-neutral, single-threaded liquid-cell update.
//!
//! The game owns tile storage and the active queues. This module only reads/writes through
//! `TileStore` and emits ordered commands for queue and interaction side effects.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tile {
    pub liquid: u8,
    pub liquid_type: u8,
    pub active: bool,
    pub solid: bool,
    pub solid_top: bool,
    pub skip_liquid: bool,
    pub checking_liquid: bool,
}

impl Tile {
    fn blocks(self) -> bool {
        self.active && self.solid && !self.solid_top
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    pub x: i32,
    pub y: i32,
    pub kill: i32,
    pub delay: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub underworld_layer: i32,
    pub quick_fall: bool,
    pub quick_settle: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    AddWater(i32, i32),
    CheckInteraction(i32, i32, u8),
    /// The game owns UnifiedRandom, so the caller performs this conditional rounding draw.
    RandomRoundUp30(i32, i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepError {
    NeedRegion { x: i32, y: i32 },
}

pub trait TileStore {
    fn tile(&self, x: i32, y: i32) -> Option<Tile>;
    fn set_tile(&mut self, x: i32, y: i32, tile: Tile) -> bool;
}

fn read<S: TileStore>(store: &S, x: i32, y: i32) -> Result<Tile, StepError> {
    store.tile(x, y).ok_or(StepError::NeedRegion { x, y })
}

fn write<S: TileStore>(store: &mut S, x: i32, y: i32, tile: Tile) -> Result<(), StepError> {
    if store.set_tile(x, y, tile) {
        Ok(())
    } else {
        Err(StepError::NeedRegion { x, y })
    }
}

fn add<S: TileStore>(
    store: &mut S,
    commands: &mut Vec<Command>,
    x: i32,
    y: i32,
) -> Result<(), StepError> {
    let mut tile = read(store, x, y)?;
    // This is the state-dependent gate at the top of C# AddWater.  Queue capacity and the
    // special tile-546 exception remain caller-owned; neither is reached by the bounded demo.
    if tile.checking_liquid || tile.liquid == 0 || tile.blocks() {
        return Ok(());
    }
    tile.checking_liquid = true;
    tile.skip_liquid = false;
    write(store, x, y, tile)?;
    commands.push(Command::AddWater(x, y));
    Ok(())
}

fn rounded_average(total: i32, count: i32) -> u8 {
    ((total as f64 / count as f64).round_ties_even() as i32).clamp(0, 255) as u8
}

/// Updates one active liquid entry. The caller applies emitted commands in order.
/// A region must contain x-3..x+3 and y-1..y+1; no partial result is committed when it does not.
pub fn update_entry<S: TileStore>(
    store: &mut S,
    entry: &mut Entry,
    state: State,
    commands: &mut Vec<Command>,
) -> Result<(), StepError> {
    // Establish the whole read boundary before mutating anything.
    for yy in entry.y - 1..=entry.y + 1 {
        for xx in entry.x - 3..=entry.x + 3 {
            read(store, xx, yy)?;
        }
    }
    let x = entry.x;
    let y = entry.y;
    let mut center = read(store, x, y)?;
    if center.blocks() {
        entry.kill = 999;
        return Ok(());
    }
    let old_liquid = center.liquid;
    if y > state.underworld_layer && center.liquid_type == 0 && center.liquid > 0 {
        center.liquid -= center.liquid.min(2);
    }
    if center.liquid == 0 {
        write(store, x, y, center)?;
        entry.kill = 999;
        return Ok(());
    }

    if center.liquid_type != 0 {
        commands.push(Command::CheckInteraction(x, y, center.liquid_type));
        let delay_limit = if center.liquid_type == 1 {
            5
        } else if center.liquid_type == 2 {
            10
        } else {
            0
        };
        if !state.quick_fall && delay_limit != 0 && entry.delay < delay_limit {
            entry.delay += 1;
            write(store, x, y, center)?;
            return Ok(());
        }
        if delay_limit != 0 {
            entry.delay = 0;
        }
    }

    let mut below = read(store, x, y + 1)?;
    if !below.blocks()
        && (below.liquid == 0 || below.liquid_type == center.liquid_type)
        && below.liquid < 255
    {
        let amount = (255 - below.liquid).min(center.liquid);
        let preserve_source = amount == 1 && center.liquid == 255;
        if !preserve_source {
            center.liquid -= amount;
        }
        below.liquid += amount;
        below.liquid_type = center.liquid_type;
        // C# calls AddWater after writing the new amount, then sets skipLiquid.  Preserve that
        // order because AddWater rejects an empty target and clears skipLiquid when accepted.
        write(store, x, y + 1, below)?;
        add(store, commands, x, y + 1)?;
        below = read(store, x, y + 1)?;
        below.skip_liquid = true;
        center.skip_liquid = true;
        if state.quick_settle && center.liquid > 250 {
            center.liquid = 255;
        } else if !preserve_source {
            add(store, commands, x - 1, y)?;
            add(store, commands, x + 1, y)?;
        }
        write(store, x, y + 1, below)?;
    }

    if center.liquid > 0 {
        spread_horizontal(store, &mut center, x, y, commands)?;
    }
    if center.liquid != old_liquid {
        if center.liquid == 254 && old_liquid == 255 {
            if state.quick_settle {
                center.liquid = 255;
            }
            entry.kill += 1;
        } else {
            add(store, commands, x, y - 1)?;
            entry.kill = 0;
        }
    } else {
        entry.kill += 1;
    }
    write(store, x, y, center)
}

fn compatible(tile: Tile, liquid_type: u8) -> bool {
    !tile.blocks() && (tile.liquid == 0 || tile.liquid_type == liquid_type)
}

fn spread_horizontal<S: TileStore>(
    store: &mut S,
    center: &mut Tile,
    x: i32,
    y: i32,
    commands: &mut Vec<Command>,
) -> Result<(), StepError> {
    let left = read(store, x - 1, y)?;
    let right = read(store, x + 1, y)?;
    let can_left = compatible(left, center.liquid_type);
    let can_right = compatible(right, center.liquid_type);
    let adjustment = if center.liquid < 3 { -1 } else { 0 };
    let mut offsets = Vec::new();
    if can_left {
        offsets.push(-1);
    }
    if can_right {
        offsets.push(1);
    }
    if offsets.is_empty() {
        return Ok(());
    }

    // Terraria widens a level pool only when the next tile already contains compatible liquid.
    if can_left && can_right && center.liquid <= 250 {
        let l2 = read(store, x - 2, y)?;
        let r2 = read(store, x + 2, y)?;
        if compatible(l2, center.liquid_type) && l2.liquid != 0 {
            offsets.push(-2);
        }
        if compatible(r2, center.liquid_type) && r2.liquid != 0 {
            offsets.push(2);
        }
        if offsets.contains(&-2) && offsets.contains(&2) {
            let l3 = read(store, x - 3, y)?;
            let r3 = read(store, x + 3, y)?;
            if compatible(l3, center.liquid_type)
                && l3.liquid != 0
                && compatible(r3, center.liquid_type)
                && r3.liquid != 0
            {
                offsets.push(-3);
                offsets.push(3);
            }
        }
    }
    let center_before_level = center.liquid;
    let total = offsets
        .iter()
        .try_fold(center.liquid as i32 + adjustment, |sum, dx| {
            read(store, x + dx, y).map(|t| sum + t.liquid as i32)
        })?;
    let level = rounded_average(total, offsets.len() as i32 + 1);
    let group_size = offsets.len();
    let mut unchanged = 0usize;
    for &dx in &offsets {
        let mut tile = read(store, x + dx, y)?;
        let old = tile.liquid;
        tile.liquid_type = center.liquid_type;
        if old == level {
            unchanged += 1;
        }
        if old != level {
            tile.liquid = level;
        }
        // Every C# branch writes the neighbor before calling AddWater for it.
        write(store, x + dx, y, tile)?;
        match group_size {
            1 => {
                if center_before_level != level {
                    add(store, commands, x + dx, y)?;
                }
            }
            2 => {
                if old != level {
                    add(store, commands, x + dx, y)?;
                }
            }
            3 => {
                if old != level || center_before_level != level {
                    add(store, commands, x + dx, y)?;
                }
            }
            _ => {
                if old != level {
                    add(store, commands, x + dx, y)?;
                }
            }
        }
    }
    // The wide C# branches first visit every changed neighbor, then make a second pass
    // when the center differs.  Keep those two batches separate; interleaving them changes
    // which cells win the bounded active queue.
    if group_size >= 4 && center_before_level != level {
        for &dx in &offsets {
            add(store, commands, x + dx, y)?;
        }
    }
    let above_has_liquid = read(store, x, y - 1)?.liquid > 0;
    if group_size < 4 || unchanged != group_size || !above_has_liquid {
        center.liquid = level;
    }
    if group_size == 2 && level == 254 {
        commands.push(Command::RandomRoundUp30(x, y));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Grid {
        w: i32,
        h: i32,
        tiles: Vec<Tile>,
    }
    impl Grid {
        fn new(w: i32, h: i32) -> Self {
            Self {
                w,
                h,
                tiles: vec![Tile::default(); (w * h) as usize],
            }
        }
    }
    impl TileStore for Grid {
        fn tile(&self, x: i32, y: i32) -> Option<Tile> {
            if x < 0 || y < 0 || x >= self.w || y >= self.h {
                None
            } else {
                Some(self.tiles[(y * self.w + x) as usize])
            }
        }
        fn set_tile(&mut self, x: i32, y: i32, tile: Tile) -> bool {
            if x < 0 || y < 0 || x >= self.w || y >= self.h {
                false
            } else {
                self.tiles[(y * self.w + x) as usize] = tile;
                true
            }
        }
    }

    #[test]
    fn falls_and_preserves_type() {
        let mut g = Grid::new(9, 5);
        g.tiles[2 * 9 + 4] = Tile {
            liquid: 200,
            liquid_type: 3,
            ..Tile::default()
        };
        let mut e = Entry {
            x: 4,
            y: 2,
            ..Entry::default()
        };
        let mut c = vec![];
        update_entry(
            &mut g,
            &mut e,
            State {
                quick_fall: true,
                ..State::default()
            },
            &mut c,
        )
        .unwrap();
        assert_eq!(g.tile(4, 3).unwrap().liquid, 200);
        assert_eq!(g.tile(4, 3).unwrap().liquid_type, 3);
    }

    #[test]
    fn lava_and_honey_delay() {
        for (kind, limit) in [(1, 5), (2, 10)] {
            let mut g = Grid::new(9, 5);
            g.tiles[2 * 9 + 4] = Tile {
                liquid: 100,
                liquid_type: kind,
                ..Tile::default()
            };
            let mut e = Entry {
                x: 4,
                y: 2,
                ..Entry::default()
            };
            for n in 1..=limit {
                update_entry(&mut g, &mut e, State::default(), &mut vec![]).unwrap();
                assert_eq!(e.delay, n);
            }
        }
    }

    #[test]
    fn refuses_short_region_without_mutation() {
        let mut g = Grid::new(5, 3);
        g.tiles[1 * 5 + 2].liquid = 100;
        let before = g.tiles.clone();
        let mut e = Entry {
            x: 2,
            y: 1,
            ..Entry::default()
        };
        assert!(matches!(
            update_entry(&mut g, &mut e, State::default(), &mut vec![]),
            Err(StepError::NeedRegion { .. })
        ));
        assert_eq!(g.tiles, before);
    }

    #[test]
    fn accepted_fall_enqueue_preserves_checking_and_skip_flags() {
        let mut g = Grid::new(9, 7);
        g.tiles[(3 * 9 + 4) as usize] = Tile {
            liquid: 200,
            ..Tile::default()
        };
        let mut entry = Entry {
            x: 4,
            y: 3,
            ..Entry::default()
        };
        let mut commands = Vec::new();
        update_entry(&mut g, &mut entry, State::default(), &mut commands).unwrap();
        let below = g.tile(4, 4).unwrap();
        assert!(below.checking_liquid);
        assert!(below.skip_liquid);
        assert_eq!(commands, vec![Command::AddWater(4, 4)]);
    }

    #[test]
    fn three_cell_254_average_defers_the_game_owned_random_draw() {
        let mut g = Grid::new(9, 7);
        g.tiles[(3 * 9 + 4) as usize] = Tile {
            liquid: 255,
            ..Tile::default()
        };
        g.tiles[(3 * 9 + 3) as usize] = Tile {
            liquid: 254,
            ..Tile::default()
        };
        g.tiles[(3 * 9 + 5) as usize] = Tile {
            liquid: 254,
            ..Tile::default()
        };
        g.tiles[(4 * 9 + 4) as usize] = Tile {
            active: true,
            solid: true,
            ..Tile::default()
        };
        let mut entry = Entry {
            x: 4,
            y: 3,
            ..Entry::default()
        };
        let mut commands = Vec::new();
        update_entry(&mut g, &mut entry, State::default(), &mut commands).unwrap();
        assert!(commands.contains(&Command::RandomRoundUp30(4, 3)));
    }
}
