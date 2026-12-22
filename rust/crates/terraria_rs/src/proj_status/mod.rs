//! Plan 72, 10b-9e: the projectile's hits on players, native. `Projectile.StatusPlayer` (pristine Projectile.cs 12124-12405),
//! `Projectile.StatusPvP` (11762-12020), `Projectile.ApplyBuffTo` (12407-12414), `Projectile.SelfHurtPlayers` (15106-15146) and
//! `Main.DamageVar` (Main.cs 67622-67649) with every `Main.rand` draw in vanilla's order.
//!
//! The managed game stays behind a small host interface ([`StatusEnv`], [`SelfHurtEnv`]): the shared random stream (`Main.rand`,
//! so the single stream and its order hold), `Player.AddBuff` on the target, `player.frozen` (read where vanilla reads it), and for
//! the self hurt `CanHitWithMeleeWeapon`, `Colliding`, `Player.Hurt`, the projectile's `direction` write, the trap source and the
//! achievement. The decisions, the buff table and the damage arithmetic are here.
//!
//! The other two methods of the 9e row are already native: `Player.Hurt` (player module) and `NPC.GetMeleeCollisionData`
//! (`npc/update/u8_contact.rs`; the managed copies only run in the C# fallback bodies of the dash and the NPC contact).

pub mod ffi;

/// The host side of `StatusPlayer`, `StatusPvP` and `ApplyBuffTo`.
pub trait StatusEnv {
    /// `Main.rand.Next(max)`.
    fn rand_next(&mut self, max: i32) -> i32;
    /// `Main.rand.Next(min, max)`.
    fn rand_range(&mut self, min: i32, max: i32) -> i32;
    /// The target's `frozen`.
    fn frozen(&mut self) -> bool;
    /// `player.AddBuff(buff, time)` on the target (the time after `ApplyBuffTo`'s trap halving).
    fn add_buff(&mut self, buff: i32, time: i32);
}

/// Flag bits of [`StatusCtx::flags`].
pub mod flag {
    /// `hostile`.
    pub const HOSTILE: u32 = 1;
    /// `trap`.
    pub const TRAP: u32 = 2;
    /// `melee`.
    pub const MELEE: u32 = 4;
    /// `ranged`.
    pub const RANGED: u32 = 8;
    /// `ProjectileID.Sets.IsAWhip[type]`.
    pub const WHIP: u32 = 16;
    /// `noEnchantments`.
    pub const NO_ENCHANTMENTS: u32 = 32;
    /// `Main.expertMode`.
    pub const EXPERT: u32 = 64;
    /// `Main.remixWorld`.
    pub const REMIX: u32 = 128;
    /// The target's `creativeGodMode`.
    pub const CREATIVE_GOD: u32 = 256;
    /// The target's `deadMansSweater`.
    pub const DEAD_MANS: u32 = 512;
    /// The owner's `frostBurn` (`Main.player[owner]`).
    pub const OWNER_FROST_BURN: u32 = 1024;
    /// The owner's `magmaStone`.
    pub const OWNER_MAGMA_STONE: u32 = 2048;
}

/// What `StatusPlayer` and `StatusPvP` read from the projectile, the target, the owner and the world. None of it changes during
/// the call (`AddBuff` writes only the target's buff arrays).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StatusCtx {
    /// The projectile's `type`.
    pub ty: i32,
    /// [`flag`] bits.
    pub flags: u32,
    /// The owner's `meleeEnchant` (a byte in vanilla).
    pub owner_melee_enchant: i32,
}

impl StatusCtx {
    fn has(&self, f: u32) -> bool {
        self.flags & f != 0
    }
}

/// `Projectile.ApplyBuffTo(player, buffType, buffTime)` (pristine 12407).
fn apply_buff(c: &StatusCtx, env: &mut impl StatusEnv, buff: i32, time: i32) {
    let mut time = time;
    if c.has(flag::TRAP) && c.has(flag::DEAD_MANS) {
        time /= 2;
    }
    env.add_buff(buff, time);
}

