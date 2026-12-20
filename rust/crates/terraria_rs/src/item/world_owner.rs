//! World item ownership (plans/59 ABI 38, unit 50; pristine `WorldItem.cs` `FindOwner`, `ReserveFor`,
//! `ApplySpawnOwnership`). The item is reserved for one player (or for nobody, 255), and the grab delays keep the
//! spawner from taking it back. The player-side reads (`ItemSpace`, `CanPullItem`, the magnets, the hitbox) come in as
//! a `PlayerPickupView` per player, so this module does not need the player's inventory.

use super::world::{
    Effect, NetMessage, Vec2, WorldEnv, WorldError, WorldItem, DEFAULT_GRAB_DELAY, LIFE_GRAB_RANGE, MANA_GRAB_RANGE,
    NET_CLIENT, NET_SERVER, NET_SINGLE, NO_PLAYER, NPC_SWIDTH,
};

/// `Rectangle` (XNA layout: origin and size, ints).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    /// `Rectangle.Inflate(horizontal, vertical)`: moves the origin out by the amount and grows both sides.
    pub fn inflate(self, horizontal: i32, vertical: i32) -> Rect {
        Rect { x: self.x - horizontal, y: self.y - vertical, w: self.w + horizontal * 2, h: self.h + vertical * 2 }
    }

    /// `Rectangle.Intersects`.
    pub fn intersects(self, o: Rect) -> bool {
        o.x < self.x + self.w && self.x < o.x + o.w && o.y < self.y + self.h && self.y < o.y + o.h
    }
}

/// `Entity.Hitbox` of a world item: `(int)position`, the size.
pub fn item_hitbox(item: &WorldItem) -> Rect {
    Rect { x: item.position.x as i32, y: item.position.y as i32, w: item.width, h: item.height }
}

/// `Player.defaultItemGrabRange`.
pub const DEFAULT_ITEM_GRAB_RANGE: i32 = 42;
/// `Item.coinGrabRange`, `Item.treasureGrabRange`.
pub const COIN_GRAB_RANGE: i32 = 350;
pub const TREASURE_GRAB_RANGE: i32 = 150;

/// The per-player flags `GetItemGrabRange` and `FindOwner` read (packed in `PlayerRowC`). `far_pickup` is
/// `difficulty == 3 && CreativePowers.FarPlacementRangePower.IsEnabledForPlayer(whoAmI)`, folded by the host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PlayerGrabFlags {
    pub gold_ring: bool,
    pub mana_magnet: bool,
    pub life_magnet: bool,
    pub treasure_magnet: bool,
    pub far_pickup: bool,
}

/// `Player.GetItemGrabRange(item)` (pristine Player.cs 35478): the default range plus each term the flags and the item
/// type add.
pub fn item_grab_range(flags: PlayerGrabFlags, item: &WorldItem) -> i32 {
    let t = item.inner.type_;
    let mut num = DEFAULT_ITEM_GRAB_RANGE;
    if flags.gold_ring && item.is_a_coin() {
        num += COIN_GRAB_RANGE;
    }
    if flags.mana_magnet && matches!(t, 184 | 1735 | 1868) {
        num += MANA_GRAB_RANGE;
    }
    if t == 4143 {
        num += MANA_GRAB_RANGE;
    }
    if flags.life_magnet && matches!(t, 58 | 1734 | 1867) {
        num += LIFE_GRAB_RANGE;
    }
    if flags.treasure_magnet {
        num += TREASURE_GRAB_RANGE;
    }
    if t == 3822 {
        num += 50;
    }
    if super::id_sets::NEBULA_PICKUP.get(t) == 1 {
        num += 100;
    }
    if flags.far_pickup {
        num += 240;
    }
    num
}

/// The distance `FindOwner` ranks a pulling player by (pristine WorldItem.cs 219-230): the centre-to-centre Manhattan
/// distance, less the magnet's range for the items it pulls.
pub fn pull_distance(p: &PlayerPickupView, item: &WorldItem) -> f32 {
    let t = item.inner.type_;
    let mut num4 = (p.position.x + (p.width / 2) as f32 - item.position.x - (item.width / 2) as f32).abs()
        + (p.position.y + (p.height / 2) as f32 - item.position.y - item.height as f32).abs();
    if p.mana_magnet && matches!(t, 184 | 1735 | 1868) {
        num4 -= MANA_GRAB_RANGE as f32;
    }
    if p.life_magnet && matches!(t, 58 | 1734 | 1867) {
        num4 -= LIFE_GRAB_RANGE as f32;
    }
    if t == 4143 {
        num4 -= MANA_GRAB_RANGE as f32;
    }
    num4
}

