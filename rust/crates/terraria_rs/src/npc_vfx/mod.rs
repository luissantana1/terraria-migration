//! Plan 72, 10b-10c and 10b-10d: the per-tick effects of `NPC.UpdateNPC` and the `NPCLoot` wrapper, native: `UpdateNPC_BuffApplyVFX` (pristine
//! NPC.cs 92444), `UpdateNPC_TeleportVisuals` (93497), `UpdateNPC_CritterSounds` (93546), `UpdateNPC_CastLights` (93651), `IdleSounds` (91349),
//! `UpdateAltTexture` with `MakeTransitionEffectsForTextureChanges` (91484) and `NPCLoot` (79794). `TryPortalJumping` and `CheckDialogue` are only
//! a condition around a managed helper: `npc/update/u1_body.rs` tests it and calls the helper.
//!
//! The managed game stays behind [`HitEnv`] (the HitEffect frame, `npc_hit`): `Main.rand`, the dust and gore spawns and their fields; the extra
//! calls of these methods (lights, particles, `GetShimmered`, the loot helpers) are [`vcall`] codes. The NPC's extra fields are a second snapshot
//! ([`VfxCtx`]).

pub mod ffi;

use crate::npc_hit::*;

/// The fields the methods read besides [`HitNpc`], as the host packs them (`NpcVfxCtx` in `NpcVfxBridge.cs`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VfxCtx {
    /// [`buff`] bits.
    pub buffs: i32,
    /// [`vflag`] bits.
    pub flags: i32,
    pub shimmer_transparency: f32,
    pub teleport_time: f32,
    pub teleport_style: i32,
    pub last_portal_color_index: i32,
    pub net_offset_x: f32,
    pub net_offset_y: f32,
    pub town_npc_variation_index: i32,
    /// `Main.mouseTextColor`.
    pub mouse_text_color: i32,
    /// `Main.moonPhase`.
    pub moon_phase: i32,
    /// `NPCID.Sets.StatueSpawnedDropRarity[type]`.
    pub statue_rarity: f32,
    /// `Main.time`.
    pub time: f64,
    /// `Main.worldSurface`.
    pub world_surface: f64,
    /// `Main.timeForVisualEffects`.
    pub visual_time: f64,
}

/// Bits of [`VfxCtx::buffs`].
pub mod buff {
    pub const EEL_WHIP: i32 = 1;
    pub const BLUE_LIGHTNING: i32 = 1 << 1;
    pub const RED_LIGHTNING: i32 = 1 << 2;
    pub const SCYTHE_WHIP: i32 = 1 << 3;
    pub const POISONED: i32 = 1 << 4;
    pub const VENOM: i32 = 1 << 5;
    pub const CHLOROPHYTE_SPORE: i32 = 1 << 6;
    pub const POTENT_ACID: i32 = 1 << 7;
    /// `bleeding || hemorrhage`.
    pub const BLEEDING: i32 = 1 << 8;
    pub const SHADOW_FLAME: i32 = 1 << 9;
    pub const ON_FIRE: i32 = 1 << 10;
    pub const ON_FIRE3: i32 = 1 << 11;
    pub const DAYBREAK: i32 = 1 << 12;
    pub const BETSYS_CURSE: i32 = 1 << 13;
    pub const OILED: i32 = 1 << 14;
    pub const DRYAD_WARD: i32 = 1 << 15;
    pub const DRYAD_BANE: i32 = 1 << 16;
    pub const LOVE_STRUCK: i32 = 1 << 17;
    pub const STINKY: i32 = 1 << 18;
    pub const DRIPPING: i32 = 1 << 19;
    pub const TIPSY: i32 = 1 << 20;
    pub const DRIPPING_SLIME: i32 = 1 << 21;
    pub const DRIPPING_SPARKLE_SLIME: i32 = 1 << 22;
    pub const ON_FROST_BURN: i32 = 1 << 23;
    pub const ON_FROST_BURN2: i32 = 1 << 24;
    pub const ON_FIRE2: i32 = 1 << 25;
}

/// Bits of [`VfxCtx::flags`]; [`vflag::LOOT`] also the answer of [`vcall::LOOT_FLAGS`].
pub mod vflag {
    pub const CAN_DISPLAY_BUFFS: i32 = 1;
    pub const SHIMMERING: i32 = 1 << 1;
    pub const JUST_HIT: i32 = 1 << 2;
    /// `buffImmune[353]`.
    pub const SHIMMER_IMMUNE: i32 = 1 << 3;
    pub const DAY_TIME: i32 = 1 << 4;
    pub const BLOOD_MOON: i32 = 1 << 5;
    /// `BirthdayParty.PartyIsUp`.
    pub const PARTY_IS_UP: i32 = 1 << 6;
    pub const FORCE_PARTY_HAT: i32 = 1 << 7;
    pub const SPAWNED_FROM_STATUE: i32 = 1 << 8;
    /// `NPCID.Sets.NoEarlymodeLootWhenSpawnedFromStatue[type]`.
    pub const NO_EARLY_STATUE_LOOT: i32 = 1 << 9;
    pub const HARD_MODE: i32 = 1 << 10;
    /// `Main.isThereAWorldSurface`.
    pub const WORLD_SURFACE: i32 = 1 << 11;
    pub const DOWNED_BOSS3: i32 = 1 << 12;
    /// `Main.onlyShimmerOceanWorlds`.
    pub const ONLY_SHIMMER_OCEAN: i32 = 1 << 13;
    /// `downedMechBoss1 && downedMechBoss2 && downedMechBoss3`.
    pub const ALL_MECHS: i32 = 1 << 14;
    /// `SpecialSeedFeatures.Mechdusa`.
    pub const MECHDUSA: i32 = 1 << 15;
    pub const NO_ALTARS: i32 = 1 << 16;
    pub const NO_DUNGEON: i32 = 1 << 17;
    pub const NO_HELLFORGE: i32 = 1 << 18;
    pub const NO_TEMPLE: i32 = 1 << 19;
    /// `WorldGen.Skyblock.lowTiles`.
    pub const LOW_TILES: i32 = 1 << 20;
}

