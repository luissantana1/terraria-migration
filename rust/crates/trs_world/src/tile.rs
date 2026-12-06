//! `Terraria.Tile`: the same nine fields and the same bit layout (`Tile.cs`), so the ported framing reads and writes
//! tiles exactly as vanilla does. Accessor names follow vanilla's, in snake case.
//!
//! `s_header`: paint (0x1F), active (0x20), inactive (0x40), wires 1-3 (0x80, 0x100, 0x200), half brick (0x400),
//! actuator (0x800), slope (0x7000), fullbright wall (0x8000). `b_header`: wall paint (0x1F), liquid type (0x60),
//! wire 4 (0x80). `b_header2`: wall frame X / 36 (0x0F), frame number (0x30), wall frame number (0xC0). `b_header3`:
//! wall frame Y / 36 (0x07), checking liquid (0x08), skip liquid (0x10), invisible block (0x20), invisible wall (0x40),
//! fullbright block (0x80).

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tile {
    pub tile_type: u16,
    pub wall: u16,
    pub liquid: u8,
    pub s_header: u16,
    pub b_header: u8,
    pub b_header2: u8,
    pub b_header3: u8,
    pub frame_x: i16,
    pub frame_y: i16,
}

pub const LIQUID_WATER: u8 = 0;
pub const LIQUID_LAVA: u8 = 1;
pub const LIQUID_HONEY: u8 = 2;
pub const LIQUID_SHIMMER: u8 = 3;

macro_rules! flag {
    ($get:ident, $set:ident, $field:ident, $mask:expr) => {
        pub fn $get(&self) -> bool {
            self.$field & $mask == $mask
        }
        pub fn $set(&mut self, on: bool) {
            if on {
                self.$field |= $mask;
            } else {
                self.$field &= !$mask;
            }
        }
    };
}

impl Tile {
    flag!(active, set_active, s_header, 0x20);
    flag!(in_active, set_in_active, s_header, 0x40);
    flag!(wire, set_wire, s_header, 0x80);
    flag!(wire2, set_wire2, s_header, 0x100);
    flag!(wire3, set_wire3, s_header, 0x200);
    flag!(half_brick, set_half_brick, s_header, 0x400);
    flag!(actuator, set_actuator, s_header, 0x800);
    flag!(fullbright_wall, set_fullbright_wall, s_header, 0x8000);
    flag!(wire4, set_wire4, b_header, 0x80);
    flag!(checking_liquid, set_checking_liquid, b_header3, 0x08);
    flag!(skip_liquid, set_skip_liquid, b_header3, 0x10);
    flag!(invisible_block, set_invisible_block, b_header3, 0x20);
    flag!(invisible_wall, set_invisible_wall, b_header3, 0x40);
    flag!(fullbright_block, set_fullbright_block, b_header3, 0x80);

    /// `nactive()`: active and not actuated off.
    pub fn nactive(&self) -> bool {
        self.s_header & 0x60 == 0x20
    }

    pub fn color(&self) -> u8 {
        (self.s_header & 0x1F) as u8
    }

    pub fn set_color(&mut self, c: u8) {
        self.s_header = (self.s_header & 0xFFE0) | (c as u16 & 0x1F);
    }

    pub fn wall_color(&self) -> u8 {
        self.b_header & 0x1F
    }

    pub fn set_wall_color(&mut self, c: u8) {
        self.b_header = (self.b_header & 0xE0) | (c & 0x1F);
    }

    pub fn slope(&self) -> u8 {
        ((self.s_header & 0x7000) >> 12) as u8
    }

    pub fn set_slope(&mut self, s: u8) {
        self.s_header = (self.s_header & 0x8FFF) | (((s & 7) as u16) << 12);
    }

    /// 0 solid, 1 half brick, 2-5 the four slopes (`blockType()`).
    pub fn block_type(&self) -> i32 {
        if self.half_brick() {
            return 1;
        }
        let s = self.slope() as i32;
        if s > 0 {
            s + 1
        } else {
            0
        }
    }

