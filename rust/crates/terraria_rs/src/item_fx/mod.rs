//! Plan 72 10b-11: the item services, the craft loop and the reforge click. Ported from pristine `WorldItem.cs`
//! (`GetPickedUpByMonsters_Special` 1094, `GetPickedUpByMonsters_Money` 1126, `UpdateItem_VisualEffects` 1217, `ShimmerEffect` 1689,
//! `GetShimmered` 1719), `Player.ItemSpace`, `CraftingRequests.CraftItem` with `CraftLocally` and `Consume`, and
//! `Main.ReforgeItemInReforgeSlot`. The decisions, the math and every `Main.rand` draw are here; the lights, dust, NPCs, netcode, popups,
//! achievements and particles are host operations over the HitEffect frame (`npc_hit::ffi`), with the [`call`] codes from 200.

pub mod craft;
pub mod ffi;
pub mod shimmer;

use crate::content_sets::npc::{CANT_TAKE_LUNCH_MONEY, CAN_CONVERT_INTO_COPPER_SLIME_TOWN_NPC};
use crate::item::id_sets::{BOSS_BAG, TORCHES, WATER_TORCHES};
use crate::item::world::Vec2;
use crate::item::world_ffi::WorldItemC;
use crate::npc_hit::{bits, dustf, float, rgb, HitEnv, DEFAULT};

/// The host calls of this module (`ItemFxBridge.CallWith`).
pub mod call {
    /// `Lighting.AddLight(x, y, r, g, b)`.
    pub const LIGHT: i32 = 200;
    /// `Lighting.AddLight(new Vector2(x, y), torchId)`.
    pub const TORCH_LIGHT: i32 = 201;
    /// The row goes to the managed item, then `SyncItem()`.
    pub const SYNC: i32 = 202;
    /// `NPC.TransformCopperSlime(i)`.
    pub const COPPER_SLIME: i32 = 203;
    /// `npc[i0].extraValue += i1`, then `moneyPing(position)` (netMode 0) or `SendData(92, i2, i1, position)`.
    pub const TAKE_MONEY: i32 = 204;
    /// The row goes to the managed item, `TurnToAir()`, and the row is packed again.
    pub const TO_AIR: i32 = 205;
    /// `ShimmerEffect(new Vector2(x, y))`.
    pub const SHIMMER_EFFECT: i32 = 206;
    /// `SpawnShimmeredItem(number, type, stack)`.
    pub const SPAWN_SHIMMERED: i32 = 207;
    /// `AddCoinLuck(Center, stack)`.
    pub const COIN_LUCK: i32 = 208;
    /// `SendData(146, 1, x, y, stack)`.
    pub const COIN_MESSAGE: i32 = 209;
    /// Fills the NPC rows ([`super::NpcPick`]).
    pub const NPC_ROWS: i32 = 210;
    /// `Main.StartSlimeRain()`.
    pub const SLIME_RAIN: i32 = 211;
    /// `NPC.unlockedSlimeRainbowSpawn = true; SendData(7)`.
    pub const RAINBOW_UNLOCK: i32 = 212;
    /// `NPC.NewNPC(source, x, y, type)`.
    pub const NEW_NPC: i32 = 213;
    /// `npc[i].velocity = (x, y); npc[i].shimmerTransparency = 1f`.
    pub const NPC_VELOCITY: i32 = 214;
    /// `WorldGen.CheckAchievement_RealEstateAndTownSlimes()`.
    pub const REAL_ESTATE: i32 = 215;
    /// `NPC.GetAvailableAmountOfNPCsToSpawnUpToSlot(stack, Main.maxNPCs)`.
    pub const NPC_ROOM: i32 = 216;
    /// `NPC.ReleaseNPC(x, y, type, style, owner)`.
    pub const RELEASE_NPC: i32 = 217;
    /// `npc[i].shimmerTransparency = 1f`.
    pub const NPC_TRANSPARENT: i32 = 218;
    /// `AchievementsHelper.NotifyProgressionEvent(i)`.
    pub const PROGRESSION: i32 = 219;
    /// `SendData(146, 0, x, y)`.
    pub const SHIMMER_MESSAGE: i32 = 220;
    /// `SoundEngine.PlaySound(SoundID.Item176, x, y)`.
    pub const SHIMMER_SOUND: i32 = 221;