/// The managed calls of these methods, beyond `npc_hit::call` ([`HitEnv::call_with`]).
pub mod vcall {
    /// `Lighting.AddLight(i0, i1, f2, f3, f4)`.
    pub const ADD_LIGHT: i32 = 100;
    /// `Lighting.AddLight(new Vector2(f0, f1), f2, f3, f4)`.
    pub const ADD_LIGHT_AT: i32 = 101;
    /// `Lighting.GetColor(i0, i1)`: packed.
    pub const GET_COLOR: i32 = 102;
    /// `ParticleOrchestrator.RequestParticleSpawn(clientOnly: true, kind i0, { MovementVector (f1, f2), PositionInWorld (f3, f4), UniqueInfoPiece i5 })`.
    pub const PARTICLE: i32 = 103;
    /// `GetShimmered()`.
    pub const GET_SHIMMERED: i32 = 104;
    /// `Main.dust[i0].customData = 0`.
    pub const DUST_CUSTOM_DATA_ZERO: i32 = 105;
    /// `Main.gore[i0].sticky = false`.
    pub const GORE_NOT_STICKY: i32 = 106;
    /// `shimmerTransparency = f0`.
    pub const SET_SHIMMER: i32 = 107;
    /// `shimmerTransparency` (bits), and `netOffset` out in f0, f1.
    pub const GET_SHIMMER: i32 = 108;
    /// `teleportTime = f0`.
    pub const SET_TELEPORT_TIME: i32 = 109;
    /// `altTexture = i0`.
    pub const SET_ALT_TEXTURE: i32 = 110;
    /// `Player.FindClosest(position, width, height)`.
    pub const FIND_CLOSEST: i32 = 111;
    /// The [`super::vflag`] bits as they are now.
    pub const LOOT_FLAGS: i32 = 112;
    /// `NPC.AnyNPCs(i0)`.
    pub const ANY_NPCS: i32 = 113;
    /// One of [`super::loot`] (i0), with the closest player i1.
    pub const LOOT: i32 = 114;
}

/// The helpers `NPCLoot` calls ([`vcall::LOOT`]).
pub mod loot {
    pub const COUNT_KILL_FOR_ACHIEVEMENTS: i32 = 0;
    pub const WERE_THERE_ANY_INTERACTIONS: i32 = 1;
    pub const VALID_FOR_KILL_CREDIT: i32 = 2;
    /// `Main.BestiaryTracker.Kills.RegisterKill(this)`.
    pub const REGISTER_KILL: i32 = 3;
    pub const COUNT_KILL_FOR_BANNERS: i32 = 4;
    pub const ANY_INTERACTIONS: i32 = 5;
    pub const DEATH_EVENTS_BEFORE_LOOT: i32 = 6;
    pub const DROP_ITEMS: i32 = 7;
    pub const DEATH_EVENTS: i32 = 8;
    /// `AchievementsHelper.NotifyProgressionEvent(31)`.
    pub const NOTIFY_MECHDUSA: i32 = 9;
    /// The `Lang.misc[32]` broadcast in `ChatColors.World`.
    pub const BROADCAST_MECHS_DOWN: i32 = 10;
    pub const DROP_ALTAR: i32 = 11;
    pub const DROP_DUNGEON: i32 = 12;
    pub const DROP_HELLFORGE: i32 = 13;
    pub const DROP_LIHZAHRD: i32 = 14;
    pub const DROP_TEMPLE_TRAPS: i32 = 15;
    pub const DROP_MONEY: i32 = 16;
    pub const DROP_HEALS: i32 = 17;
}

/// Particle kinds of [`vcall::PARTICLE`].
const BLUE_LIGHTNING_SMALL: i32 = 0;
const RED_LIGHTNING_SMALL: i32 = 1;
const BLACK_LIGHTNING_SMALL: i32 = 2;

/// The ported methods, as the bridge names them.
pub mod method {
    pub const BUFF_APPLY_VFX: i32 = 0;
    pub const TELEPORT_VISUALS: i32 = 1;
    pub const CRITTER_SOUNDS: i32 = 2;
    pub const CAST_LIGHTS: i32 = 3;
    pub const IDLE_SOUNDS: i32 = 4;
    pub const UPDATE_ALT_TEXTURE: i32 = 5;
    pub const NPC_LOOT: i32 = 6;
}