/// `Projectile.StatusPlayer(player)` (pristine 12124).
pub fn status_player(c: &StatusCtx, env: &mut impl StatusEnv) {
    if c.has(flag::CREATIVE_GOD) {
        return;
    }
    let t = c.ty;
    let hostile = c.has(flag::HOSTILE);
    let expert = c.has(flag::EXPERT);
    if t == 1078 {
        let v = env.rand_range(300, 600);
        apply_buff(c, env, 24, v);
    }
    if t == 285 {
        if env.rand_next(3) == 0 {
            apply_buff(c, env, 31, 180);
        } else {
            apply_buff(c, env, 31, 60);
        }
    }
    if t == 1117 {
        let v = 60 * env.rand_range(4, 8);
        apply_buff(c, env, 399, v);
    }
    if t == 1122 {
        let v = 60 * env.rand_range(4, 8);
        apply_buff(c, env, 400, v);
    }
    if t == 1048 {
        apply_buff(c, env, 20, 600);
        apply_buff(c, env, 120, 600);
    }
    if t == 669 && env.rand_next(20) == 0 {
        let v = 60 * env.rand_range(2, 6);
        apply_buff(c, env, 31, v);
    }
    if t == 119 {
        apply_buff(c, env, 324, 240);
    }
    if t == 359 {
        apply_buff(c, env, 324, 420);
    }
    if t == 188 {
        apply_buff(c, env, 323, 1200);
    }
    if t == 472 {
        let v = env.rand_range(30, 150);
        apply_buff(c, env, 149, v);
    }
    if t == 961 {
        apply_buff(c, env, 47, 20);
    }
    if t == 467 {
        let v = env.rand_range(30, 150);
        apply_buff(c, env, 24, v);
    }
    if t == 581 {
        if expert {
            let v = env.rand_range(300, 540);
            apply_buff(c, env, 164, v);
        } else if env.rand_next(2) == 0 {
            let v = env.rand_range(360, 720);
            apply_buff(c, env, 164, v);
        }
    }
    if t == 687 {
        let v = 60 * env.rand_range(7, 11);
        apply_buff(c, env, 24, v);
    }
    if t == 258 && env.rand_next(2) == 0 {
        let v = 60 * env.rand_range(5, 8);
        apply_buff(c, env, 24, v);
    }
    if t == 572 && env.rand_next(3) != 0 {
        let v = env.rand_range(120, 240);
        apply_buff(c, env, 20, v);
    }
    if t == 276 {
        if expert {
            let v = env.rand_range(120, 540);
            apply_buff(c, env, 20, v);
        } else if env.rand_next(2) == 0 {
            let v = env.rand_range(180, 420);
            apply_buff(c, env, 20, v);
        }
    }
    if t == 436 && env.rand_next(5) >= 2 {
        apply_buff(c, env, 31, 300);
    }
    if t == 435 && env.rand_next(3) != 0 {
        apply_buff(c, env, 144, 300);
    }
    if t == 682 {
        apply_buff(c, env, 196, 300);
    }
    if t == 437 {
        let v = 60 * env.rand_range(4, 9);
        apply_buff(c, env, 144, v);
    }
    if t == 348 {
        if env.rand_next(2) == 0 {
            apply_buff(c, env, 46, 600);
        } else {
            apply_buff(c, env, 46, 300);
        }
        if env.rand_next(3) != 0 {
            if env.rand_next(16) == 0 {
                apply_buff(c, env, 47, 60);
            } else if env.rand_next(12) == 0 {
                apply_buff(c, env, 47, 40);
            } else if env.rand_next(8) == 0 {
                apply_buff(c, env, 47, 20);
            }
        }
    }
    if t == 349 {
        if env.rand_next(3) == 0 {
            apply_buff(c, env, 46, 600);
        } else if env.rand_next(2) == 0 {
            apply_buff(c, env, 46, 300);
        }
    }
    if (399..=402).contains(&t) && !hostile {
        let v = 60 * env.rand_range(3, 7);
        apply_buff(c, env, 24, v);
    }
    if t == 55 || t == 719 {
        if env.rand_next(3) == 0 {
            apply_buff(c, env, 20, 600);
        } else if expert {
            let v = env.rand_range(60, 300);
            apply_buff(c, env, 20, v);
        }
    }
    if t == 44 && env.rand_next(3) == 0 {
        apply_buff(c, env, 22, 900);
    }
    if t == 293 {
        let v = 60 * env.rand_range(2, 7);
        apply_buff(c, env, 80, v);
    }
    if t == 299 {
        apply_buff(c, env, 23, 240);
    }
    if t == 82 && env.rand_next(3) == 0 {
        apply_buff(c, env, 24, 420);
    }
    if t == 285 && !hostile {
        if env.rand_next(3) == 0 {
            apply_buff(c, env, 31, 180);
        } else {
            apply_buff(c, env, 31, 60);
        }
    }
    if t == 96 || t == 101 {
        if env.rand_next(6) == 0 {
            apply_buff(c, env, 39, 180);
        } else if env.rand_next(4) == 0 {
            apply_buff(c, env, 39, 180);
        } else if env.rand_next(2) == 0 {
            apply_buff(c, env, 39, 120);
        }
    } else if t == 288 {
        apply_buff(c, env, 69, 900);
    } else if t == 253 && !hostile {
        apply_buff(c, env, 324, 600);
    }
    if t == 291 || t == 292 {
        let v = 60 * env.rand_range(8, 16);
        apply_buff(c, env, 24, v);
    }
    if t == 98 || t == 1073 {
        apply_buff(c, env, 20, 600);
    }
    if t == 1053 {
        apply_buff(c, env, 24, 300);
    }
    if t == 184 {
        apply_buff(c, env, 20, 900);
    }
    if t == 980 {
        apply_buff(c, env, 70, 300);
    }
    if t == 290 {
        let v = 60 * env.rand_range(5, 16);
        apply_buff(c, env, 32, v);
    }
    if t == 174 {
        apply_buff(c, env, 46, 1200);
        if !env.frozen() && env.rand_next(20) == 0 {
            apply_buff(c, env, 47, 90);
        } else if !env.frozen() && expert && env.rand_next(20) == 0 {
            apply_buff(c, env, 47, 60);
        }
    }
    if t == 257 {
        apply_buff(c, env, 46, 2700);
        if !env.frozen() && env.rand_next(5) == 0 {
            apply_buff(c, env, 47, 60);
        }
    }
    if t == 177 {
        apply_buff(c, env, 46, 1500);
        if !env.frozen() && env.rand_next(10) == 0 {
            let v = env.rand_range(30, 120);
            apply_buff(c, env, 47, v);
        }
    }
    if t == 128 && env.rand_next(3) == 0 {
        apply_buff(c, env, 44, 360);
    }
    if t == 176 {
        if env.rand_next(4) == 0 {
            apply_buff(c, env, 20, 1200);
        } else if env.rand_next(2) == 0 {
            apply_buff(c, env, 20, 300);
        }
    }
}

