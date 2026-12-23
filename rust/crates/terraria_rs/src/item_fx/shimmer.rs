//! The host side of `WorldItem.GetShimmered` (`item::world_shimmer::get_shimmered`): the transform table and the hooks.
use super::{bits, call, fx_flag, ItemFxCtx};
use crate::content_sets::npc::SHIMMER_TRANSFORM_TO_NPC;
use crate::item::defaults::{apply_defaults, DefaultsEnv};
use crate::item::id_sets::SHIMMER_TRANSFORM_TO_ITEM;
use crate::item::recipe::RecipeBook;
use crate::item::world::{Vec2, WorldItem};
use crate::item::world_ffi::WorldItemC;
use crate::item::world_native::NativeDefaults;
use crate::item::world_shimmer::ShimmerEnv;
use crate::item_record::ItemRecord;
use crate::npc_hit::HitEnv;

/// `ShimmerTransforms.GetTransformToItem(type)`; `None` when the defaults table fails.
pub fn transform_to_item(t: i32, moon_phase: i32, env: &impl DefaultsEnv) -> Option<i32> {
    let v = SHIMMER_TRANSFORM_TO_ITEM.get(t);
    if v > 0 {
        return Some(v);
    }
    let mut s = ItemRecord::new_item();
    apply_defaults(&mut s, t, env).ok()?;
    if { s.create_tile } as i32 == 139 {
        return Some(match { s.place_style } as i32 {
            90 => 5538,
            89 => 5579,
            97 => 5638,
            96 => 5639,
            _ => 576,
        });
    }
    if t == 3461 {
        // `MoonPhase`: 0 full, 1-3 waning, 4 empty, 5-7 waxing.
        return Some(match moon_phase {
            0 => 5408,
            1 => 5401,
            2 => 5403,
            3 => 5402,
            5 => 5407,
            6 => 5405,
            7 => 5404,
            _ => 5406,
        });
    }
    Some(0)
}

pub struct HostShimmer<'a, E: HitEnv> {
    pub e: &'a mut E,
    pub defs: NativeDefaults<'a>,
    pub ctx: ItemFxCtx,
    pub row: *mut WorldItemC,
    pub book: &'static RecipeBook,
}

impl<E: HitEnv> HostShimmer<'_, E> {
    /// The native item goes to the shared row, for a host call that reads it.
    fn store(&mut self, me: &WorldItem) {
        // SAFETY: the host's row lives for the call.
        unsafe { (*self.row).store(me) };
    }
}

impl<E: HitEnv> DefaultsEnv for HostShimmer<'_, E> {
    fn item_count(&self) -> i32 {
        self.defs.item_count()
    }
    fn proj_hook(&self, id: i32) -> bool {
        DefaultsEnv::proj_hook(&self.defs, id)
    }
    fn variant_condition(&self, condition: u8) -> bool {
        self.defs.variant_condition(condition)
    }
    fn infected_seed(&self) -> bool {
        self.defs.infected_seed()
    }
    fn is_a_material(&self, id: i32) -> bool {
        self.defs.is_a_material(id)
    }
    fn dye_armor(&self, id: i32) -> i32 {
        self.defs.dye_armor(id)
    }
    fn dye_hair(&self, id: i32) -> i32 {
        self.defs.dye_hair(id)
    }
}

impl<E: HitEnv> ShimmerEnv for HostShimmer<'_, E> {
    fn recipe_book(&self) -> &RecipeBook {
        self.book
    }
    fn crimson(&self) -> bool {
        self.ctx.flags & fx_flag::CRIMSON != 0
    }
    fn transform_to_item(&self, t: i32) -> i32 {
        transform_to_item(t, self.ctx.moon_phase, &self.defs).unwrap_or(0)
    }
    fn shimmer_rand(&mut self, max: i32) -> i32 {
        self.e.rand_next(max)
    }
    fn owner(&self) -> i32 {
        self.ctx.my_player
    }
    fn npc_slots(&self) -> i32 {
        self.ctx.max_npcs
    }
    fn spawn_shimmered(&mut self, me: &WorldItem, number: i32, item_type: i32, stack: i32) {
        self.store(me);
        self.e.call_with(call::SPAWN_SHIMMERED, &mut [number, item_type, stack]);
    }
    fn shimmer_effect(&mut self, x: f32, y: f32) {
        self.e.call_with(call::SHIMMER_EFFECT, &mut [bits(x), bits(y)]);
    }
    fn sync(&mut self, me: &WorldItem) {
        self.store(me);
        self.e.call_with(call::SYNC, &mut []);
    }
    fn to_air(&mut self, me: &mut WorldItem) {
        self.store(me);
        self.e.call_with(call::TO_AIR, &mut []);
        // SAFETY: as in `store`.
        *me = unsafe { self.row.read() }.to_item();
    }
    fn slime_rain(&self) -> bool {
        self.ctx.flags & fx_flag::SLIME_RAIN != 0
    }
    fn start_slime_rain(&mut self) {
        self.e.call_with(call::SLIME_RAIN, &mut []);
    }
    fn slime_rainbow_unlocked(&self) -> bool {
        self.ctx.flags & fx_flag::RAINBOW_UNLOCKED != 0
    }
    fn unlock_slime_rainbow(&mut self) {
        self.e.call_with(call::RAINBOW_UNLOCK, &mut []);
    }
    fn shimmer_transform_to_npc(&self, npc: i32) -> i32 {
        SHIMMER_TRANSFORM_TO_NPC.get(npc)
    }
    fn npc_spawn_room(&mut self, stack: i32, _max_npcs: i32) -> i32 {
        self.e.call_with(call::NPC_ROOM, &mut [stack])
    }
    fn release_npc(&mut self, x: i32, y: i32, npc_type: i32, style: i32, owner: i32) -> i32 {
        self.e.call_with(call::RELEASE_NPC, &mut [x, y, npc_type, style, owner])
    }
    fn npc_shimmer_transparent(&mut self, i: i32) {
        self.e.call_with(call::NPC_TRANSPARENT, &mut [i]);
    }
    fn new_npc(&mut self, x: i32, y: i32, npc_type: i32) -> i32 {
        self.e.call_with(call::NEW_NPC, &mut [x, y, npc_type])
    }
    fn npc_take_item_velocity(&mut self, i: i32, v: Vec2) {
        self.e.call_with(call::NPC_VELOCITY, &mut [i, bits(v.x), bits(v.y)]);
    }
    fn check_achievement_real_estate(&mut self) {
        self.e.call_with(call::REAL_ESTATE, &mut []);
    }
    fn add_coin_luck(&mut self, x: f32, y: f32, stack: i32) {
        self.e.call_with(call::COIN_LUCK, &mut [bits(x), bits(y), stack]);
    }
    fn send_coin_message(&mut self, x: f32, y: f32, stack: i32) {
        self.e.call_with(call::COIN_MESSAGE, &mut [bits(x), bits(y), stack]);
    }
    fn notify_progression(&mut self, id: i32) {
        self.e.call_with(call::PROGRESSION, &mut [id]);
    }
}