/// Runs one [`method`]; false for an unknown one.
pub fn run(e: &mut impl HitEnv, x: &VfxCtx, which: i32) -> bool {
    match which {
        method::BUFF_APPLY_VFX => buff_apply_vfx(e, x),
        method::TELEPORT_VISUALS => teleport_visuals(e, x),
        method::CRITTER_SOUNDS => critter_sounds(e, x),
        method::CAST_LIGHTS => cast_lights(e, x),
        method::IDLE_SOUNDS => idle_sounds(e, x),
        method::UPDATE_ALT_TEXTURE => update_alt_texture(e, x),
        method::NPC_LOOT => npc_loot(e, x),
        _ => return false,
    }
    true
}

fn add_light(e: &mut impl HitEnv, i: i32, j: i32, r: f32, g: f32, b: f32) {
    e.call_with(vcall::ADD_LIGHT, &mut [i, j, bits(r), bits(g), bits(b)]);
}

/// `SoundEngine.PlaySound(ty, (int)position.X, (int)position.Y, style)` (the default style is 1).
fn sound(e: &mut impl HitEnv, ty: i32, style: i32) {
    let n = e.n();
    e.call_with(call::PLAY_SOUND, &mut [ty, cs_int(n.pos_x), cs_int(n.pos_y), style]);
}

/// `position = to`; a value with the same bits is not written.
fn move_to(e: &mut impl HitEnv, to: V2) {
    let n = e.n();
    if bits(to.0) != bits(n.pos_x) || bits(to.1) != bits(n.pos_y) {
        e.set_npc_pos(n.who, to);
    }
}

fn dust_vel_y_add(e: &mut impl HitEnv, d: i32, v: f32) {
    let y = e.dust_f(d, dustf::VEL_Y);
    e.set_dust_f(d, dustf::VEL_Y, y + v);
}

fn lightning(e: &mut impl HitEnv, kind: i32, info: u32) {
    let m = e.next_vector2_circular(1.0, 1.0);
    let n = e.n();
    let x = cs_int(n.pos_x) as f32 + e.next_float() * n.width as f32;
    let y = cs_int(n.pos_y) as f32 + e.next_float() * n.height as f32;
    e.call_with(vcall::PARTICLE, &mut [kind, bits(m.0), bits(m.1), bits(x), bits(y), info as i32]);
}

/// The chlorophyte spore and shadow flame dust.
fn spore(e: &mut impl HitEnv, ty: i32) {
    if e.rand_next(5) < 4 {
        let n = e.n();
        let d = e.new_dust(true, (n.pos_x - 2.0, n.pos_y - 2.0), n.width + 4, n.height + 4, ty, n.vel_x * 0.4, n.vel_y * 0.4, 180, DEFAULT, 1.95);
        e.set_no_gravity(d, true);
        let v = mul(e.dust_vel(d), 0.75);
        e.set_dust_vel(d, (v.0 * 0.75, v.1 - 1.0));
        if e.rand_next(4) == 0 {
            e.set_no_gravity(d, false);
            e.dust_scale_mul(d, 0.5);
        }
    }
}

/// The burning debuffs' dust and light.
fn flame(e: &mut impl HitEnv, ty: i32, speed: f32, custom_data: bool, light: (f32, f32, f32)) {
    let n = e.n();
    if e.rand_next(4) < 3 {
        let d = e.new_dust(true, (n.pos_x - 2.0, n.pos_y - 2.0), n.width + 4, n.height + 4, ty, n.vel_x * 0.4, n.vel_y * 0.4, 100, DEFAULT, 3.5);
        e.set_no_gravity(d, true);
        e.dust_vel_mul(d, speed);
        dust_vel_y_add(e, d, -0.5);
        if e.rand_next(4) == 0 {
            e.set_no_gravity(d, false);
            e.dust_scale_mul(d, 0.5);
        }
        if custom_data {
            e.call_with(vcall::DUST_CUSTOM_DATA_ZERO, &mut [d]);
        }
    }
    burn_light(e, light);
}

fn burn_light(e: &mut impl HitEnv, c: (f32, f32, f32)) {
    let n = e.n();
    add_light(e, cs_int(n.pos_x / 16.0), cs_int(n.pos_y / 16.0 + 1.0), c.0, c.1, c.2);
}

/// The dripping dust: `alpha += 25` twice at a half chance, no light, slowed, `velocity.Y += dy`, plus the NPC's velocity.
fn drip(e: &mut impl HitEnv, grow: (i32, i32), ty: i32, alpha: i32, color: Color, scale: f32, no_gravity: bool, dy: f32) {
    let n = e.n();
    let d = e.new_dust(true, (n.pos_x - 2.0, n.pos_y - 2.0), n.width + grow.0, n.height + grow.1, ty, 0.0, 0.0, alpha, color, scale);
    for _ in 0..2 {
        if e.rand_next(2) == 0 {
            let a = e.dust_get(d, dustf::ALPHA);
            e.set_dust_alpha(d, a + 25);
        }
    }
    e.dust_set(d, dustf::NO_LIGHT, 1);
    if no_gravity {
        e.set_no_gravity(d, true);
    }
    let v = mul(e.dust_vel(d), 0.2);
    e.set_dust_vel(d, add((v.0, v.1 + dy), n.vel()));
}