    /// Container `i0`, slot `i1`: the stack is `i2` now (0: `new Item()`), then `SendData(32)` for a world chest.
    pub const CRAFT_TAKE: i32 = 240;
    /// `Main.CraftItem_GrantItem(recipe, CreateResult(recipe), quickCraft)`; the container rows are filled again.
    pub const CRAFT_GRANT: i32 = 241;
    /// `Recipe.SubtractOwnedItem(new RequiredItemEntry(i0, i1))`.
    pub const CRAFT_SUBTRACT: i32 = 242;
    /// `CraftingEffects.OnCraft(recipe, quickCraft)`.
    pub const CRAFT_DONE: i32 = 243;
    /// The cursor item `CursorHasSpaceToCraftRecipe` reads: air, may have prefixes, type, prefix, stack, max stack.
    pub const CRAFT_CURSOR: i32 = 244;
    /// `Invariant.Assert(false, "Not enough items for local craft")`.
    pub const CRAFT_SHORT: i32 = 245;

    /// `reforgeItem.ResetPrefix()`, then `reforgeItem.Prefix(-2, out top)`: the top-tier flag.
    pub const REFORGE_ROLL: i32 = 250;
    /// The reforge popup (`i0`: best).
    pub const REFORGE_POPUP: i32 = 251;
    /// `PlaySound(SoundID.BestReforge); reforgeCooldown = 60` (`i0` 1) or `PlaySound(SoundID.Item37)` (0).
    pub const REFORGE_SOUND: i32 = 252;
    /// `RequestParticleSpawn(clientOnly: true, i0 ? BestReforge : RainbowRodHit, position, movement, myPlayer)`.
    pub const REFORGE_PARTICLE: i32 = 253;
}

/// What the item methods read besides the row (`ItemFxCtx` in `ItemFxBridge.cs`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ItemFxCtx {
    /// `WorldItem.color`, packed.
    pub color: u32,
    pub ess_scale: f32,
    pub demon_torch: f32,
    pub disco: [i32; 3],
    pub net_mode: i32,
    pub my_player: i32,
    pub moon_phase: i32,
    pub max_npcs: i32,
    /// [`fx_flag`] bits.
    pub flags: i32,
}

pub mod fx_flag {
    pub const COPPER_UNLOCKED: i32 = 1;
    pub const RAINBOW_UNLOCKED: i32 = 2;
    pub const SLIME_RAIN: i32 = 4;
    pub const CRIMSON: i32 = 8;
    pub const REMIX: i32 = 16;
}

/// One `Main.npc` row as the monster pick-ups read it (filled by [`call::NPC_ROWS`]).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct NpcPick {
    pub active: i32,
    pub ty: i32,
    pub life_max: i32,
    /// `friendly || immortal || dontTakeDamage || SpawnedFromStatue`.
    pub spared: i32,
    pub extra_value: i32,
    pub real_life: i32,
    pub pos_x: f32,
    pub pos_y: f32,
    pub width: i32,
    pub height: i32,
}

/// `Rectangle.Intersects` of `((int)x, (int)y, w, h)` boxes.
fn intersects(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    b.0 < a.0.wrapping_add(a.2) && a.0 < b.0.wrapping_add(b.2) && b.1 < a.1.wrapping_add(a.3) && a.1 < b.1.wrapping_add(b.3)
}

fn item_box(w: &WorldItemC) -> (i32, i32, i32, i32) {
    (w.pos_x as i32, w.pos_y as i32, w.width, w.height)
}

fn npc_box(n: &NpcPick) -> (i32, i32, i32, i32) {
    (n.pos_x as i32, n.pos_y as i32, n.width, n.height)
}

/// `WorldItem.GetPickedUpByMonsters_Special`: a copper or tin shortsword touching a slime that can become the copper town slime.
pub fn pickup_special(e: &mut impl HitEnv, w: &mut WorldItemC, x: &ItemFxCtx, npcs: *const NpcPick) {
    let t = { w.inner.type_ };
    if !(t == 89 || t == 3507) || x.flags & fx_flag::COPPER_UNLOCKED != 0 {
        return;
    }
    e.call_with(call::NPC_ROWS, &mut []);
    for i in 0..x.max_npcs {
        // SAFETY: the host's buffer holds `max_npcs` rows.
        let n = unsafe { npcs.add(i as usize).read() };
        if n.active != 0 && CAN_CONVERT_INTO_COPPER_SLIME_TOWN_NPC.get(n.ty) != 0 && intersects(item_box(w), npc_box(&n)) {
            e.call_with(call::COPPER_SLIME, &mut [i]);
            e.call_with(call::TO_AIR, &mut []);
            e.call_with(call::SYNC, &mut []);
            return;
        }
    }
}

