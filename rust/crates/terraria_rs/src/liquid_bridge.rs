use crate::liquid::{self, Command, Entry, State, Tile, TileStore};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::slice;

pub const OK: i32 = 0;
pub const NEED_REGION: i32 = 1;
pub const OUTPUT_FULL: i32 = 2;
pub const BAD_ARGUMENT: i32 = -2;
pub const PANICKED: i32 = i32::MIN;

#[repr(C, packed)]
#[derive(Clone, Copy, Default)]
pub struct TrsLiquidTile {
    pub liquid: u8,
    pub liquid_type: u8,
    pub flags: u8,
    pub reserved: u8,
}

#[repr(C, packed)]
#[derive(Clone, Copy, Default)]
pub struct TrsLiquidEntry {
    pub x: i32,
    pub y: i32,
    pub kill: i32,
    pub delay: i32,
}

#[repr(C, packed)]
#[derive(Clone, Copy, Default)]
pub struct TrsLiquidState {
    pub underworld_layer: i32,
    pub quick_fall: u8,
    pub quick_settle: u8,
    pub reserved: [u8; 2],
}

#[repr(C, packed)]
#[derive(Clone, Copy, Default)]
pub struct TrsLiquidCommand {
    pub kind: u8,
    pub liquid_type: u8,
    pub reserved: [u8; 2],
    pub x: i32,
    pub y: i32,
}

struct Region<'a> {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    tiles: &'a mut [TrsLiquidTile],
}
impl TileStore for Region<'_> {
    fn tile(&self, x: i32, y: i32) -> Option<Tile> {
        let i = self.index(x, y)?;
        let t = self.tiles[i];
        Some(Tile {
            liquid: t.liquid,
            liquid_type: t.liquid_type,
            active: t.flags & 1 != 0,
            solid: t.flags & 2 != 0,
            solid_top: t.flags & 4 != 0,
            skip_liquid: t.flags & 8 != 0,
            checking_liquid: t.flags & 16 != 0,
        })
    }
    fn set_tile(&mut self, x: i32, y: i32, t: Tile) -> bool {
        let Some(i) = self.index(x, y) else {
            return false;
        };
        self.tiles[i] = TrsLiquidTile {
            liquid: t.liquid,
            liquid_type: t.liquid_type,
            flags: (t.active as u8)
                | ((t.solid as u8) << 1)
                | ((t.solid_top as u8) << 2)
                | ((t.skip_liquid as u8) << 3)
                | ((t.checking_liquid as u8) << 4),
            reserved: 0,
        };
        true
    }
}
impl Region<'_> {
    fn index(&self, x: i32, y: i32) -> Option<usize> {
        if x < self.x || y < self.y || x >= self.x + self.w || y >= self.y + self.h {
            return None;
        }
        Some(((y - self.y) * self.w + x - self.x) as usize)
    }
}