/// `NPC.UpdateNPC_BuffApplyVFX()` (pristine NPC.cs 92444).
pub fn buff_apply_vfx(e: &mut impl HitEnv, x: &VfxCtx) {
    if x.flags & vflag::CAN_DISPLAY_BUFFS == 0 {
        return;
    }
    let on = |b: i32| x.buffs & b != 0;
    let mut offset = (x.net_offset_x, x.net_offset_y);
    move_to(e, add(e.n().pos(), offset));
    if on(buff::EEL_WHIP) && e.rand_next(10) == 0 {
        lightning(e, BLUE_LIGHTNING_SMALL, 0);
    }
    if on(buff::BLUE_LIGHTNING) && e.rand_next(10) == 0 {
        lightning(e, BLUE_LIGHTNING_SMALL, 0);
    }
    if on(buff::RED_LIGHTNING) && e.rand_next(10) == 0 {
        // Projectile.GetLightningColor(1122).
        lightning(e, RED_LIGHTNING_SMALL, rgb(255, 60, 60));
    }
    if on(buff::SCYTHE_WHIP) && e.rand_next(3) == 0 {
        lightning(e, BLACK_LIGHTNING_SMALL, 0);
    }
    if on(buff::POISONED) && e.rand_next(30) == 0 {
        let d = e.dust_direct(46, 0.0, 0.0, 120, DEFAULT, 0.2);
        e.set_no_gravity(d, true);
        e.set_dust_fade_in(d, 1.9);
    }
    if on(buff::VENOM) && e.rand_next(10) == 0 {
        let d = e.dust_direct(171, 0.0, 0.0, 100, DEFAULT, 0.5);
        e.set_no_gravity(d, true);
        e.set_dust_fade_in(d, 1.5);
    }
    if on(buff::CHLOROPHYTE_SPORE) {
        spore(e, 157);
    }
    if on(buff::POTENT_ACID) && e.rand_next(2) == 0 {
        let d = e.dust_direct(171, 0.0, 0.0, 100, DEFAULT, 0.5);
        e.set_no_gravity(d, true);
        e.set_dust_fade_in(d, 1.5);
    }
    if on(buff::BLEEDING) && e.rand_next(2) == 0 {
        let d = e.dust_direct(5, 0.0, 0.0, 0, DEFAULT, 1.0);
        dust_vel_y_add(e, d, 0.5);
        e.dust_vel_mul(d, 0.35);
    }
    if on(buff::SHADOW_FLAME) {
        spore(e, 27);
    }
    const FIRE: (f32, f32, f32) = (1.0, 0.3, 0.1);
    const FROST: (f32, f32, f32) = (0.1, 0.6, 1.0);
    if on(buff::ON_FIRE) {
        flame(e, 6, 1.8, false, FIRE);
    }
    if on(buff::ON_FIRE3) {
        flame(e, 6, 1.8, true, FIRE);
    }
    if on(buff::DAYBREAK) {
        flame(e, 158, 2.8, false, FIRE);
    }
    if on(buff::BETSYS_CURSE) {
        if e.rand_next(4) < 3 {
            let n = e.n();
            let d = e.new_dust(true, (n.pos_x - 2.0, n.pos_y - 2.0), n.width + 4, n.height + 4, 55, n.vel_x * 0.4, n.vel_y * 0.4, 100, DEFAULT, 3.5);
            let v = mul(e.dust_vel(d), 2.8);
            e.set_no_gravity(d, false);
            e.set_dust_scale(d, 0.9);
            e.set_dust_color(d, rgba(0, 0, 180, 255));
            e.set_dust_vel(d, mul((v.0, v.1 - 1.5), 0.2));
        }
        burn_light(e, (0.6, 0.1, 0.9));
    }
    if on(buff::OILED) && e.rand_next(3) != 0 && e.rand_next(2) == 0 {
        drip(e, (4, 2), 4, 175, rgba(0, 0, 0, 250), 1.4, false, 0.2);
    }
    if on(buff::DRYAD_WARD) && e.npc().vel_x != 0.0 && e.rand_next(4) == 0 {
        let n = e.n();
        let d = e.new_dust(true, (n.pos_x - 2.0, n.pos_y + n.height as f32 - 2.0), n.width + 4, 4, 163, n.vel_x * 0.4, n.vel_y * 0.4, 100, DEFAULT, 1.5);
        e.set_no_gravity(d, true);
        e.dust_set(d, dustf::NO_LIGHT, 1);
        e.dust_vel_mul(d, 0.0);
    }
    if on(buff::DRYAD_BANE) && e.rand_next(4) == 0 {
        let n = e.n();
        let d = e.new_dust(true, (n.pos_x - 2.0, n.pos_y), n.width + 4, n.height, 163, n.vel_x * 0.4, n.vel_y * 0.4, 100, DEFAULT, 1.5);
        e.set_no_gravity(d, true);
        let k = (e.next_float() * 4.0 - 2.0, 0.0);
        let v = e.dust_vel(d);
        e.set_dust_vel(d, vmul(v, k));
        e.dust_set(d, dustf::NO_LIGHT, 1);
    }
    if on(buff::LOVE_STRUCK) && e.rand_next(5) == 0 {
        let v = (e.rand_range(-10, 11) as f32, e.rand_range(-10, 11) as f32);
        let mut v = normalize(v);
        v.0 *= 0.66;
        let n = e.n();
        let at = add(n.pos(), (e.rand_next(n.width + 1) as f32, e.rand_next(n.height + 1) as f32));
        let v = mul(mul(v, e.rand_range(3, 6) as f32), 0.33);
        let scale = e.rand_range(40, 121) as f32 * 0.01;
        let g = e.gore(at, v, 331, scale);
        e.call_with(vcall::GORE_NOT_STICKY, &mut [g]);
        let v = mul(e.gore_vel(g), 0.4);
        e.set_gore_vel(g, (v.0, v.1 - 0.6));
    }
    if on(buff::STINKY) && e.rand_next(5) == 0 {
        let v = (e.rand_range(-10, 11) as f32, e.rand_range(-10, 11) as f32);
        let mut v = normalize(v);
        v.0 *= 0.66;
        v.1 = v.1.abs();
        let v = mul(mul(v, e.rand_range(3, 5) as f32), 0.25);
        let d = e.dust_direct(188, v.0, v.1 * 0.5, 100, DEFAULT, 1.5);
        e.dust_vel_mul(d, 0.1);
        dust_vel_y_add(e, d, -0.5);
    }
    if on(buff::DRIPPING) && e.rand_next(4) != 0 {
        if e.rand_next(2) == 0 {
            drip(e, (4, 2), 211, 50, DEFAULT, 0.8, false, 0.2);
        } else {
            drip(e, (8, 8), 211, 50, DEFAULT, 1.1, true, 1.0);
        }
    }
    if on(buff::TIPSY) && e.rand_next(4) == 0 && e.rand_next(2) == 0 {
        drip(e, (4, 2), 4, 75, rgba(245, 200, 30, 155), 0.9, false, 0.2);
    }
    if on(buff::DRIPPING_SLIME) && e.rand_next(4) != 0 && e.rand_next(2) == 0 {
        drip(e, (4, 2), 4, 175, rgba(0, 80, 255, 100), 1.4, false, 0.2);
    }
    if on(buff::DRIPPING_SPARKLE_SLIME) && e.rand_next(4) != 0 && e.rand_next(2) == 0 {
        drip(e, (4, 2), 243, 150, DEFAULT, 1.0, false, 0.2);
    }
    if on(buff::ON_FROST_BURN) {
        flame(e, 135, 1.8, false, FROST);
    }
    if on(buff::ON_FROST_BURN2) {
        flame(e, 135, 1.8, false, FROST);
    }
    if on(buff::ON_FIRE2) {
        flame(e, 75, 1.8, false, FIRE);
    }
    let mut t = x.shimmer_transparency;
    if x.flags & vflag::SHIMMERING != 0 {
        t += 0.01;
        if e.npc().net_mode != 1 && t as f64 > 0.9 {
            set_shimmer(e, t);
            e.call_with(vcall::GET_SHIMMERED, &mut []);
            // GetShimmered can transform the NPC: the transparency and the offset are read again.
            let mut io = [0; 2];
            t = float(e.call_with(vcall::GET_SHIMMER, &mut io));
            offset = (float(io[0]), float(io[1]));
        }
        if t > 1.0 {
            t = 1.0;
        }
        set_shimmer(e, t);
    } else if t > 0.0 {
        if x.flags & vflag::JUST_HIT != 0 {
            t -= 0.1;
        }
        t -= if x.flags & vflag::SHIMMER_IMMUNE != 0 { 0.015 } else { 0.001 };
        if t < 0.0 {
            t = 0.0;
        }
        set_shimmer(e, t);
    }
    move_to(e, sub(e.n().pos(), offset));
}