/// `WorldItem.GetPickedUpByMonsters_Money`: every enemy the coins touch takes a share of the stack.
pub fn pickup_money(e: &mut impl HitEnv, row: *mut WorldItemC, x: &ItemFxCtx, npcs: *const NpcPick) {
    // SAFETY: the host's row and buffer live for the call; TO_AIR rewrites the row, so it is read again on every pass.
    let hit = item_box(&unsafe { row.read() });
    e.call_with(call::NPC_ROWS, &mut []);
    let mut gained = vec![0i32; x.max_npcs as usize];
    for i in 0..x.max_npcs {
        let at = |k: i32| unsafe { npcs.add(k as usize).read() };
        let n = at(i);
        if n.active == 0 || n.life_max <= 5 || n.spared != 0 || CANT_TAKE_LUNCH_MONEY.get(n.ty) != 0 {
            continue;
        }
        let w = unsafe { &mut *row };
        let (t, stack) = ({ w.inner.type_ }, { w.inner.stack });
        let unit = match t {
            72 => 100f32,
            73 => 10000f32,
            74 => 1000000f32,
            _ => 1f32,
        };
        let worth = stack as f32 * unit;
        let owner = if n.real_life >= 0 && at(n.real_life).active != 0 { n.real_life } else { -1 };
        let purse = if owner >= 0 { owner } else { i };
        let held = at(purse).extra_value.wrapping_add(gained[purse as usize]) as f32;
        if !(held < worth) || !(held + worth < 999000000f32) || !intersects(hit, npc_box(&n)) {
            continue;
        }
        let mut share = e.rand_range(50, 76) as f32 * 0.01f32;
        if t == 71 {
            share += e.rand_next(51) as f32 * 0.01f32;
        }
        if t == 72 {
            share += e.rand_next(26) as f32 * 0.01f32;
        }
        if share > 1f32 {
            share = 1f32;
        }
        let mut taken = (stack as f32 * share) as i32;
        if taken < 1 {
            taken = 1;
        }
        if taken > stack {
            taken = stack;
        }
        w.inner.stack = stack - taken;
        let value = (taken as f32 * unit) as i32;
        gained[purse as usize] = gained[purse as usize].wrapping_add(value);
        e.call_with(call::TAKE_MONEY, &mut [purse, value, purse]);
        if stack - taken <= 0 {
            e.call_with(call::TO_AIR, &mut []);
        }
        e.call_with(call::SYNC, &mut []);
    }
}

/// How a row of [`GLOW`] scales its light: the draw's bounds and the factor on `Main.essScale`.
#[derive(Clone, Copy)]
enum Pulse {
    /// `Next(90, 111) * 0.01f * (essScale + 0.5f) / 2f`.
    Soft,
    /// `Next(90, 111) * 0.01f * essScale`.
    Full,
    /// `Next(90, 111) * 0.01f * (essScale * k)`.
    Part(f32),
}

type Rgb = (f32, f32, f32);

/// The pulsing lights at the item's middle.
fn pulse_of(t: i32) -> Option<(Pulse, Rgb)> {
    Some(match t {
        5043 => (Pulse::Soft, (0.25, 0.25, 0.25)),
        3191 => (Pulse::Soft, (0.3, 0.1, 0.25)),
        520 | 3454 => (Pulse::Full, (0.5, 0.1, 0.25)),
        521 | 3455 => (Pulse::Full, (0.25, 0.1, 0.5)),
        547 | 3453 => (Pulse::Full, (0.5, 0.3, 0.05)),
        548 => (Pulse::Full, (0.1, 0.1, 0.6)),
        575 => (Pulse::Full, (0.1, 0.3, 0.5)),
        549 => (Pulse::Full, (0.1, 0.5, 0.2)),
        58 | 1734 | 1867 => (Pulse::Part(0.5), (0.5, 0.1, 0.1)),
        184 | 1735 | 1868 | 4143 => (Pulse::Part(0.5), (0.1, 0.1, 0.5)),
        522 => (Pulse::Part(0.2), (0.5, 1.0, 0.1)),
        1332 => (Pulse::Part(0.2), (1.0, 1.0, 0.1)),
        _ => return None,
    })
}

