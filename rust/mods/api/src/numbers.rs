//! The numbers a mod and the game call things by. Both sides read this file. New ones go to the end of their list: a built mod keeps the old ones.

macro_rules! numbered {
    ($($n:ident)*) => { numbered!(@ 0; $($n)*); };
    (@ $v:expr; $n:ident $($r:ident)*) => { pub const $n: i32 = $v; numbered!(@ $v + 1; $($r)*); };
    (@ $v:expr;) => {};
}

/// Which of the game's lists a slot is in.
pub mod what {
    numbered! { PROJECTILE NPC PLAYER WORLD DUST }
}

/// What a name is the name of.
pub mod names {
    numbered! { ITEM PROJECTILE NPC BUFF SOUND TILE WALL CLASS PREFIX SET MOUNT MUSIC }
}

pub mod projectile {
    numbered! {
        X Y SPEED_X SPEED_Y WIDTH HEIGHT ACTIVE KIND DIRECTION
        OWNER DAMAGE KNOCK_BACK ROTATION SCALE ALPHA TIME_LEFT PENETRATE LIGHT TILE_COLLIDE FRAME FRAME_COUNTER AI0 AI1 AI2 LOCAL0 LOCAL1 LOCAL2
        SPRITE_DIRECTION EXTRA_UPDATES NET_UPDATE FRIENDLY HOSTILE HIDE
    }
}

pub mod npc {
    numbered! {
        X Y SPEED_X SPEED_Y WIDTH HEIGHT ACTIVE KIND DIRECTION
        TARGET LIFE LIFE_MAX DAMAGE DEFENSE ROTATION SCALE ALPHA KNOCK_BACK_RESIST LIFE_REGEN AI0 AI1 AI2 AI3 LOCAL0 LOCAL1 LOCAL2 LOCAL3
        SPRITE_DIRECTION FRIENDLY TOWN BOSS NO_GRAVITY NO_TILE_COLLIDE NET_UPDATE
    }
}

pub mod dust {
    numbered! {
        X Y SPEED_X SPEED_Y WIDTH HEIGHT ACTIVE KIND DIRECTION
        ROTATION SCALE ALPHA NO_GRAVITY NO_LIGHT FADE_IN
    }
}

/// Only to be read.
pub mod world {
    numbered! { DAY TIME HARD_MODE BLOOD_MOON ECLIPSE RAIN EXPERT MASTER MOON_PHASE WIDTH HEIGHT SURFACE ROCK SIDE ME }
    /// What `SIDE` says: alone, at the computer of one who has joined, at the server (whose world it is).
    pub const ALONE: i32 = 0;
    pub const JOINED: i32 = 1;
    pub const SERVER: i32 = 2;
}

pub mod player {
    numbered! {
        X Y SPEED_X SPEED_Y WIDTH HEIGHT ACTIVE KIND DIRECTION
        LIFE LIFE_MAX MANA MANA_MAX DEAD DEFENSE LIFE_REGEN MOVE_SPEED MELEE_SPEED MELEE_DAMAGE RANGED_DAMAGE MAGIC_DAMAGE MINION_DAMAGE
        CURSOR_X CURSOR_Y ITEM_TIME ITEM_ANIMATION ITEM_ROTATION GRAVITY USING CHANNEL ALT_USE JUMP_SPEED RUN_SPEED NO_FALL_DAMAGE WING_TIME
        MELEE_CRIT RANGED_CRIT MAGIC_CRIT MANA_COST MINIONS MINIONS_MAX ARMOR_PENETRATION ENDURANCE THORNS LIFE_REGEN_TIME
    }
}

/// Where something is drawn: `BEHIND` (the tiles) and `WORLD` are places in the world, in pixels as everything there; the others count from a corner of
/// the window, or from its middle, in the size of vanilla's interface.
pub mod place {
    numbered! { BEHIND WORLD TOP_LEFT TOP_RIGHT BOTTOM_LEFT BOTTOM_RIGHT CENTRE }
}
