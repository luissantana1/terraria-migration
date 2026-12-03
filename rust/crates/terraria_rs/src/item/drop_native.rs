//! ABI 40 part 2 (plans/59 D7): the C export of the NPC drop resolver (`trs_drop_resolve`).
//!
//! The caller packs one `DropContextC` at the NPC drop point (`NPCLoot`, pristine `ItemDropResolver.TryDropping`). The
//! export runs [`resolve_drops_with_variants`] over the builtin database and the packed context, from the RNG state it is
//! given. It writes nothing of the world. Its outputs are the final RNG state and an ordered list of [`DropEffectC`]
//! rows; the caller applies them in that order (the managed item spawn, `ModifyItemDropFromNPC`, NetMessage 88, and the
//! `npc.value = 0` clear).
//!
//! The variant net id to type pairs and the item lists are passed per call (they change with the world and with mods).
//! The RNG is written only on `DROP_OK`. A `DropError` returns `DROP_FAULT` with the fault detail in `fault`, and the
//! caller runs the managed resolver for that NPC (counted).

use std::sync::OnceLock;

use super::drop_rules::{
    resolve_drops_with_variants, DropContext, DropDatabase, DropEffect, DropError, DropOwner, NpcDrop, PlayerDrop,
    PlayerSlot, WorldDrop,
};
use crate::npc::NpcRng;
use crate::unified_random::UnifiedRandom;

/// Return codes of `trs_drop_resolve` (0 is success).
pub const DROP_OK: i32 = 0;
/// A `DropError` (the detail is in `fault`).
pub const DROP_FAULT: i32 = -1;
pub const DROP_NULL: i32 = -2;
pub const DROP_CAP: i32 = -3;
pub const DROP_SIZE: i32 = -4;

/// `fault` detail codes (written on `DROP_FAULT`).
pub const FAULT_RNG: i32 = 1;
pub const FAULT_EMPTY_OPTIONS: i32 = 2;
pub const FAULT_BAD_RULE: i32 = 3;
pub const FAULT_DEFAULTS: i32 = 4;

/// `DropEffectC::kind`.
pub const EFFECT_SPAWN: i32 = 1;
pub const EFFECT_MERGED: i32 = 2;
pub const EFFECT_CLEAR_VALUE: i32 = 3;

/// `DropEffectC::owner_kind`.
pub const OWNER_SHARED: i32 = 0;
pub const OWNER_LOCAL_PER_CLIENT: i32 = 1;
pub const OWNER_ON_PLAYER: i32 = 2;

/// `NpcDrop` packed. `flags` are the `NPC_*` bits.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct DropNpcC {
    pub net_id: i32,
    pub kind: i32,
    pub value: f32,
    pub life_max: i32,
    pub damage: i32,
    pub defense: i32,
    pub pos_x: f32,
    pub pos_y: f32,
    pub center_x: f32,
    pub width: i32,
    pub height: i32,
    pub ai1: f32,
    pub flags: u32,
    pub statue_item: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct DropPlayerC {
    pub luck: f32,
    pub center_x: f32,
    pub center_y: f32,
    pub flags: u32,
}

/// `WorldDrop` scalars. The lists are on [`DropContextC`].
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct DropWorldC {
    pub flags: u32,
    pub wave_number: i32,
    pub world_surface: f64,
    pub rock_layer: f64,
    pub underworld_layer: i32,
    pub max_tiles_x: i32,
    pub max_tiles_y: i32,
    pub enemy_money_mult: f32,
    pub enemy_damage_mult: f32,
    pub active_players: i32,
    pub net_mode: i32,
    pub item_count: i32,
}

/// One `Main.player[i]` slot. `active` and `interacting` are 0 or 1.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct DropSlotC {
    pub active: u32,
    pub center_x: f32,
    pub center_y: f32,
    pub interacting: u32,
}

/// The packed `DropContext`. Pointers are valid for their lengths (zero length: the pointer may be null).
/// `given_name` is a NUL-terminated language key or null. `net_id_types` holds `net_id_types_len` (net id, type) pairs.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct DropContextC {
    pub npc: DropNpcC,
    pub player: DropPlayerC,
    pub world: DropWorldC,
    pub is_in_simulation: u32,
    pub is_expert: u32,
    pub is_master: u32,
    pub given_name: *const std::ffi::c_char,
    pub players: *const DropSlotC,
    pub players_len: i32,
    pub no_gravity: *const i32,
    pub no_gravity_len: i32,
    pub cached_spawn: *const i32,
    pub cached_spawn_len: i32,
    pub net_id_types: *const i32,
    pub net_id_types_len: i32,
}