/// The steady lights at the item's middle that come before the torch branch; the flag: only when dry.
fn steady_before_torch(t: i32) -> Option<(bool, Rgb)> {
    Some(match t {
        1970 => (false, (0.75, 0.0, 0.75)),
        1972 => (false, (0.0, 0.0, 0.75)),
        1971 => (false, (0.75, 0.75, 0.0)),
        1973 => (false, (0.0, 0.75, 0.0)),
        1974 => (false, (0.75, 0.0, 0.0)),
        1975 => (false, (0.75, 0.75, 0.75)),
        1976 => (false, (0.75, 0.375, 0.0)),
        2679 => (false, (0.6, 0.0, 0.6)),
        2687 => (false, (0.0, 0.0, 0.6)),
        2689 => (false, (0.6, 0.6, 0.0)),
        2683 => (false, (0.0, 0.6, 0.0)),
        2685 => (false, (0.6, 0.0, 0.0)),
        2681 => (false, (0.6, 0.6, 0.6)),
        2677 => (false, (0.6, 0.375, 0.0)),
        105 => (true, (1.0, 0.95, 0.8)),
        2701 => (false, (0.7, 0.65, 0.55)),
        _ => return None,
    })
}

/// The steady lights at the item's middle after the torch branch.
fn steady_after_torch(t: i32, x: &ItemFxCtx) -> Option<(bool, Rgb)> {
    let d = x.demon_torch;
    Some(match t {
        3114 => (true, (1.0, 0.0, 1.0)),
        1245 => (true, (1.0, 0.5, 0.0)),
        433 => (true, (0.5f32 * d + 1f32 * (1f32 - d), 0.3, 1f32 * d + 0.5f32 * (1f32 - d))),
        523 => (false, (0.85, 1.2, 0.7)),
        974 => (true, (0.75, 0.85, 1.4)),
        1333 => (false, (1.25, 1.25, 0.7)),
        4383 => (true, (1.4, 0.85, 0.55)),
        5293 => (true, (0.25, 0.65, 1.0)),
        5353 => (true, (0.81, 0.72, 1.0)),
        4384 => (false, (0.25, 1.3, 0.8)),
        3045 => (false, disco(x)),
        3004 => (false, (0.95, 0.65, 1.3)),
        2274 => (true, (0.75, 1.3499999, 1.5)),
        427 => (true, (0.1, 0.2, 1.1)),
        428 => (true, (1.0, 0.1, 0.1)),
        429 => (true, (0.0, 1.0, 0.1)),
        430 => (true, (0.9, 0.0, 0.9)),
        431 => (true, (1.3, 1.3, 1.3)),
        432 => (true, (0.9, 0.9, 0.0)),
        2777..=2781 | 2760..=2762 | 3524 => (false, (0.4, 0.16, 0.36)),
        2772..=2776 | 2757..=2759 | 3523 => (false, (0.0, 0.36, 0.4)),
        2782..=2786 | 2763..=2765 | 3522 => (false, (0.5, 0.25, 0.05)),
        _ => return None,
    })
}

/// The lights at the item's right edge (`position.X + width`).
fn right_edge(t: i32, x: &ItemFxCtx) -> Option<(bool, Rgb)> {
    Some(match t {
        41 => (true, (1.0, 0.75, 0.55)),
        988 => (true, (0.35, 0.65, 1.0)),
        5140 => (false, (0.9, 0.8, 0.1)),
        5141 => (false, (0.25, 0.1, 0.0)),
        5142 => (false, (0.0, 0.25, 0.0)),
        5143 => (false, (0.0, 0.16, 0.34)),
        5144 => (false, (0.3, 0.0, 0.17)),
        5145 => (false, (0.3, 0.0, 0.35)),
        5146 | 5643 => (false, disco(x)),
        282 => (false, (0.7, 1.0, 0.8)),
        286 => (false, (0.7, 0.8, 1.0)),
        3112 => (false, (1.0, 0.6, 0.85)),
        4776 => (false, (0.7, 0.0, 1.0)),
        3002 => (false, (1.05, 0.95, 0.55)),
        331 => (false, (0.55, 0.75, 0.6)),
        183 => (false, (0.15, 0.45, 0.9)),
        _ => return None,
    })
}