/// `Projectile.StatusPvP(i)` (pristine 11762); the target is `Main.player[i]`, the owner `Main.player[owner]`.
pub fn status_pvp(c: &StatusCtx, env: &mut impl StatusEnv) {
    let t = c.ty;
    let melee = c.has(flag::MELEE);
    let no_ench = c.has(flag::NO_ENCHANTMENTS);
    if (melee || c.has(flag::WHIP)) && c.owner_melee_enchant > 0 && !no_ench {
        let e = c.owner_melee_enchant;
        if e == 1 {
            let v = 60 * env.rand_range(5, 10);
            apply_buff(c, env, 70, v);
        }
        if e == 2 {
            let v = 60 * env.rand_range(3, 7);
            apply_buff(c, env, 39, v);
        }
        if e == 3 {
            let v = 60 * env.rand_range(3, 7);
            apply_buff(c, env, 24, v);
        }
        if e == 5 {
            let v = 60 * env.rand_range(10, 20);
            apply_buff(c, env, 69, v);
        }
        if e == 6 {
            let v = 60 * env.rand_range(1, 4);
            apply_buff(c, env, 31, v);
        }
        if e == 8 {
            let v = 60 * env.rand_range(5, 10);
            apply_buff(c, env, 20, v);
        }
    }
    if t == 1083 {
        let v = 60 * env.rand_range(4, 7);
        apply_buff(c, env, 30, v);
    }
    if t == 285 {
        if env.rand_next(3) == 0 {
            apply_buff(c, env, 31, 180);
        } else {
            apply_buff(c, env, 31, 60);
        }
    }
    if t == 669 && env.rand_next(20) == 0 {
        let v = 60 * env.rand_range(2, 6);
        apply_buff(c, env, 31, v);
    }
    if t == 182 {
        let v = 60 * env.rand_range(8, 13);
        apply_buff(c, env, 30, v);
    }
    if t == 190 {
        let v = 60 * env.rand_range(4, 7);
        apply_buff(c, env, 30, v);
    }
    if t == 301 {
        let v = 60 * env.rand_range(10, 21);
        apply_buff(c, env, 36, v);
    }
    if t == 383 && env.rand_next(3) == 0 {
        let v = 60 * ((env.rand_range(10, 21) as f64 * 0.1) as i32);
        apply_buff(c, env, 31, v);
    }
    if t == 262 && env.rand_next(3) == 0 {
        let v = 60 * ((env.rand_range(10, 21) as f64 * 0.1) as i32);
        apply_buff(c, env, 31, v);
    }
    if t == 23 {
        let v = 60 * env.rand_range(8, 13);
        apply_buff(c, env, 30, v);
    }
    if t == 320 {
        let v = 60 * env.rand_range(3, 6);
        apply_buff(c, env, 30, v);
    }
    if t == 1048 {
        apply_buff(c, env, 20, 600);
        apply_buff(c, env, 120, 600);
    }
    if t == 978 {
        apply_buff(c, env, 24, 180);
    }
    if t == 295 || t == 296 {
        let v = 60 * env.rand_range(8, 16);
        apply_buff(c, env, 323, v);
    }
    if (399..=402).contains(&t) {
        let v = 60 * env.rand_range(3, 7);
        apply_buff(c, env, 24, v);
    }
    if t == 478 || t == 480 {
        let v = 60 * env.rand_range(3, 7);
        apply_buff(c, env, 39, v);
    }
    if (melee || c.has(flag::RANGED)) && c.has(flag::OWNER_FROST_BURN) && !no_ench {
        let v = 60 * env.rand_range(1, 8);
        apply_buff(c, env, 324, v);
    }
    if melee && c.has(flag::OWNER_MAGMA_STONE) && !no_ench {
        if env.rand_next(4) == 0 {
            apply_buff(c, env, 24, 360);
        } else if env.rand_next(2) == 0 {
            apply_buff(c, env, 24, 240);
        } else {
            apply_buff(c, env, 24, 120);
        }
    }
    if t == 2 && env.rand_next(3) == 0 {
        apply_buff(c, env, 24, 180);
    }
    if t == 172 {
        if env.rand_next(3) == 0 {
            apply_buff(c, env, 44, 240);
        }
    } else if t == 15 {
        let buff = if c.has(flag::REMIX) { 323 } else { 24 };
        if env.rand_next(2) == 0 {
            apply_buff(c, env, buff, 300);
        }
    } else if t == 253 {
        if env.rand_next(2) == 0 {
            apply_buff(c, env, 44, 480);
        }
    } else if t == 19 {
        if env.rand_next(5) == 0 {
            apply_buff(c, env, 24, 180);
        }
    } else if t == 113 {
        if env.rand_next(5) == 0 {
            apply_buff(c, env, 44, 180);
        }
    } else if t == 33 {
        if env.rand_next(5) == 0 {
            apply_buff(c, env, 20, 420);
        }
    } else if t == 976 {
        if env.rand_next(4) == 0 {
            apply_buff(c, env, 20, 420);
        }
    } else if t == 34 {
        if env.rand_next(2) == 0 {
            apply_buff(c, env, 24, 240);
        }
    } else if t == 35 {
        if env.rand_next(4) == 0 {
            apply_buff(c, env, 24, 180);
        }
    } else if t == 54 {
        if env.rand_next(2) == 0 {
            apply_buff(c, env, 20, 600);
        }
    } else if t == 267 {
        if env.rand_next(3) == 0 {
            apply_buff(c, env, 20, 3600);
        } else {
            apply_buff(c, env, 20, 1800);
        }
    } else if t == 63 {
        if env.rand_next(3) != 0 {
            apply_buff(c, env, 31, 120);
        }
    } else if t == 85 {
        apply_buff(c, env, 24, 1200);
    } else if t == 95 || t == 103 || t == 104 || t == 482 {
        apply_buff(c, env, 39, 420);
    } else if t == 278 || t == 279 || t == 280 {
        apply_buff(c, env, 69, 900);
    } else if t == 282 || t == 283 {
        apply_buff(c, env, 70, 600);
    }
    if t == 163 || t == 310 || t == 1008 || t == 1010 || t == 1011 {
        if env.rand_next(3) == 0 {
            apply_buff(c, env, 24, 600);
        } else {
            apply_buff(c, env, 24, 300);
        }
    }
    if t == 1009 {
        apply_buff(c, env, 39, 300);
    } else if t == 265 {
        apply_buff(c, env, 20, 1200);
    } else if t == 355 {
        apply_buff(c, env, 70, 1800);
    } else if t == 1127 {
        apply_buff(c, env, 397, 300);
    }
}

