//! The numbers a mod and the game call things by. Both sides read this file. New ones go to the end of their list: a built mod keeps the old ones.

macro_rules! numbered {
    ($($n:ident)*) => { numbered!(@ 0; $($n)*); };
    (@ $v:expr; $n:ident $($r:ident)*) => { pub const $n: i32 = $v; numbered!(@ $v + 1; $($r)*); };
    (@ $v:expr;) => {};
}

/// Which of the game's lists a slot is in.
pub mod what {
    numbered! { PROJECTILE NPC PLAYER WORLD DUST ITEM TILE }
}

/// What a name is the name of.
pub mod names {
    numbered! { ITEM PROJECTILE NPC BUFF SOUND TILE WALL CLASS PREFIX SET MOUNT MUSIC PLAYER TOWNSPERSON }
}

pub mod projectile {
    numbered! {
        X Y SPEED_X SPEED_Y WIDTH HEIGHT ACTIVE KIND DIRECTION
        OWNER DAMAGE KNOCK_BACK ROTATION SCALE ALPHA TIME_LEFT PENETRATE LIGHT TILE_COLLIDE FRAME FRAME_COUNTER AI0 AI1 AI2 LOCAL0 LOCAL1 LOCAL2
        SPRITE_DIRECTION EXTRA_UPDATES NET_UPDATE FRIENDLY HOSTILE HIDE
    }
    include!("fields/projectile.rs");
}

pub mod npc {
    numbered! {
        X Y SPEED_X SPEED_Y WIDTH HEIGHT ACTIVE KIND DIRECTION
        TARGET LIFE LIFE_MAX DAMAGE DEFENSE ROTATION SCALE ALPHA KNOCK_BACK_RESIST LIFE_REGEN AI0 AI1 AI2 AI3 LOCAL0 LOCAL1 LOCAL2 LOCAL3
        SPRITE_DIRECTION FRIENDLY TOWN BOSS NO_GRAVITY NO_TILE_COLLIDE NET_UPDATE CHASED
    }
    // `CHASED`, only to be read: what `NPC.CanBeChasedBy` says. 2: yes, 1: only if it may be one that takes no damage now, 0: no.
    include!("fields/npc.rs");
}

pub mod dust {
    numbered! {
        X Y SPEED_X SPEED_Y WIDTH HEIGHT ACTIVE KIND DIRECTION
        ROTATION SCALE ALPHA NO_GRAVITY NO_LIGHT FADE_IN
    }
    include!("fields/dust.rs");
}

/// Only to be read.
pub mod world {
    numbered! { DAY TIME HARD_MODE BLOOD_MOON ECLIPSE RAIN EXPERT MASTER MOON_PHASE WIDTH HEIGHT SURFACE ROCK SIDE ME
        TICKS SCREEN_WIDTH SCREEN_HEIGHT SCREEN_X SCREEN_Y COPPER IRON SILVER GOLD CRIMSON PARTY WINDY }
    /// What `SIDE` says: alone, at the computer of one who has joined, at the server (whose world it is).
    pub const ALONE: i32 = 0;
    pub const JOINED: i32 = 1;
    pub const SERVER: i32 = 2;
    // The window of the one who plays here: its size and the pointer in its own points, the scale of the interface, and what is held down.
    pub const VIEW_WIDTH: i32 = 100_000;
    pub const VIEW_HEIGHT: i32 = 100_001;
    pub const VIEW_SCALE: i32 = 100_002;
    pub const POINTER_X: i32 = 100_003;
    pub const POINTER_Y: i32 = 100_004;
    pub const POINTER_LEFT: i32 = 100_005;
    pub const POINTER_RIGHT: i32 = 100_006;
    pub const SHIFT: i32 = 100_007;
    /// The mouse's wheel since the last tick, over what the mod has drawn: 120 a notch, up is positive.
    pub const WHEEL: i32 = 100_008;
    pub const ALT: i32 = 100_009;
    pub const CONTROL: i32 = 100_010;
    pub const POINTER_MIDDLE: i32 = 100_011;
    include!("fields/world.rs");
}

pub mod player {
    numbered! {
        X Y SPEED_X SPEED_Y WIDTH HEIGHT ACTIVE KIND DIRECTION
        LIFE LIFE_MAX MANA MANA_MAX DEAD DEFENSE LIFE_REGEN MOVE_SPEED MELEE_SPEED MELEE_DAMAGE RANGED_DAMAGE MAGIC_DAMAGE MINION_DAMAGE
        CURSOR_X CURSOR_Y ITEM_TIME ITEM_ANIMATION ITEM_ROTATION GRAVITY USING CHANNEL ALT_USE JUMP_SPEED RUN_SPEED NO_FALL_DAMAGE WING_TIME
        MELEE_CRIT RANGED_CRIT MAGIC_CRIT MANA_COST MINIONS MINIONS_MAX ARMOR_PENETRATION ENDURANCE THORNS LIFE_REGEN_TIME
        HELD USING_TILE MOUSE_RIGHT MOUSE_RIGHT_FRESH MOUSE_LEFT MOUSE_LEFT_FRESH MOUNTED TILE_X TILE_Y RESPAWN PICK_SPEED
        // What he rides, and what things cost him where he talks (0.9: a tenth less).
        MOUNT MOUNT_FRAME MOUNT_FRAME_TIME MOUNT_MORE_FRAME MOUNT_MORE_TIME MOUNT_COOLDOWN MOUNT_CHARGE MOUNT_FLY_TIME MOUNT_FATIGUE MOUNT_AIMS MOUNT_SPEED PRICES
    }
    include!("fields/player.rs");
}