#[no_mangle]
pub extern "C" fn trs_liquid_update_entry(
    tiles: *mut TrsLiquidTile,
    tile_count: i32,
    region_x: i32,
    region_y: i32,
    width: i32,
    height: i32,
    entry: *mut TrsLiquidEntry,
    state: *const TrsLiquidState,
    commands: *mut TrsLiquidCommand,
    command_capacity: i32,
    out_command_count: *mut i32,
) -> i32 {
    if crate::ffi_slice::is_bad(tiles, tile_count as i32) { return BAD_ARGUMENT; }
    if crate::ffi_slice::is_bad(commands, command_capacity as i32) { return BAD_ARGUMENT; }
    if tiles.is_null()
        || entry.is_null()
        || state.is_null()
        || out_command_count.is_null()
        || tile_count < 0
        || width <= 0
        || height <= 0
        || tile_count != width.saturating_mul(height)
        || command_capacity < 0
        || (command_capacity > 0 && commands.is_null())
    {
        return BAD_ARGUMENT;
    }
    catch_unwind(AssertUnwindSafe(|| unsafe {
        let input_tiles = crate::ffi_slice::slice(tiles, tile_count as usize);
        let mut working_tiles = input_tiles.to_vec();
        let mut region = Region {
            x: region_x,
            y: region_y,
            w: width,
            h: height,
            tiles: &mut working_tiles,
        };
        let input = *entry;
        let s = *state;
        let mut e = Entry {
            x: input.x,
            y: input.y,
            kill: input.kill,
            delay: input.delay,
        };
        let mut emitted = Vec::new();
        match liquid::update_entry(
            &mut region,
            &mut e,
            State {
                underworld_layer: s.underworld_layer,
                quick_fall: s.quick_fall != 0,
                quick_settle: s.quick_settle != 0,
            },
            &mut emitted,
        ) {
            Err(liquid::StepError::NeedRegion { .. }) => return NEED_REGION,
            Ok(()) => {}
        }
        *out_command_count = emitted.len() as i32;
        if emitted.len() > command_capacity as usize {
            return OUTPUT_FULL;
        }
        if command_capacity > 0 {
            let output = crate::ffi_slice::slice_mut(commands, command_capacity as usize);
            for (dst, src) in output.iter_mut().zip(emitted) {
                *dst = match src {
                    Command::AddWater(x, y) => TrsLiquidCommand {
                        kind: 1,
                        x,
                        y,
                        ..Default::default()
                    },
                    Command::CheckInteraction(x, y, liquid_type) => TrsLiquidCommand {
                        kind: 2,
                        liquid_type,
                        x,
                        y,
                        ..Default::default()
                    },
                    Command::RandomRoundUp30(x, y) => TrsLiquidCommand {
                        kind: 3,
                        x,
                        y,
                        ..Default::default()
                    },
                };
            }
        }
        crate::ffi_slice::slice_mut(tiles, tile_count as usize).copy_from_slice(&working_tiles);
        *entry = TrsLiquidEntry {
            x: e.x,
            y: e.y,
            kill: e.kill,
            delay: e.delay,
        };
        OK
    }))
    .unwrap_or(PANICKED)
}