/// The host side of `SelfHurtPlayers` (the local player, `Main.LocalPlayer`, and the projectile).
pub trait SelfHurtEnv {
    /// `Main.rand.Next(min, max)`.
    fn rand_range(&mut self, min: i32, max: i32) -> i32;
    /// `Main.rand.NextFloat()`.
    fn rand_float(&mut self) -> f32;
    /// `CanHitWithMeleeWeapon(localPlayer)`.
    fn can_hit_with_melee_weapon(&mut self) -> bool;
    /// `Colliding(Hitbox, localPlayer.Hitbox)`.
    fn colliding(&mut self) -> bool;
    /// The projectile's `direction = dir`.
    fn set_direction(&mut self, dir: i32);
    /// `localPlayer.Hurt(PlayerDeathReason.ByProjectile(player_index, whoAmI), damage, direction, pvp, quiet: false, Crit:
    /// false, -1, dodgeable) > 0.0`.
    fn hurt(&mut self, player_index: i32, damage: i32, direction: i32, pvp: bool, dodgeable: bool) -> bool;
    /// `localPlayer.dead`, read after the hurt.
    fn local_dead(&mut self) -> bool;
    /// `StatusPlayer(localPlayer)` (the host runs it through the native hook again, with the context read at that point).
    fn status_player(&mut self);
    /// `localPlayer.trapDebuffSource = true`.
    fn set_trap_debuff_source(&mut self);
    /// `AchievementsHelper.HandleSpecialEvent(localPlayer, 4)`.
    fn achievement_trap_death(&mut self);
}