fn set_shimmer(e: &mut impl HitEnv, t: f32) {
    e.call_with(vcall::SET_SHIMMER, &mut [bits(t)]);
}

/// `PortalHelper.GetPortalColor(colorIndex)` (pristine PortalHelper.cs 375).
fn portal_color(index: i32, net_mode: i32) -> Color {
    let (player, portal) = (index / 2, index % 2);
    let c = if net_mode == 0 {
        if portal != 0 {
            hsl_to_rgb(0.52, 1.0, 0.6)
        } else {
            hsl_to_rgb(0.12, 1.0, 0.5)
        }
    } else {
        let num = 0.08f32;
        hsl_to_rgb((0.5 + player as f32 * (num * 2.0) + portal as f32 * num) % 1.0, 1.0, 0.5)
    };
    with_alpha(c, 66)
}

/// `NPC.UpdateNPC_TeleportVisuals()` (pristine NPC.cs 93497).
pub fn teleport_visuals(e: &mut impl HitEnv, x: &VfxCtx) {
    let mut t = x.teleport_time;
    if !(t > 0.0) {
        return;
    }
    let n = e.n();
    match x.teleport_style {
        0 => {
            if e.rand_next(100) as f32 <= 100.0 * t * 2.0 {
                let d = e.dust_at((cs_int(n.pos_x) as f32, cs_int(n.pos_y) as f32), n.width, n.height, 159, 0.0, 0.0, 0, DEFAULT, 1.0);
                e.set_dust_scale(d, t * 1.5);
                e.set_no_gravity(d, true);
                e.dust_vel_mul(d, 1.1);
            }
        }
        4 | 12 => {
            t -= 0.02;
            if e.rand_next(100) as f32 <= 100.0 * t {
                let d = e.dust(263, 0.0, 0.0);
                let c = if x.teleport_style == 4 {
                    portal_color(x.last_portal_color_index, n.net_mode)
                } else {
                    crate::proj_burst::hsl_to_rgb((x.visual_time / 60.0) as f32 % 1.0, 1.0, 0.75, 0)
                };
                e.set_dust_color(d, c);
                e.dust_set(d, dustf::NO_LIGHT, 1);
                e.set_no_gravity(d, true);
                e.set_dust_scale(d, 1.2);
                e.set_dust_fade_in(d, 0.4);
            }
        }
        13 => t = 0.0,
        _ => {}
    }
    let t = if t - 0.005 > 0.0 { t - 0.005 } else { 0.0 };
    e.call_with(vcall::SET_TELEPORT_TIME, &mut [bits(t)]);
}