fn disco(x: &ItemFxCtx) -> Rgb {
    (x.disco[0] as f32 / 255f32, x.disco[1] as f32 / 255f32, x.disco[2] as f32 / 255f32)
}

fn light(e: &mut impl HitEnv, at: (i32, i32), c: Rgb) {
    e.call_with(call::LIGHT, &mut [at.0, at.1, bits(c.0), bits(c.1), bits(c.2)]);
}

/// The falling star's and the boss bags' sparkle, every twelfth tick.
fn sparkle(e: &mut impl HitEnv, center: Vec2, lift: f32, w: f32, h: f32, ty: i32) -> i32 {
    let angle = 0f32 + crate::npc_hit::PI * 2f32 * e.rand_double() as f32;
    let (ux, uy) = ((angle as f64).cos() as f32, (angle as f64).sin() as f32);
    let k = 0.3f32 + e.rand_double() as f32 * 0.5f32;
    let pos = (center.x + 0f32 + ux * w * k, center.y + lift + uy * h * k);
    let vel = (0f32, (0f32 - e.rand_double() as f32) * 0.3f32 - 1.5f32);
    let d = e.new_dust_perfect(pos, ty, Some(vel), 127, DEFAULT, 1f32);
    e.dust_set(d, dustf::SCALE, bits(0.5));
    e.dust_set(d, dustf::FADE_IN, bits(1.1));
    e.dust_set(d, dustf::NO_GRAVITY, 1);
    e.dust_set(d, dustf::NO_LIGHT, 1);
    d
}

/// `WorldItem.UpdateItem_VisualEffects`: the light and dust of an item on the ground.
pub fn visual_effects(e: &mut impl HitEnv, w: &WorldItemC, x: &ItemFxCtx) {
    let t = { w.inner.type_ };
    let dry = w.wet == 0;
    let row = ((w.pos_y + (w.height / 2) as f32) / 16f32) as i32;
    let mid = (((w.pos_x + (w.width / 2) as f32) / 16f32) as i32, row);
    let right = (((w.pos_x + w.width as f32) / 16f32) as i32, row);
    let center = Vec2 { x: w.pos_x + w.width as f32 / 2f32, y: w.pos_y + w.height as f32 / 2f32 };
    let center_tile = ((center.x / 16f32) as i32, (center.y / 16f32) as i32);
    let ess = x.ess_scale;

    if let Some((p, c)) = pulse_of(t) {
        let mut k = e.rand_range(90, 111) as f32 * 0.01f32;
        k *= match p {
            Pulse::Soft => (ess + 0.5f32) / 2f32,
            Pulse::Full => ess,
            Pulse::Part(f) => ess * f,
        };
        return light(e, mid, (c.0 * k, c.1 * k, c.2 * k));
    }
    if t == 116 {
        let k = e.rand_range(95, 106) as f32 * 0.01f32;
        light(e, mid, (0.56f32 * k, 0.43f32 * k, 0.15f32 * k));
        if e.rand_next(250) == 0 {
            let scale = e.rand_next(3) as f32;
            let d = e.new_dust(false, (w.pos_x, w.pos_y), w.width, w.height, 6, 0.0, 0.0, 0, DEFAULT, scale);
            if float(e.dust_get(d, dustf::SCALE)) > 1f32 {
                e.dust_set(d, dustf::NO_GRAVITY, 1);
            }
        }
        return;
    }
    if (3456..=3459).contains(&t) {
        let c: Rgb = match t {
            3456 => (0.2, 0.4, 0.5),
            3457 => (0.4, 0.2, 0.5),
            3458 => (0.5, 0.4, 0.2),
            _ => (0.2, 0.2, 0.5),
        };
        return light(e, center_tile, (c.0 * ess, c.1 * ess, c.2 * ess));
    }
    if t == 501 {
        if e.rand_next(6) == 0 {
            let d = e.new_dust(false, (w.pos_x, w.pos_y), w.width, w.height, 55, 0.0, 0.0, 200, x.color, 1.0);
            for (f, k) in [(dustf::VEL_X, 0.3f32), (dustf::VEL_Y, 0.3), (dustf::SCALE, 0.5)] {
                let v = float(e.dust_get(d, f)) * k;
                e.dust_set(d, f, bits(v));
            }
        }
        return;
    }
    if t == 3822 {
        return light(e, center_tile, (0.1, 0.3, 0.1));
    }
    if let Some((only_dry, c)) = steady_before_torch(t) {
        if dry || !only_dry {
            light(e, mid, c);
        }
        return;
    }
    if { w.inner.create_tile } as i32 == 4 {
        if (dry && TORCHES.get(t) != 0) || WATER_TORCHES.get(t) != 0 {
            e.call_with(call::TORCH_LIGHT, &mut [bits(center.x), bits(center.y), { w.inner.place_style } as i32]);
        }
        return;
    }
    if let Some((only_dry, c)) = steady_after_torch(t, x) {
        if dry || !only_dry {
            light(e, mid, c);
        }
        return;
    }
    if matches!(t, 3462..=3466 | 3381..=3383 | 3525) {
        return light(e, center_tile, (0.3, 0.3, 0.2));
    }
    if t == 1326 || t == 5335 {
        let c = if t == 1326 { (1.0, 0.1, 0.8) } else { (0.85, 0.1, 0.8) };
        return light(e, (center.x as i32 / 16, center.y as i32 / 16), c);
    }
    if let Some((only_dry, c)) = right_edge(t, x) {
        if dry || !only_dry {
            light(e, right, c);
        }
        return;
    }
    let (width, height) = (w.width as f32, w.height as f32);
    if t == 75 {
        light(e, right, (0.8, 0.7, 0.1));
        if w.time_since_item_spawned % 12 == 0 {
            sparkle(e, center, height * 0.2f32, width, height * 0.6f32, 228);
        }
    } else if BOSS_BAG.get(t) != 0 {
        light(e, right, (0.4, 0.4, 0.4));
        if w.time_since_item_spawned % 12 == 0 {
            let d = sparkle(e, center, height * -0.1f32, width * 0.6f32, height * 0.6f32, 279);
            e.dust_set(d, dustf::ALPHA, 0);
        }
    }
}