/// Flag bits of [`SelfHurtCtx::flags`].
pub mod hurt_flag {
    /// `localPlayer.active`.
    pub const LOCAL_ACTIVE: u32 = 1;
    /// `localPlayer.dead`.
    pub const LOCAL_DEAD: u32 = 2;
    /// `localPlayer.immune`.
    pub const LOCAL_IMMUNE: u32 = 4;
    /// `ownerHitCheck`.
    pub const OWNER_HIT_CHECK: u32 = 8;
    /// `ProjectileID.Sets.FixedSelfDamageForPlayers[type].HasValue`.
    pub const HAS_FIXED_SELF_DAMAGE: u32 = 16;
    /// `localPlayer.deadMansSweater`.
    pub const DEAD_MANS: u32 = 32;
    /// `trap`.
    pub const TRAP: u32 = 64;
    /// `hostile`.
    pub const HOSTILE: u32 = 128;
    /// `ProjectileID.Sets.IsAGravestone[type]`.
    pub const GRAVESTONE: u32 = 256;
    /// `DebugOptions.NoDamageVar`.
    pub const NO_DAMAGE_VAR: u32 = 512;
}

/// What `SelfHurtPlayers` reads before its first host call. The centres and the luck do not change during the call.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SelfHurtCtx {
    /// [`hurt_flag`] bits.
    pub flags: u32,
    /// The projectile's `type`.
    pub ty: i32,
    /// `damage`.
    pub damage: i32,
    /// `FixedSelfDamageForPlayers[type].Value` when it has one.
    pub fixed_self_damage: i32,
    /// `owner`.
    pub owner: i32,
    /// `(int)ai[0]` (the gravestone's player index), cast by the host.
    pub ai0_int: i32,
    /// `localPlayer.Center.X`.
    pub local_center_x: f32,
    /// The projectile's `Center.X`.
    pub center_x: f32,
    /// `localPlayer.luck`.
    pub local_luck: f32,
}