/// One resolver effect. `a` is the interaction flag of `LocalPerClient` or the slot of `OnPlayer`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DropEffectC {
    pub kind: i32,
    pub item: i32,
    pub stack: i32,
    pub x: f32,
    pub y: f32,
    pub vel_x: f32,
    pub vel_y: f32,
    pub owner_kind: i32,
    pub a: i32,
    /// `Spawn`: the prefix `NewItem`'s `Prefix(-1)` rolled (0 for none); the bridge applies it without a second roll.
    pub prefix: i32,
}

/// The builtin pristine database, built once (mods add rows through the managed path, not here).
pub fn builtin_database() -> &'static DropDatabase {
    static DB: OnceLock<DropDatabase> = OnceLock::new();
    DB.get_or_init(DropDatabase::builtin)
}

fn slice<'a, T>(ptr: *const T, len: i32) -> Result<&'a [T], i32> {
    if len < 0 {
        return Err(DROP_SIZE);
    }
    if len == 0 {
        return Ok(&[]);
    }
    if ptr.is_null() {
        return Err(DROP_NULL);
    }
    // SAFETY: the caller guarantees `ptr` is valid for `len` elements (the export's contract).
    Ok(unsafe { std::slice::from_raw_parts(ptr, len as usize) })
}

/// Decodes the packed context. Errors are the export's return codes.
///
/// # Safety
/// Every pointer of `c` is valid for its length (see [`DropContextC`]).
pub unsafe fn unpack(c: &DropContextC) -> Result<(DropContext, Vec<(i32, i32)>), i32> {
    let given_name_key = if c.given_name.is_null() {
        None
    } else {
        Some(std::ffi::CStr::from_ptr(c.given_name).to_str().map_err(|_| DROP_NULL)?.to_owned())
    };
    let players = slice(c.players, c.players_len)?
        .iter()
        .map(|s| PlayerSlot { active: s.active != 0, center_x: s.center_x, center_y: s.center_y, interacting: s.interacting != 0 })
        .collect();
    let pairs = slice(c.net_id_types, c.net_id_types_len.checked_mul(2).ok_or(DROP_SIZE)?)?;
    let net_id_types = pairs.chunks_exact(2).map(|p| (p[0], p[1])).collect();
    let n = &c.npc;
    let ctx = DropContext {
        npc: NpcDrop {
            net_id: n.net_id,
            kind: n.kind,
            value: n.value,
            life_max: n.life_max,
            damage: n.damage,
            defense: n.defense,
            pos_x: n.pos_x,
            pos_y: n.pos_y,
            center_x: n.center_x,
            width: n.width,
            height: n.height,
            ai1: n.ai1,
            flags: n.flags,
            given_name_key,
            statue_item: n.statue_item,
        },
        player: PlayerDrop { luck: c.player.luck, center_x: c.player.center_x, center_y: c.player.center_y, flags: c.player.flags },
        world: WorldDrop {
            flags: c.world.flags,
            wave_number: c.world.wave_number,
            world_surface: c.world.world_surface,
            rock_layer: c.world.rock_layer,
            underworld_layer: c.world.underworld_layer,
            max_tiles_x: c.world.max_tiles_x,
            max_tiles_y: c.world.max_tiles_y,
            enemy_money_mult: c.world.enemy_money_mult,
            enemy_damage_mult: c.world.enemy_damage_mult,
            active_players: c.world.active_players,
            net_mode: c.world.net_mode,
            item_count: c.world.item_count,
            no_gravity_items: slice(c.no_gravity, c.no_gravity_len)?.to_vec(),
            cached_spawn_items: slice(c.cached_spawn, c.cached_spawn_len)?.to_vec(),
            players,
        },
        is_in_simulation: c.is_in_simulation != 0,
        is_expert: c.is_expert != 0,
        is_master: c.is_master != 0,
    };
    Ok((ctx, net_id_types))
}