/// `NPC.UpdateNPC_CritterSounds()` (pristine NPC.cs 93546).
pub fn critter_sounds(e: &mut impl HitEnv, x: &VfxCtx) {
    let n = e.n();
    let day = x.flags & vflag::DAY_TIME != 0;
    if n.net_mode == 2 {
        return;
    }
    if (n.ty == 611 || n.ty == 689) && !day && e.rand_next(700) == 0 {
        sound(e, 46, 1);
    }
    if (602..=603).contains(&n.ty) && day && e.rand_next(1200) == 0 {
        sound(e, 44, 1);
    }
    match n.ty {
        362..=365 => {
            if day && e.rand_next(200) == 0 {
                sound(e, 30, 1);
            }
        }
        361 | 445 | 687 => {
            if (n.vel_x.abs() as f64) < 0.5 && (!day || n.pos_y as f64 > x.world_surface * 16.0) && e.rand_next(200) == 0 {
                sound(e, 31, 1);
            }
        }
        74 | 297 | 298 | 442 | 671..=675 => {
            if !day || !(x.time < 18000.0) || e.rand_next(400) != 0 {
                return;
            }
            match n.ty {
                74 => {
                    let style = if e.rand_next(3) != 0 { 14 } else { 18 };
                    sound(e, 32, style);
                }
                297 => sound(e, 32, 16),
                298 => {
                    let style = if e.rand_next(3) != 0 { 17 } else { 19 };
                    sound(e, 32, style);
                }
                674 | 675 => sound(e, 67, 1),
                671 | 672 => sound(e, 68, 1),
                673 => sound(e, 69, 1),
                _ => {
                    let style = [16, 17, 19, 14, 18][e.rand_next(5) as usize];
                    sound(e, 32, style);
                }
            }
        }
        300 | 447 | 610 => {
            if e.rand_next(1800) == 0 {
                sound(e, 33, 1);
            }
        }
        _ => {}
    }
}

/// The glow of the mushroom NPCs: `Main.rand.Next(28, 42) * 0.005f + (270 - Main.mouseTextColor) / 500f`.
fn glow(e: &mut impl HitEnv, x: &VfxCtx) -> f32 {
    let g = e.rand_range(28, 42) as f32 * 0.005;
    g + (270 - x.mouse_text_color) as f32 / 500.0
}