/// `Main.DamageVar(dmg, luck)` (pristine Main.cs 67622).
pub fn damage_var(dmg: f32, luck: f32, no_damage_var: bool, env: &mut impl SelfHurtEnv) -> i32 {
    if no_damage_var {
        return dmg as i32;
    }
    let mut num = dmg * (1.0 + env.rand_range(-15, 16) as f32 * 0.01);
    if luck > 0.0 {
        if env.rand_float() < luck {
            let num2 = dmg * (1.0 + env.rand_range(-15, 16) as f32 * 0.01);
            if num2 > num {
                num = num2;
            }
        }
    } else if luck < 0.0 && env.rand_float() < -luck {
        let num3 = dmg * (1.0 + env.rand_range(-15, 16) as f32 * 0.01);
        if num3 < num {
            num = num3;
        }
    }
    (num as f64).round_ties_even() as i32
}

/// `Projectile.IsDamageDodgeable()` (pristine 15148).
pub fn is_damage_dodgeable(ty: i32, damage: i32) -> bool {
    !(((871..=874).contains(&ty) || ty == 919 || (923..=924).contains(&ty)) && damage == 9999)
}

/// `Projectile.SelfHurtPlayers()` (pristine 15106).
pub fn self_hurt_players(c: &SelfHurtCtx, env: &mut impl SelfHurtEnv) {
    let has = |f: u32| c.flags & f != 0;
    if !has(hurt_flag::LOCAL_ACTIVE) || has(hurt_flag::LOCAL_DEAD) || has(hurt_flag::LOCAL_IMMUNE) {
        return;
    }
    if has(hurt_flag::OWNER_HIT_CHECK) && !env.can_hit_with_melee_weapon() {
        return;
    }
    if !env.colliding() {
        return;
    }
    let direction = if !(c.local_center_x < c.center_x) { 1 } else { -1 };
    env.set_direction(direction);
    let mut value = c.damage;
    if has(hurt_flag::HAS_FIXED_SELF_DAMAGE) {
        value = c.fixed_self_damage;
    }
    let mut num2 = damage_var(value as f32, -c.local_luck, has(hurt_flag::NO_DAMAGE_VAR), env);
    if has(hurt_flag::DEAD_MANS) && has(hurt_flag::TRAP) {
        num2 = (num2 as f32 * 0.5) as i32;
        num2 = num2.min(300);
    }
    let pvp = !has(hurt_flag::HOSTILE) && c.ty != 949;
    let mut player_index = if pvp { c.owner } else { -1 };
    if has(hurt_flag::GRAVESTONE) {
        player_index = c.ai0_int;
    }
    let dodgeable = is_damage_dodgeable(c.ty, c.damage);
    if env.hurt(player_index, num2, direction, pvp, dodgeable) && !env.local_dead() {
        env.status_player();
    }
    if has(hurt_flag::TRAP) {
        env.set_trap_debuff_source();
        if env.local_dead() {
            env.achievement_trap_death();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scripted host: every draw returns the next value of `draws` (or 0), and every call is logged.
    #[derive(Default)]
    struct Env {
        draws: Vec<i32>,
        floats: Vec<f32>,
        log: Vec<String>,
        frozen: bool,
        can_hit: bool,
        colliding: bool,
        hurt: bool,
        dead_after: bool,
    }
    impl Env {
        fn next(&mut self) -> i32 {
            if self.draws.is_empty() {
                0
            } else {
                self.draws.remove(0)
            }
        }
    }
    impl StatusEnv for Env {
        fn rand_next(&mut self, max: i32) -> i32 {
            let v = self.next();
            self.log.push(format!("next {max} = {v}"));
            v
        }
        fn rand_range(&mut self, min: i32, max: i32) -> i32 {
            let v = self.next().max(min);
            self.log.push(format!("range {min} {max} = {v}"));
            v
        }
        fn frozen(&mut self) -> bool {
            self.log.push("frozen".into());
            self.frozen
        }
        fn add_buff(&mut self, buff: i32, time: i32) {
            self.log.push(format!("buff {buff} {time}"));
        }
    }
    impl SelfHurtEnv for Env {
        fn rand_range(&mut self, min: i32, max: i32) -> i32 {
            StatusEnv::rand_range(self, min, max)
        }
        fn rand_float(&mut self) -> f32 {
            let v = if self.floats.is_empty() { 0.0 } else { self.floats.remove(0) };
            self.log.push(format!("float = {v}"));
            v
        }
        fn can_hit_with_melee_weapon(&mut self) -> bool {
            self.log.push("canhit".into());
            self.can_hit
        }
        fn colliding(&mut self) -> bool {
            self.log.push("colliding".into());
            self.colliding
        }
        fn set_direction(&mut self, dir: i32) {
            self.log.push(format!("dir {dir}"));
        }
        fn hurt(&mut self, player_index: i32, damage: i32, direction: i32, pvp: bool, dodgeable: bool) -> bool {
            self.log.push(format!("hurt {player_index} {damage} {direction} {pvp} {dodgeable}"));
            self.hurt
        }
        fn local_dead(&mut self) -> bool {
            self.log.push("dead".into());
            self.dead_after
        }
        fn status_player(&mut self) {
            self.log.push("status".into());
        }
        fn set_trap_debuff_source(&mut self) {
            self.log.push("trapsrc".into());
        }
        fn achievement_trap_death(&mut self) {
            self.log.push("ach".into());
        }
    }

    #[test]
    fn creative_god_mode_draws_nothing() {
        let mut e = Env::default();
        status_player(&StatusCtx { ty: 1078, flags: flag::CREATIVE_GOD, owner_melee_enchant: 0 }, &mut e);
        assert!(e.log.is_empty());
    }

    #[test]
    fn trap_halves_for_the_dead_mans_sweater() {
        let mut e = Env { draws: vec![1], ..Env::default() };
        status_player(&StatusCtx { ty: 285, flags: flag::TRAP | flag::DEAD_MANS | flag::HOSTILE, owner_melee_enchant: 0 }, &mut e);
        assert_eq!(e.log, vec!["next 3 = 1", "buff 31 30"]);
    }

    #[test]
    fn frost_bolt_174_reads_frozen_on_each_branch() {
        let mut e = Env { draws: vec![1, 0], ..Env::default() };
        status_player(&StatusCtx { ty: 174, flags: flag::EXPERT, owner_melee_enchant: 0 }, &mut e);
        assert_eq!(e.log, vec!["buff 46 1200", "frozen", "next 20 = 1", "frozen", "next 20 = 0", "buff 47 60"]);
    }

    #[test]
    fn non_hostile_285_rolls_twice() {
        let mut e = Env { draws: vec![0, 1], ..Env::default() };
        status_player(&StatusCtx { ty: 285, flags: 0, owner_melee_enchant: 0 }, &mut e);
        assert_eq!(e.log, vec!["next 3 = 0", "buff 31 180", "next 3 = 1", "buff 31 60"]);
    }

    #[test]
    fn pvp_enchant_then_magma_stone() {
        let mut e = Env { draws: vec![7, 1, 0], ..Env::default() };
        status_pvp(&StatusCtx { ty: 1, flags: flag::MELEE | flag::OWNER_MAGMA_STONE, owner_melee_enchant: 1 }, &mut e);
        assert_eq!(e.log, vec!["range 5 10 = 7", "buff 70 420", "next 4 = 1", "next 2 = 0", "buff 24 240"]);
    }

    #[test]
    fn pvp_383_truncates_the_tenth() {
        let mut e = Env { draws: vec![0, 19], ..Env::default() };
        status_pvp(&StatusCtx { ty: 383, flags: 0, owner_melee_enchant: 0 }, &mut e);
        assert_eq!(e.log, vec!["next 3 = 0", "range 10 21 = 19", "buff 31 60"]);
    }

    #[test]
    fn pvp_flame_15_uses_remix_buff() {
        let mut e = Env::default();
        status_pvp(&StatusCtx { ty: 15, flags: flag::REMIX, owner_melee_enchant: 0 }, &mut e);
        assert_eq!(e.log, vec!["next 2 = 0", "buff 323 300"]);
    }

    #[test]
    fn self_hurt_gates_in_order() {
        let mut e = Env { can_hit: false, ..Env::default() };
        let c = SelfHurtCtx { flags: hurt_flag::LOCAL_ACTIVE | hurt_flag::OWNER_HIT_CHECK, ..SelfHurtCtx::default() };
        self_hurt_players(&c, &mut e);
        assert_eq!(e.log, vec!["canhit"]);
        let mut e = Env { colliding: false, ..Env::default() };
        self_hurt_players(&SelfHurtCtx { flags: hurt_flag::LOCAL_ACTIVE, ..SelfHurtCtx::default() }, &mut e);
        assert_eq!(e.log, vec!["colliding"]);
        let mut e = Env::default();
        self_hurt_players(&SelfHurtCtx { flags: hurt_flag::LOCAL_ACTIVE | hurt_flag::LOCAL_IMMUNE, ..SelfHurtCtx::default() }, &mut e);
        assert!(e.log.is_empty());
    }

    #[test]
    fn self_hurt_trap_death_with_negative_luck() {
        let mut e = Env { colliding: true, hurt: true, dead_after: true, draws: vec![10, -15], floats: vec![0.1], ..Env::default() };
        let c = SelfHurtCtx {
            flags: hurt_flag::LOCAL_ACTIVE | hurt_flag::TRAP | hurt_flag::DEAD_MANS | hurt_flag::HOSTILE,
            ty: 99,
            damage: 1000,
            owner: 255,
            local_center_x: 10.0,
            center_x: 20.0,
            local_luck: 0.5,
            ..SelfHurtCtx::default()
        };
        self_hurt_players(&c, &mut e);
        // DamageVar(1000, -0.5): 1100, then the float 0.1 < 0.5 rolls 850, kept (lower); sweater halves to 425, capped at 300.
        assert_eq!(e.log, vec!["colliding", "dir -1", "range -15 16 = 10", "float = 0.1", "range -15 16 = -15", "hurt -1 300 -1 false true", "dead", "trapsrc", "dead", "ach"]);
    }

    #[test]
    fn dodgeable_rule() {
        assert!(!is_damage_dodgeable(872, 9999));
        assert!(is_damage_dodgeable(872, 9998));
        assert!(!is_damage_dodgeable(924, 9999));
        assert!(is_damage_dodgeable(925, 9999));
    }
}