/// What `FindOwner` reads from one player, for one item. The pull check (`CanPullItem`) is not here: it is a managed
/// call ([`WorldEnv::can_pull_item`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerPickupView {
    /// `Main.player[i].active`.
    pub active: bool,
    /// `Main.player[i].dead`.
    pub dead: bool,
    /// `Player.position`.
    pub position: Vec2,
    /// `Player.width`, `Player.height`.
    pub width: i32,
    pub height: i32,
    /// `Player.manaMagnet`, `Player.lifeMagnet`.
    pub mana_magnet: bool,
    pub life_magnet: bool,
    /// `Player.GetItemGrabRange(item)`.
    pub grab_range: i32,
    /// `Player.Hitbox`.
    pub hitbox: Rect,
}

/// `NewItemOwnership`: who the spawn is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewItemOwnership {
    None,
    ReserveForLocalPlayer,
    GrabDelayForLocalPlayer,
    GrabDelayForAllPlayers,
}

/// `WorldItem.FindOwner(forceAssignToServer)`.
pub fn find_owner<E: WorldEnv>(env: &mut E, me: &mut WorldItem, force_assign_to_server: bool) -> Result<(), WorldError> {
    if env.net_mode() == NET_SINGLE {
        return Err(WorldError::FindOwnerSinglePlayer);
    }
    if force_assign_to_server {
        me.time_to_keep_reservation = 0;
    }
    if me.instanced || me.time_to_keep_reservation > 0 {
        return Ok(());
    }
    let num = me.player_reserved_for;
    let mut num2 = NO_PLAYER;
    if force_assign_to_server
        || me.shimmer_time > 0.0
        || (me.grab_delay_time > 0 && me.grab_delay_player == NO_PLAYER)
        || env.pending_transfer_involving(me)
    {
        num2 = NO_PLAYER;
    } else {
        let mut num3 = NPC_SWIDTH as f32;
        for i in 0..255 {
            if me.grab_delay_time > 0 && me.grab_delay_player == i {
                continue;
            }
            let p = env.player_pickup(i, me);
            if !p.active || p.dead {
                continue;
            }
            // `ItemSpace(this)` then `CanPullItem`: the managed check, asked only for an active, living player.
            if env.can_pull_item(i, me) {
                let num4 = pull_distance(&p, me);
                if num3 > num4 {
                    num3 = num4;
                    num2 = i;
                }
            }
        }
        if env.net_mode() != NET_SINGLE && num2 != NO_PLAYER {
            let p = env.player_pickup(num2, me);
            let hitbox = p.hitbox.inflate(p.grab_range, p.grab_range);
            if !hitbox.intersects(item_hitbox(me)) && env.hopper_in_range(me) {
                num2 = NO_PLAYER;
            }
        }
    }

    if num2 == num {
        return Ok(());
    }
    if env.net_mode() == NET_CLIENT {
        me.player_reserved_for = NO_PLAYER;
        env.effect(Effect::Net(NetMessage::OwnerToServer { who: me.who_am_i, force_assign: force_assign_to_server }));
    } else if num != env.my_player() && env.player_active(num) {
        me.player_reserved_for = num;
        if me.time_since_reserved >= 0 {
            me.time_since_reserved = -1;
            env.effect(Effect::Net(NetMessage::OwnerToPlayer { who: me.who_am_i, player: num }));
        }
    } else {
        reserve_for(env, me, num2, 15)?;
    }
    Ok(())
}

/// `WorldItem.ReserveFor(player, timeToKeepReservation)`: server only. An item already reserved for an active player
/// is not taken (pristine asserts and returns; so does this, without an error).
pub fn reserve_for<E: WorldEnv>(env: &mut E, me: &mut WorldItem, player: i32, time_to_keep: i32) -> Result<(), WorldError> {
    if env.net_mode() != NET_SERVER {
        return Err(WorldError::ReserveOffServer);
    }
    // Pristine asserts "Already reserved for someone else" and returns with nothing changed (WorldItem.cs 282-286).
    if me.player_reserved_for != NO_PLAYER && env.player_active(me.player_reserved_for) {
        return Ok(());
    }
    me.player_reserved_for = player;
    me.time_since_reserved = 0;
    env.effect(Effect::Net(NetMessage::Reserve { who: me.who_am_i, time_to_keep }));
    Ok(())
}