/// `WorldItem.ShimmerEffect(position)`.
pub fn shimmer_effect(e: &mut impl HitEnv, x: f32, y: f32, net_mode: i32) {
    if net_mode == 2 {
        e.call_with(call::SHIMMER_MESSAGE, &mut [bits(x), bits(y)]);
        return;
    }
    e.call_with(call::SHIMMER_SOUND, &mut [x as i32, y as i32]);
    for _ in 0..20 {
        let d = e.new_dust(false, (x, y), 1, 1, 309, 0.0, 0.0, 0, DEFAULT, 1.0);
        let scale = float(e.dust_get(d, dustf::SCALE)) * 1.2f32;
        e.dust_set(d, dustf::SCALE, bits(scale));
        let c = match e.rand_next(6) {
            0 => rgb(255, 255, 210),
            1 => rgb(190, 245, 255),
            2 => rgb(255, 150, 255),
            _ => rgb(190, 175, 255),
        };
        e.dust_set(d, dustf::COLOR, c as i32);
    }
}

/// `Main.ReforgeItemInReforgeSlot` after the coins are paid: the roll, the popup, the sound and the best roll's particles.
/// `center` is `LocalPlayer.MountedCenter`.
pub fn reforge(e: &mut impl HitEnv, center: (f32, f32), grav_dir: f32) {
    let best = e.call_with(call::REFORGE_ROLL, &mut []) != 0;
    e.call_with(call::REFORGE_POPUP, &mut [best as i32]);
    e.call_with(call::REFORGE_SOUND, &mut [best as i32]);
    if !best {
        return;
    }
    let circle = |e: &mut dyn FnMut() -> f32, r: f32| {
        let angle = 0f32 + crate::npc_hit::PI * 2f32 * e();
        let (ux, uy) = ((angle as f64).cos() as f32, (angle as f64).sin() as f32);
        let f = e();
        (ux * r * f, uy * r * f)
    };
    let head = (center.0 + 0f32, center.1 + -16f32 * grav_dir);
    for (base, r) in [((48f32, 0f32), 16f32), ((0f32, 16f32), 5f32)] {
        let c = circle(&mut || e.rand_double() as f32, r);
        e.call_with(call::REFORGE_PARTICLE, &mut [0, bits(head.0), bits(head.1), bits(base.0 + c.0), bits(base.1 + c.1)]);
    }
    for _ in 0..3 {
        let c = circle(&mut || e.rand_double() as f32, 16f32);
        e.call_with(call::REFORGE_PARTICLE, &mut [1, bits(center.0 + c.0), bits(center.1 + c.1), 0, 0]);
    }
}