/// An item: in the world by its slot there (0 to 399), a player's by `1000 + 100 * player + place`: 0 to 58 what he carries, 60 to 79 what he wears.
pub mod item {
    numbered! {
        X Y SPEED_X SPEED_Y WIDTH HEIGHT ACTIVE KIND DIRECTION
        STACK STACK_MOST PICK AXE HAMMER DAMAGE DEFENSE CRIT KNOCK_BACK USE_TIME USE_ANIMATION USE_STYLE SHOOT SHOOT_SPEED RARE VALUE BUFF BUFF_TIME FISHING
        TILE WALL ACCESSORY CONSUMABLE HEAL_LIFE HEAL_MANA MANA PREFIX FAVORITE AMMO USE_AMMO AUTO_USE HEAD BODY LEGS MELEE RANGED MAGIC SUMMON SCALE SHOE WING
    }
}

/// A tile, by `x * 65536 + y`. `KIND` is its number also where `HAS` says that no tile is there.
pub mod tile {
    numbered! { HAS KIND WALL SLOPE HALF FRAME_X FRAME_Y ACTUATED ACTUATOR COLOR LIQUID LIQUID_KIND RED_WIRE BLUE_WIRE GREEN_WIRE YELLOW_WIRE }
}

/// Where something is drawn: `BEHIND` (the tiles) and `WORLD` are places in the world, in pixels as everything there; the others count from a corner of
/// the window, or from its middle, in the size of vanilla's interface.
pub mod place {
    numbered! { BEHIND WORLD TOP_LEFT TOP_RIGHT BOTTOM_LEFT BOTTOM_RIGHT CENTRE UNDER_NPCS OVER_NPCS UNDER_PROJECTILES OVER_PROJECTILES }
}

// Lists: for `Projectile::in_list` and its like.
pub mod projectile_list {
    include!("fields/projectile_list.rs");
}
pub mod npc_list {
    include!("fields/npc_list.rs");
}
pub mod player_list {
    include!("fields/player_list.rs");
}
/// `world_part`: what `Main` has a list of, mostly by the numbers of kinds.
pub mod world_list {
    include!("fields/world_list.rs");
}

/// What `act` does, in vanilla's words, with the one it is about and up to seven numbers. A place comes back as two numbers in one (`acted_at`).
/// For `build` (as `building` beside it): what is done at the place, and what `kind`, `a` and `b` say.
/// `PUT` a tile, its style, forced; `OBJECT` a tile, its style, direction; `CHEST` a tile, its style, not near others (answers its number or -1); `POT` a tile, its
/// style; `JUNGLE_PLANT` a tile, style across, down; `TREE`, `PALM`, `HERB`; `SLOPE` 0 to 4; `POUND`; `SMOOTH` neighbours too; `PAINT`, `PAINT_WALL` a color;
/// `FRAME`, `FRAME_WALL`; `CONVERT` a kind of vanilla's solutions, size; `GRASS` the earth, the grass, spreading; `CHEST_AT` answers its number or -1; `CHEST_NEW`
/// makes what lies in one whose tile is there already, and answers its number.
pub mod build {
    numbered! { PUT OBJECT CHEST POT JUNGLE_PLANT TREE PALM HERB SLOPE POUND SMOOTH PAINT PAINT_WALL FRAME FRAME_WALL CONVERT GRASS CHEST_AT CHEST_NEW }
}

pub mod act {
    numbered! {
        PLAYER_POINT FIND_PLAYER SOLID_BOX SOLID_BOX_TOPS WET_BOX LAVA_BOX HIT_TILES TILE_STOP TURN_PLAYER CLEAR_BUFF HURT_PLAYER DEAL_DAMAGE STRIKE_NPC BECOME
        SHOW_HEALING CLEAR_NPC_BUFF SOLID_TILES SHOW_MANA USE_MANA CHECK_DEAD STOP_RAIN KILL_PLAYER BEE HAND SENTRY SENTRY_UP DROWN_BOX
        TAKE_AMMO ANSWER REST_OF_HIT DROP_LOOT SET_KIND STEP_UP RIDE STAND_ALONE NEIGHBOURS WIRE_RUNS SKIP_WIRE SETTLE_WATER
    }
}