/// `WorldItem.ApplySpawnOwnership(owner, localPlayerIndex)`.
pub fn apply_spawn_ownership<E: WorldEnv>(
    env: &mut E,
    me: &mut WorldItem,
    owner: NewItemOwnership,
    local_player_index: i32,
) -> Result<(), WorldError> {
    if env.net_mode() == NET_CLIENT {
        return Ok(());
    }
    match owner {
        NewItemOwnership::ReserveForLocalPlayer => {
            if env.net_mode() == NET_SERVER && local_player_index == NO_PLAYER {
                return Err(WorldError::SpawnReserveWithoutLocalPlayer);
            } else if env.net_mode() != NET_SINGLE {
                reserve_for(env, me, local_player_index, DEFAULT_GRAB_DELAY)?;
                return Ok(());
            }
        }
        NewItemOwnership::GrabDelayForLocalPlayer => {
            me.grab_delay_time = DEFAULT_GRAB_DELAY;
            me.grab_delay_player = local_player_index;
        }
        NewItemOwnership::GrabDelayForAllPlayers => {
            me.grab_delay_time = DEFAULT_GRAB_DELAY;
            me.grab_delay_player = NO_PLAYER;
        }
        NewItemOwnership::None => {}
    }
    if env.net_mode() != NET_SINGLE {
        find_owner(env, me, false)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inflate_and_intersect_follow_xna() {
        let r = Rect { x: 10, y: 10, w: 4, h: 4 }.inflate(3, 2);
        assert_eq!(r, Rect { x: 7, y: 8, w: 10, h: 8 });
        // Touching edges do not intersect (strict comparisons).
        assert!(!Rect { x: 0, y: 0, w: 4, h: 4 }.intersects(Rect { x: 4, y: 0, w: 4, h: 4 }));
        assert!(Rect { x: 0, y: 0, w: 4, h: 4 }.intersects(Rect { x: 3, y: 3, w: 4, h: 4 }));
    }

    #[test]
    fn item_hitbox_truncates_the_position() {
        let mut it = WorldItem::default();
        it.position = Vec2::new(10.9, -0.5);
        assert_eq!(item_hitbox(&it), Rect { x: 10, y: 0, w: 16, h: 16 });
    }

    #[test]
    fn grab_range_adds_the_terms_pristine_adds() {
        let typed = |t: i32| {
            let mut w = WorldItem::default();
            w.inner.type_ = t;
            w
        };
        let none = PlayerGrabFlags::default();
        assert_eq!(item_grab_range(none, &typed(2)), 42);
        // The gold ring is for coins only (71..74).
        let ring = PlayerGrabFlags { gold_ring: true, ..none };
        assert_eq!(item_grab_range(ring, &typed(71)), 392);
        assert_eq!(item_grab_range(ring, &typed(2)), 42);
        // The magnets are for their own items; 4143 always takes the mana range.
        let mana = PlayerGrabFlags { mana_magnet: true, ..none };
        assert_eq!(item_grab_range(mana, &typed(184)), 342);
        assert_eq!(item_grab_range(none, &typed(4143)), 342);
        let life = PlayerGrabFlags { life_magnet: true, ..none };
        assert_eq!(item_grab_range(life, &typed(58)), 292);
        assert_eq!(item_grab_range(life, &typed(184)), 42);
        let treasure = PlayerGrabFlags { treasure_magnet: true, ..none };
        assert_eq!(item_grab_range(treasure, &typed(2)), 192);
        // The item terms: 3822 (+50), the nebula pickups (+100).
        assert_eq!(item_grab_range(none, &typed(3822)), 92);
        assert_eq!(item_grab_range(none, &typed(3453)), 142);
        // The far placement power (+240) and everything at once.
        let far = PlayerGrabFlags { far_pickup: true, ..none };
        assert_eq!(item_grab_range(far, &typed(2)), 282);
        let all = PlayerGrabFlags { gold_ring: true, treasure_magnet: true, far_pickup: true, ..none };
        assert_eq!(item_grab_range(all, &typed(71)), 42 + 350 + 150 + 240);
    }
}