/// Native decision core for `Liquid.DelWater`. Tiles are ordered left, right, below, center,
/// above. Kind 1 commands enqueue a cell; kind 2 requests the center's liquid interaction.
#[no_mangle]
pub extern "C" fn trs_liquid_delete_entry(
    tiles: *mut TrsLiquidTile,
    tile_count: i32,
    entry: *mut TrsLiquidEntry,
    stuck: i32,
    commands: *mut TrsLiquidCommand,
    command_capacity: i32,
    out_command_count: *mut i32,
    out_keep: *mut i32,
) -> i32 {
    if crate::ffi_slice::is_bad(tiles, 5 as i32) { return BAD_ARGUMENT; }
    if crate::ffi_slice::is_bad(commands, command_capacity as i32) { return BAD_ARGUMENT; }
    if tiles.is_null()
        || tile_count != 5
        || entry.is_null()
        || !(0..=1).contains(&stuck)
        || command_capacity < 0
        || (command_capacity > 0 && commands.is_null())
        || out_command_count.is_null()
        || out_keep.is_null()
    {
        return BAD_ARGUMENT;
    }
    catch_unwind(AssertUnwindSafe(|| unsafe {
        let input = crate::ffi_slice::slice(tiles, 5);
        let mut t = input.to_vec();
        let e = *entry;
        let open =
            |tile: TrsLiquidTile| tile.flags & 1 == 0 || tile.flags & 2 == 0 || tile.flags & 4 != 0;
        let mut emitted = Vec::new();
        let mut keep = false;
        if t[3].liquid < 2 {
            t[3].liquid = 0;
            if t[0].liquid < 2 {
                t[0].liquid = 0;
            } else {
                emitted.push((e.x - 1, e.y));
            }
            if t[1].liquid < 2 {
                t[1].liquid = 0;
            } else {
                emitted.push((e.x + 1, e.y));
            }
        } else if t[3].liquid < 20 {
            if (t[0].liquid < t[3].liquid && open(t[0]))
                || (t[1].liquid < t[3].liquid && open(t[1]))
                || (t[2].liquid < 255 && open(t[2]))
            {
                t[3].liquid = 0;
            }
        } else if t[2].liquid < 255 && open(t[2]) && stuck == 0 && open(t[3]) {
            keep = true;
        }
        if !keep {
            if t[3].liquid < 250 && t[4].liquid > 0 {
                emitted.push((e.x, e.y - 1));
            }
            if t[3].liquid == 0 {
                t[3].liquid_type = 0;
            } else {
                if t[1].liquid > 0 && t[1].liquid < 250 && open(t[1]) && t[3].liquid != t[1].liquid
                {
                    emitted.push((e.x + 1, e.y));
                }
                if t[0].liquid > 0 && t[0].liquid < 250 && open(t[0]) && t[3].liquid != t[0].liquid
                {
                    emitted.push((e.x - 1, e.y));
                }
            }
        }
        let interaction = if !keep && t[3].liquid != 0 && (1..=3).contains(&t[3].liquid_type) {
            Some(t[3].liquid_type)
        } else {
            None
        };
        let count = emitted.len() + usize::from(interaction.is_some());
        *out_command_count = count as i32;
        *out_keep = i32::from(keep);
        if count > command_capacity as usize {
            return OUTPUT_FULL;
        }
        if command_capacity > 0 {
            let out = crate::ffi_slice::slice_mut(commands, command_capacity as usize);
            let mut at = 0;
            for (x, y) in emitted {
                out[at] = TrsLiquidCommand {
                    kind: 1,
                    x,
                    y,
                    ..Default::default()
                };
                at += 1;
            }
            if let Some(kind) = interaction {
                out[at] = TrsLiquidCommand {
                    kind: 2,
                    liquid_type: kind,
                    x: e.x,
                    y: e.y,
                    ..Default::default()
                };
            }
        }
        if keep {
            (*entry).kill = 0;
        }
        crate::ffi_slice::slice_mut(tiles, 5).copy_from_slice(&t);
        OK
    }))
    .unwrap_or(PANICKED)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn abi_detects_missing_border() {
        let mut tiles = vec![TrsLiquidTile::default(); 15];
        tiles[7].liquid = 10;
        let mut e = TrsLiquidEntry {
            x: 2,
            y: 1,
            ..Default::default()
        };
        let s = TrsLiquidState::default();
        let mut count = 0;
        assert_eq!(
            trs_liquid_update_entry(
                tiles.as_mut_ptr(),
                15,
                0,
                0,
                5,
                3,
                &mut e,
                &s,
                std::ptr::null_mut(),
                0,
                &mut count
            ),
            NEED_REGION
        );
    }

    #[test]
    fn delete_entry_covers_keep_and_remove_thresholds() {
        let mut tiles = [TrsLiquidTile::default(); 5];
        for tile in &mut tiles {
            tile.flags = 0;
        }
        tiles[3].liquid = 30;
        tiles[2].liquid = 0;
        let mut entry = TrsLiquidEntry {
            x: 10,
            y: 20,
            kill: 8,
            delay: 0,
        };
        let mut commands = [TrsLiquidCommand::default(); 8];
        let mut count = 0;
        let mut keep = 0;
        assert_eq!(
            trs_liquid_delete_entry(
                tiles.as_mut_ptr(),
                5,
                &mut entry,
                0,
                commands.as_mut_ptr(),
                8,
                &mut count,
                &mut keep
            ),
            OK
        );
        assert_eq!(keep, 1);
        let kill = entry.kill;
        assert_eq!(kill, 0);

        tiles[3].liquid = 1;
        entry.kill = 8;
        assert_eq!(
            trs_liquid_delete_entry(
                tiles.as_mut_ptr(),
                5,
                &mut entry,
                0,
                commands.as_mut_ptr(),
                8,
                &mut count,
                &mut keep
            ),
            OK
        );
        assert_eq!(keep, 0);
        assert_eq!(tiles[3].liquid, 0);
    }
}