/// `NPC.UpdateNPC_CastLights()` (pristine NPC.cs 93651).
pub fn cast_lights(e: &mut impl HitEnv, x: &VfxCtx) {
    let ty = e.npc().ty;
    if ty >= 0 && coverage::is_gold_critter(ty) {
        let offset = (x.net_offset_x, x.net_offset_y);
        move_to(e, add(e.n().pos(), offset));
        let c = e.n().center();
        let color = e.call_with(vcall::GET_COLOR, &mut [cs_int(c.0) / 16, cs_int(c.1) / 16]) as u32;
        let (r, g, b) = (color as u8 as i32, (color >> 8) as u8 as i32, (color >> 16) as u8 as i32);
        let max = r.max(g).max(b);
        if max > 20 && e.rand_next(300) < max / 30 {
            let d = e.dust_full(43, 0.0, 0.0, 254, rgb(255, 255, 0), 0.5);
            e.dust_vel_mul(d, 0.0);
        }
        move_to(e, sub(e.n().pos(), offset));
    }
    let n = e.n();
    let c = n.center();
    let (cx, cy) = (cs_int(c.0) / 16, cs_int(c.1) / 16);
    match ty {
        160 => {
            let g = glow(e, x);
            let (mut r, gr, mut b) = (0.1f32, 0.3 + g / 2.0, 0.6 + g);
            if x.town_npc_variation_index == 1 {
                std::mem::swap(&mut r, &mut b);
            }
            add_light(e, cx, cy, r * 0.35, gr * 0.35, b * 0.35);
        }
        254..=261 | 634 | 635 => {
            let g = glow(e, x);
            let k = if ty == 634 { 0.65f32 } else { 0.35 };
            add_light(e, cx, cy, 0.1f32 * k, (0.3 + g / 2.0) * k, (0.6 + g) * k);
        }
        209 => {
            let g = glow(e, x);
            add_light(e, cx, cy, 0.1f32 * 0.35, (0.3 + g / 2.0) * 0.35, (0.4 + g / 2.0) * 0.35);
            if n.ai[0] == 12.0 {
                let top = n.top();
                e.call_with(vcall::ADD_LIGHT_AT, &mut [bits(top.0), bits(top.1), bits(0.3), bits(0.1), bits(0.1)]);
            }
        }
        44 => add_light(e, cs_int(n.pos_x + (n.width / 2) as f32) / 16, cs_int(n.pos_y + 4.0) / 16, 0.9, 0.75, 0.5),
        _ => {}
    }
}

/// `NPC.IdleSounds()` (pristine NPC.cs 91349): the odds and the styles of sound 29 per type (`lo..hi` drawn; `hi == lo`: `lo`, no draw).
/// No type is in two branches.
fn idle_sound(ty: i32) -> Option<(i32, i32, i32)> {
    Some(match ty {
        239 | 240 => (900, 24, 26),
        62 | 156 => (700, 26, 30),
        177 => (600, 30, 32),
        226 => (800, 32, 32),
        153 => (1000, 33, 33),
        63 | 64 | 103 => (1000, 34, 36),
        198 | 199 => (1000, 36, 38),
        170 | 171 | 180 => (600, 38, 41),
        250 => (700, 41, 44),
        580 | 582 | 508 => (800, 44, 44),
        581 | 509 => (800, 44, 47),
        494 => (600, 47, 47),
        467 => (700, 48, 50),
        468 => (700, 50, 53),
        288 => (400, 53, 55),
        524..=527 => (700, 55, 57),
        496 | 497 => (600, 57, 59),
        389 => (800, 59, 61),
        471 => (600, 61, 63),
        482 => (600, 63, 66),
        388 => (700, 66, 69),
        520 => (800, 69, 73),
        477 => (600, 73, 73),
        258 => (700, 74, 78),
        252 => (700, 78, 78),
        469 => (700, 79, 81),
        253 | 82 => (700, 81, 84),
        498..=506 => (600, 84, 86),
        391 => (700, 86, 87),
        _ => return None,
    })
}

/// Whether `NPC.IdleSounds()` can draw for the type.
pub fn has_idle_sound(ty: i32) -> bool {
    idle_sound(ty).is_some()
}

pub fn idle_sounds(e: &mut impl HitEnv, x: &VfxCtx) {
    if x.shimmer_transparency > 0.0 {
        return;
    }
    let n = e.n();
    let Some((odds, lo, hi)) = idle_sound(n.ty) else { return };
    if matches!(n.ty, 63 | 64 | 103) && !n.has(flag::WET) {
        return;
    }
    if e.rand_next(odds) == 0 {
        let style = if hi == lo { lo } else { e.rand_range(lo, hi) };
        sound(e, 29, style);
    }
}

/// `Utils.PoofOfSmoke(position)` (pristine Utils.cs 1113).
fn poof_of_smoke(e: &mut impl HitEnv, at: V2) {
    let burst = |e: &mut _| mul(vmul(rotation_vector(HitExt::next_float(e) * (PI * 2.0)), (2.0, 0.7)), 0.7);
    for _ in 0..e.rand_range(3, 7) {
        let v = burst(e);
        let ty = e.rand_range(11, 14);
        let g = e.gore(at, v, ty, 1.0);
        e.set_gore_f(g, goref::SCALE, 0.7);
        let v = mul(e.gore_vel(g), 0.5);
        e.set_gore_vel(g, v);
    }
    for _ in 0..10 {
        let d = e.dust_at(at, 14, 14, 16, 0.0, 0.0, 100, DEFAULT, 1.5);
        let p = add(e.dust_pos(d), (5.0, 5.0));
        e.set_dust_pos(d, p);
        let v = burst(e);
        let k = 0.5 + 0.5 * e.next_float();
        e.set_dust_vel(d, mul(v, k));
    }
}