    pub fn top_slope(&self) -> bool {
        matches!(self.slope(), 1 | 2)
    }

    pub fn bottom_slope(&self) -> bool {
        matches!(self.slope(), 3 | 4)
    }

    pub fn left_slope(&self) -> bool {
        matches!(self.slope(), 2 | 4)
    }

    pub fn right_slope(&self) -> bool {
        matches!(self.slope(), 1 | 3)
    }

    pub fn has_same_slope(&self, other: &Tile) -> bool {
        self.s_header & 0x7400 == other.s_header & 0x7400
    }

    pub fn liquid_type(&self) -> u8 {
        (self.b_header & 0x60) >> 5
    }

    /// Sets the liquid type; 0 clears it (`liquidType(int)` sets lava, honey or shimmer through their setters, which
    /// all write the same two bits).
    pub fn set_liquid_type(&mut self, t: u8) {
        self.b_header = (self.b_header & 0x9F) | ((t & 3) << 5);
    }

    pub fn lava(&self) -> bool {
        self.liquid_type() == LIQUID_LAVA
    }

    pub fn honey(&self) -> bool {
        self.liquid_type() == LIQUID_HONEY
    }

    pub fn shimmer(&self) -> bool {
        self.liquid_type() == LIQUID_SHIMMER
    }

    pub fn wall_frame_x(&self) -> i32 {
        (self.b_header2 & 0x0F) as i32 * 36
    }

    pub fn set_wall_frame_x(&mut self, v: i32) {
        self.b_header2 = (self.b_header2 & 0xF0) | ((v / 36) as u8 & 0x0F);
    }

    pub fn wall_frame_y(&self) -> i32 {
        (self.b_header3 & 0x07) as i32 * 36
    }

    pub fn set_wall_frame_y(&mut self, v: i32) {
        self.b_header3 = (self.b_header3 & 0xF8) | ((v / 36) as u8 & 0x07);
    }

    pub fn frame_number(&self) -> u8 {
        (self.b_header2 & 0x30) >> 4
    }

    pub fn set_frame_number(&mut self, n: u8) {
        self.b_header2 = (self.b_header2 & 0xCF) | ((n & 3) << 4);
    }

    pub fn wall_frame_number(&self) -> u8 {
        (self.b_header2 & 0xC0) >> 6
    }

    pub fn set_wall_frame_number(&mut self, n: u8) {
        self.b_header2 = (self.b_header2 & 0x3F) | ((n & 3) << 6);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_match_vanilla() {
        let mut t = Tile::default();
        t.set_active(true);
        t.set_color(30);
        t.set_slope(3);
        t.set_half_brick(true);
        assert_eq!(t.s_header, 0x20 | 30 | (3 << 12) | 0x400);
        assert!(t.active() && t.nactive() && t.half_brick());
        assert_eq!((t.color(), t.slope(), t.block_type()), (30, 3, 1));
        t.set_half_brick(false);
        assert_eq!(t.block_type(), 4);
        assert!(t.bottom_slope() && t.right_slope() && !t.top_slope() && !t.left_slope());
        t.set_in_active(true);
        assert!(!t.nactive());

        t.set_liquid_type(LIQUID_HONEY);
        t.set_wall_color(5);
        t.set_wire4(true);
        assert_eq!(t.b_header, 0x40 | 5 | 0x80);
        assert!(t.honey() && !t.lava());
        t.set_liquid_type(0);
        assert_eq!(t.liquid_type(), 0);

        t.set_wall_frame_x(36 * 11);
        t.set_frame_number(2);
        t.set_wall_frame_number(3);
        assert_eq!(t.b_header2, 11 | (2 << 4) | (3 << 6));
        assert_eq!((t.wall_frame_x(), t.frame_number(), t.wall_frame_number()), (396, 2, 3));
        t.set_wall_frame_y(36 * 5);
        t.set_invisible_wall(true);
        assert_eq!(t.b_header3, 5 | 0x40);
        assert_eq!(t.wall_frame_y(), 180);
    }
}
