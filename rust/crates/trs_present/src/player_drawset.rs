//! Plan 69 (7e1): the player draw info, `PlayerDrawSet` (vanilla's `DataStructures/PlayerDrawSet.cs`, 2,282 lines).
//!
//! 7e1 holds the fields the layer conditions read (`PlayerLayers` evaluates them): the weapon draw order, the wears-robe
//! and body ids, the mount's head flag, the front accessory flag, and `ShouldNotDraw`. The full `BoringSetup` (Main player
//! copies, mount and composite data, skin, hair and armour colours) is NOT ported here yet: it is the rest of 7e1 and is
//! listed as open in plan 69, "7e1 status". Nothing in this module is checked against the probe's `[draw-set]` lines yet.

/// `Terraria.DataStructures.WeaponDrawOrder`, in vanilla's order (the enum value is the index).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WeaponDrawOrder {
    #[default]
    BehindBackArm,
    BehindFrontArm,
    OverFrontArm,
}

/// The per-frame draw info of one player. Field names follow vanilla's `PlayerDrawSet`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayerDrawSet {
    /// `drawInfo.weaponDrawOrder`.
    pub weapon_draw_order: WeaponDrawOrder,
    /// `drawInfo.drawPlayer.body` (the body armour id; the conditions compare it with 166).
    pub draw_player_body: i32,
    /// `drawInfo.drawPlayer.wearsRobe`.
    pub wears_robe: bool,
    /// `drawInfo.mountHandlesHeadDraw`.
    pub mount_handles_head_draw: bool,
    /// `drawInfo.drawFrontAccInNeckAccLayer`.
    pub draw_front_acc_in_neck_acc_layer: bool,
    /// `drawPlayer.ShouldNotDraw` (the head list's outer condition).
    pub should_not_draw: bool,
}