/// `NPC.UpdateAltTexture()` with `MakeTransitionEffectsForTextureChanges` (pristine NPC.cs 91484, 91510).
pub fn update_alt_texture(e: &mut impl HitEnv, x: &VfxCtx) {
    let n = e.n();
    if !n.has(flag::TOWN_NPC) {
        return;
    }
    let old = n.alt_texture;
    let forced = x.flags & vflag::FORCE_PARTY_HAT != 0;
    let mut alt = 0;
    if (x.flags & vflag::PARTY_IS_UP != 0 || forced) && !matches!(n.ty, 441 | 453 | 633) {
        alt = 1;
    }
    if n.ty == 633 {
        // ShouldBestiaryGirlBeLycantrope().
        let day = x.flags & vflag::DAY_TIME != 0;
        if !day && (x.flags & vflag::BLOOD_MOON != 0 || x.moon_phase == 0) {
            alt = 2;
        }
    }
    if alt != old {
        e.call_with(vcall::SET_ALT_TEXTURE, &mut [alt]);
    }
    if forced {
        return;
    }
    if old == 0 && alt == 1 {
        for _ in 0..20 {
            let ty = 139 + e.rand_next(4);
            e.dust_at(n.pos(), n.width, n.height / 4, ty, 0.0, -2.0, 0, DEFAULT, 1.0);
        }
    }
    if old == 1 && alt == 0 {
        poof_of_smoke(e, n.pos());
    }
    if n.ty == 633 && ((old == 0 && alt == 2) || (old == 2 && alt == 0)) {
        for _ in 0..20 {
            let d = e.dust_direct(262, 0.0, -2.0, 0, DEFAULT, 1.0);
            e.set_no_gravity(d, true);
            e.set_dust_scale(d, 2.0);
        }
    }
}

/// `NPC.NPCLoot()` (pristine NPC.cs 79794). The kill credit, the drop tables, the death events and the drops stay behind [`vcall::LOOT`].
pub fn npc_loot(e: &mut impl HitEnv, x: &VfxCtx) {
    let n = e.n();
    let has = |f: i32| x.flags & f != 0;
    if n.net_mode == 1
        || n.ty >= coverage::COUNT as i32
        || ((n.has(flag::GOOD_WORLD) || !has(vflag::WORLD_SURFACE))
            && !has(vflag::DOWNED_BOSS3)
            && !has(vflag::ONLY_SHIMMER_OCEAN)
            && matches!(n.ty, 31 | 294 | 296 | 295 | 32 | 34 | 71 | 693 | 694))
        || (n.ty == 32 && n.local_ai[3] == 1.0)
    {
        return;
    }
    let closest = e.call_with(vcall::FIND_CLOSEST, &mut []);
    let mut l = |e: &mut _, what: i32| HitEnv::call_with(e, vcall::LOOT, &mut [what, closest]);
    l(e, loot::COUNT_KILL_FOR_ACHIEVEMENTS);
    if l(e, loot::WERE_THERE_ANY_INTERACTIONS) != 0 {
        if l(e, loot::VALID_FOR_KILL_CREDIT) != 0 {
            l(e, loot::REGISTER_KILL);
        }
        l(e, loot::COUNT_KILL_FOR_BANNERS);
    }
    let now = e.call_with(vcall::LOOT_FLAGS, &mut []);
    if now & vflag::SPAWNED_FROM_STATUE != 0
        && ((now & vflag::NO_EARLY_STATUE_LOOT != 0 && now & vflag::HARD_MODE == 0)
            || (x.statue_rarity != -1.0 && (e.next_float() >= x.statue_rarity || l(e, loot::ANY_INTERACTIONS) == 0)))
    {
        return;
    }
    let had_all_mechs = now & vflag::ALL_MECHS != 0;
    l(e, loot::DEATH_EVENTS_BEFORE_LOOT);
    l(e, loot::DROP_ITEMS);
    l(e, loot::DEATH_EVENTS);
    // The death events change the downed flags, the hard mode and sometimes the NPC.
    let now = e.call_with(vcall::LOOT_FLAGS, &mut []);
    let is = |f: i32| now & f != 0;
    let ty = e.npc().ty;
    if is(vflag::MECHDUSA) && matches!(ty, 125..=127 | 134) {
        let gone = |e: &mut _, t: i32| ty == t || HitEnv::call_with(e, vcall::ANY_NPCS, &mut [t]) == 0;
        if gone(e, 127) & gone(e, 134) & gone(e, 126) & gone(e, 125) {
            l(e, loot::NOTIFY_MECHDUSA);
        }
    }
    if !had_all_mechs && is(vflag::ALL_MECHS) && is(vflag::HARD_MODE) {
        l(e, loot::BROADCAST_MECHS_DOWN);
    }
    if l(e, loot::VALID_FOR_KILL_CREDIT) != 0 {
        if ty == 4 && is(vflag::NO_ALTARS) {
            l(e, loot::DROP_ALTAR);
        }
        if matches!(ty, 13 | 14 | 15 | 266) && is(vflag::NO_DUNGEON) {
            l(e, loot::DROP_DUNGEON);
        }
        if ty == 35 && is(vflag::NO_HELLFORGE) {
            l(e, loot::DROP_HELLFORGE);
        }
        if ty == 262 && is(vflag::NO_TEMPLE) {
            l(e, loot::DROP_LIHZAHRD);
        }
        if ty == 245 && is(vflag::LOW_TILES) {
            l(e, loot::DROP_TEMPLE_TRAPS);
        }
    }
    l(e, loot::DROP_MONEY);
    l(e, loot::DROP_HEALS);
}