fn to_row(e: &DropEffect) -> DropEffectC {
    let mut row = DropEffectC::default();
    match *e {
        DropEffect::Spawn { item, stack, x, y, velocity, owner, prefix } => {
            row.kind = EFFECT_SPAWN;
            row.prefix = prefix;
            row.item = item;
            row.stack = stack;
            row.x = x;
            row.y = y;
            row.vel_x = velocity.0;
            row.vel_y = velocity.1;
            match owner {
                DropOwner::Shared => row.owner_kind = OWNER_SHARED,
                DropOwner::LocalPerClient { interaction_required } => {
                    row.owner_kind = OWNER_LOCAL_PER_CLIENT;
                    row.a = interaction_required as i32;
                }
                DropOwner::OnPlayer { slot } => {
                    row.owner_kind = OWNER_ON_PLAYER;
                    row.a = slot as i32;
                }
            }
        }
        DropEffect::Merged { item, stack } => {
            row.kind = EFFECT_MERGED;
            row.item = item;
            row.stack = stack;
        }
        DropEffect::ClearNpcValue => row.kind = EFFECT_CLEAR_VALUE,
    }
    row
}

/// The export: one resolve for an NPC death. `rng` is in/out (written only on `DROP_OK`). `effects` receives up to `cap`
/// rows and `out_count` their number. On `DROP_FAULT`, `fault` names the cause (`FAULT_*`).
///
/// # Safety
/// `ctx`, `rng`, `effects`, `out_count` and `fault` are valid; `effects` is valid for `cap` rows.
#[no_mangle]
pub unsafe extern "C" fn trs_drop_resolve(
    ctx: *const DropContextC,
    rng: *mut NpcRng,
    effects: *mut DropEffectC,
    cap: i32,
    out_count: *mut i32,
    fault: *mut i32,
) -> i32 {
    if ctx.is_null() || rng.is_null() || effects.is_null() || out_count.is_null() || fault.is_null() {
        return DROP_NULL;
    }
    if cap < 0 {
        return DROP_SIZE;
    }
    *out_count = 0;
    *fault = 0;
    let (context, pairs) = match unpack(&*ctx) {
        Ok(v) => v,
        Err(code) => return code,
    };
    let mut managed: UnifiedRandom = match (*rng).to_rng() {
        Ok(r) => r,
        Err(_) => {
            *fault = FAULT_RNG;
            return DROP_FAULT;
        }
    };
    let list = match resolve_drops_with_variants(builtin_database(), &context, &pairs, &mut managed) {
        Ok(list) => list,
        Err(e) => {
            *fault = match e {
                DropError::Rng(_) => FAULT_RNG,
                DropError::EmptyOptions => FAULT_EMPTY_OPTIONS,
                // A rule naming an unregistered condition is a bad rule to the host.
                DropError::BadRule(_) | DropError::UnknownCondition(_) => FAULT_BAD_RULE,
                DropError::Defaults(_) => FAULT_DEFAULTS,
            };
            return DROP_FAULT;
        }
    };
    if list.len() as i64 > cap as i64 {
        return DROP_CAP;
    }
    for (k, e) in list.iter().enumerate() {
        std::ptr::write(effects.add(k), to_row(e));
    }
    *rng = NpcRng::from_rng(&managed);
    *out_count = list.len() as i32;
    DROP_OK
}

/// The sizes of `DropContextC` and `DropEffectC` (the C# mirror checks them at its first call).
///
/// # Safety
/// `ctx_size` and `row_size` are valid for one `i32` each.
#[no_mangle]
pub unsafe extern "C" fn trs_drop_layout(ctx_size: *mut i32, row_size: *mut i32) -> i32 {
    if ctx_size.is_null() || row_size.is_null() {
        return DROP_NULL;
    }
    *ctx_size = std::mem::size_of::<DropContextC>() as i32;
    *row_size = std::mem::size_of::<DropEffectC>() as i32;
    DROP_OK
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::item::drop_rules::{Cond, Kind, Node, W_EXPERT, W_HARDMODE};

    fn ctx_for(net_id: i32, flags: u32) -> DropContext {
        DropContext {
            npc: NpcDrop { net_id, life_max: 100, width: 20, height: 20, pos_x: 100.0, pos_y: 100.0, center_x: 110.0, ..Default::default() },
            player: PlayerDrop { luck: 0.0, center_x: 110.0, center_y: 110.0, flags: 0 },
            world: WorldDrop { flags, item_count: 5000, active_players: 1, ..Default::default() },
            is_expert: flags & W_EXPERT != 0,
            ..Default::default()
        }
    }

    /// Packs `ctx` with pointers into `store` (kept alive by the caller for the call).
    struct Packed {
        c: DropContextC,
        _slots: Vec<DropSlotC>,
        _no: Vec<i32>,
        _cached: Vec<i32>,
        _pairs: Vec<i32>,
        _name: Option<std::ffi::CString>,
    }

    fn pack(ctx: &DropContext, pairs: &[(i32, i32)]) -> Packed {
        let slots: Vec<DropSlotC> = ctx
            .world
            .players
            .iter()
            .map(|p| DropSlotC { active: p.active as u32, center_x: p.center_x, center_y: p.center_y, interacting: p.interacting as u32 })
            .collect();
        let no = ctx.world.no_gravity_items.clone();
        let cached = ctx.world.cached_spawn_items.clone();
        let flat: Vec<i32> = pairs.iter().flat_map(|(a, b)| [*a, *b]).collect();
        let name = ctx.npc.given_name_key.as_ref().map(|s| std::ffi::CString::new(s.as_str()).unwrap());
        let n = &ctx.npc;
        let c = DropContextC {
            npc: DropNpcC {
                net_id: n.net_id,
                kind: n.kind,
                value: n.value,
                life_max: n.life_max,
                damage: n.damage,
                defense: n.defense,
                pos_x: n.pos_x,
                pos_y: n.pos_y,
                center_x: n.center_x,
                width: n.width,
                height: n.height,
                ai1: n.ai1,
                flags: n.flags,
                statue_item: n.statue_item,
            },
            player: DropPlayerC { luck: ctx.player.luck, center_x: ctx.player.center_x, center_y: ctx.player.center_y, flags: ctx.player.flags },
            world: DropWorldC {
                flags: ctx.world.flags,
                wave_number: ctx.world.wave_number,
                world_surface: ctx.world.world_surface,
                rock_layer: ctx.world.rock_layer,
                underworld_layer: ctx.world.underworld_layer,
                max_tiles_x: ctx.world.max_tiles_x,
                max_tiles_y: ctx.world.max_tiles_y,
                enemy_money_mult: ctx.world.enemy_money_mult,
                enemy_damage_mult: ctx.world.enemy_damage_mult,
                active_players: ctx.world.active_players,
                net_mode: ctx.world.net_mode,
                item_count: ctx.world.item_count,
            },
            is_in_simulation: ctx.is_in_simulation as u32,
            is_expert: ctx.is_expert as u32,
            is_master: ctx.is_master as u32,
            given_name: name.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
            players: slots.as_ptr(),
            players_len: slots.len() as i32,
            no_gravity: no.as_ptr(),
            no_gravity_len: no.len() as i32,
            cached_spawn: cached.as_ptr(),
            cached_spawn_len: cached.len() as i32,
            net_id_types: flat.as_ptr(),
            net_id_types_len: pairs.len() as i32,
        };
        Packed { c, _slots: slots, _no: no, _cached: cached, _pairs: flat, _name: name }
    }

    fn run_export(ctx: &DropContext, pairs: &[(i32, i32)], rng: &mut UnifiedRandom) -> (i32, Vec<DropEffectC>, i32, NpcRng) {
        let p = pack(ctx, pairs);
        let mut st = NpcRng::from_rng(rng);
        let mut rows = vec![DropEffectC::default(); 256];
        let mut count = 0;
        let mut fault = 0;
        let code = unsafe { trs_drop_resolve(&p.c, &mut st, rows.as_mut_ptr(), rows.len() as i32, &mut count, &mut fault) };
        rows.truncate(count.max(0) as usize);
        (code, rows, fault, st)
    }

    #[test]
    fn layout_is_reported() {
        let (mut a, mut b) = (0, 0);
        assert_eq!(unsafe { trs_drop_layout(&mut a, &mut b) }, DROP_OK);
        assert_eq!(a as usize, std::mem::size_of::<DropContextC>());
        assert_eq!(b as usize, std::mem::size_of::<DropEffectC>());
    }

    #[test]
    fn null_and_size_checks() {
        let p = pack(&ctx_for(1, 0), &[]);
        let mut st = NpcRng::default();
        let mut count = 0;
        let mut fault = 0;
        let mut row = DropEffectC::default();
        assert_eq!(unsafe { trs_drop_resolve(std::ptr::null(), &mut st, &mut row, 1, &mut count, &mut fault) }, DROP_NULL);
        assert_eq!(unsafe { trs_drop_resolve(&p.c, &mut st, &mut row, -1, &mut count, &mut fault) }, DROP_SIZE);
        let mut bad = p.c;
        bad.no_gravity_len = -1;
        assert_eq!(unsafe { trs_drop_resolve(&bad, &mut st, &mut row, 1, &mut count, &mut fault) }, DROP_SIZE);
        let mut lost = p.c;
        lost.players_len = 2;
        lost.players = std::ptr::null();
        assert_eq!(unsafe { trs_drop_resolve(&lost, &mut st, &mut row, 1, &mut count, &mut fault) }, DROP_NULL);
    }

    #[test]
    fn export_matches_direct_resolve_for_rng_and_effects() {
        let db = builtin_database();
        let pairs = [(-1, 1)];
        for &flags in &[0u32, W_HARDMODE, W_EXPERT] {
            for net_id in [1, 2, 3, 13, 14, 15, 50, 125, 266, 4, -1] {
                for seed in [1, 7, 12345] {
                    let ctx = ctx_for(net_id, flags);
                    let mut direct = UnifiedRandom::new(seed);
                    let want = resolve_drops_with_variants(db, &ctx, &pairs, &mut direct);
                    let mut via = UnifiedRandom::new(seed);
                    let (code, rows, fault, st) = run_export(&ctx, &pairs, &mut via);
                    match want {
                        Ok(list) => {
                            assert_eq!(code, DROP_OK, "net {net_id} flags {flags} seed {seed}");
                            assert_eq!(rows.len(), list.len());
                            assert_eq!(st, NpcRng::from_rng(&direct), "rng after net {net_id}");
                            for (r, e) in rows.iter().zip(&list) {
                                if let DropEffect::Spawn { item, stack, .. } = e {
                                    assert_eq!((r.kind, r.item, r.stack), (EFFECT_SPAWN, *item, *stack));
                                }
                            }
                        }
                        Err(_) => {
                            assert_eq!(code, DROP_FAULT, "net {net_id}");
                            assert_ne!(fault, 0);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn cap_is_reported_and_rng_untouched() {
        let ctx = ctx_for(2, W_HARDMODE);
        let p = pack(&ctx, &[]);
        let mut st = NpcRng::from_rng(&UnifiedRandom::new(3));
        let before = st;
        let mut row = DropEffectC::default();
        let mut count = 0;
        let mut fault = 0;
        let code = unsafe { trs_drop_resolve(&p.c, &mut st, &mut row, 0, &mut count, &mut fault) };
        let list = resolve_drops_with_variants(builtin_database(), &ctx, &[], &mut UnifiedRandom::new(3)).unwrap();
        if list.is_empty() {
            assert_eq!(code, DROP_OK);
        } else {
            assert_eq!(code, DROP_CAP);
            assert_eq!(st, before, "rng is written only on success");
        }
    }

    #[test]
    fn statue_and_named_context_round_trip() {
        // A custom registration reading the given name and the statue item, through the packed context.
        let mut db = DropDatabase::builtin();
        let node = db.add_node(Node {
            kind: Kind::WithCondition { item: 77, denom: 1, numer: 1, min: 1, max: 1, cond: Cond::NamedNpc("Guide") },
            chains: vec![],
        });
        db.register(2, node);
        let mut ctx = ctx_for(2, 0);
        ctx.npc.given_name_key = Some("Guide".to_string());
        let packed = pack(&ctx, &[]);
        let (back, _) = unsafe { unpack(&packed.c) }.unwrap();
        assert_eq!(back.npc.given_name_key.as_deref(), Some("Guide"));
        let direct = resolve_drops_with_variants(&db, &back, &[], &mut UnifiedRandom::new(9)).unwrap();
        assert!(direct.iter().any(|e| matches!(e, DropEffect::Spawn { item: 77, .. })));
    }
}
