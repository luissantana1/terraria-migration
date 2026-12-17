//! `LegacySoundPlayer` part B (plan 70, 8h4b; `Audio/LegacySoundPlayer.cs` 927-1477): the case arms 21-65 (and the
//! arms 43, 44, 45, 46, 63 and 64 that sit among the first ones in the C# switch), `StopAmbientSounds`,
//! `DoesSoundScaleWithAmbientVolume` and `GetTrackableSoundByStyleId`. Part A (`legacy_player.rs`) has the state,
//! the prologue and the arms 0-20; the types are the same, see its header for the conventions.
//!
//! The inner `default:` of the C# switch (types 30-42, 47-62, 65-69) is `arm_default`. Its `case 45` (line 1104) can
//! never run: the outer switch already handles type 45 (line 1062); it is not ported.

use crate::backend::{AudioBackend, SoundHandle};
use crate::legacy_player::{at, ArmResult, LegacySoundPlayer, Pending, PlayCtx, Skip};

impl LegacySoundPlayer {
    /// Arms 21-65 (the first switch's arms above 20, then the inner default switch).
    pub(crate) fn arm_b(&mut self, c: &mut PlayCtx) -> ArmResult {
        let a = &self.assets;
        let i = &mut self.inst;
        let vol = c.vol;
        match c.ty {
            21 => {
                let n = c.rng.next_int(3);
                let n = at(a.tink.len(), n)?;
                Ok(Some(c.replace(&mut i.tink[n], a.tink[n], vol, true)?))
            }
            22 => Ok(Some(c.replace(&mut i.unlock, a.unlock, vol, true)?)),
            23 => Ok(Some(c.replace(&mut i.drown, a.drown, vol, true)?)),
            24 => Ok(Some(c.replace(&mut i.chat, a.chat, vol, false)?)),
            25 => Ok(Some(c.replace(&mut i.max_mana, a.max_mana, vol, false)?)),
            26 => {
                let n = c.rng.next_range(3, 5);
                let n = at(a.zombie.len(), n)?;
                let p = c.replace(&mut i.zombie[n], a.zombie[n], vol * 0.9, false)?;
                c.pitch_draw(&p, -10, 11, 0.01);
                Ok(Some(p))
            }
            27 => {
                if c.playing(i.pixie) {
                    // The playing pixie is retuned and nothing new starts (`return null`).
                    let id = i.pixie.ok_or(Skip::Thrown)?;
                    c.be.set_volume(id, vol);
                    c.be.set_pan(id, c.pan);
                    let r = c.rng.next_range(-10, 11);
                    c.be.set_pitch(id, r as f32 * 0.01);
                    return Err(Skip::Busy);
                }
                let p = c.replace(&mut i.pixie, a.pixie, vol, true)?;
                c.pitch_draw(&p, -10, 11, 0.01);
                Ok(Some(p))
            }
            28 => {
                let n = at(a.mech.len(), c.num)?;
                if c.playing(i.mech[n]) {
                    return Err(Skip::Busy);
                }
                let p = c.replace(&mut i.mech[n], a.mech[n], vol, false)?;
                c.pitch_draw(&p, -10, 11, 0.01);
                Ok(Some(p))
            }
            29 => {
                let num = c.num;
                let mut vol = vol;
                if (24..=87).contains(&num) {
                    vol *= 0.5;
                }
                if (88..=91).contains(&num) {
                    vol *= 0.7;
                }
                if (93..=99).contains(&num) {
                    vol *= 0.4;
                }
                if num == 92 {
                    vol *= 0.5;
                }
                if num == 103 {
                    vol *= 0.4;
                }
                if num == 104 {
                    vol *= 0.55;
                }
                if num == 100 || num == 101 {
                    vol *= 0.25;
                }
                if num == 102 {
                    vol *= 0.4;
                }
                let n = at(a.zombie.len(), num)?;
                if c.playing(i.zombie[n]) {
                    return Err(Skip::Busy);
                }
                let p = c.replace(&mut i.zombie[n], a.zombie[n], vol, false)?;
                c.pitch_draw(&p, -10, 11, 0.01);
                Ok(Some(p))
            }
            43 => {
                let len = a.thunder.len() as i32;
                let mut n = c.rng.next_int(len);
                for _ in 0..a.thunder.len() {
                    let slot = i.thunder[at(a.thunder.len(), n)?];
                    if slot.is_none() || !c.playing(slot) {
                        break;
                    }
                    n = c.rng.next_int(len);
                }
                let n = at(a.thunder.len(), n)?;
                let p = c.replace(&mut i.thunder[n], a.thunder[n], vol, true)?;
                c.pitch_draw(&p, -10, 11, 0.01);
                Ok(Some(p))
            }
            63 => {
                let n = c.rng.next_range(1, 4);
                let n = at(a.research.len(), n)?;
                Ok(Some(c.replace(&mut i.research[n], a.research[n], vol, true)?))
            }
            64 => Ok(Some(c.replace(&mut i.research[0], a.research[0], vol, true)?)),
            44 => {
                c.num = c.rng.next_range(106, 109);
                let n = at(a.zombie.len(), c.num)?;
                let p = c.replace(&mut i.zombie[n], a.zombie[n], vol * 0.2, false)?;
                c.pitch_draw(&p, -70, 1, 0.01);
                Ok(Some(p))
            }
            45 => {
                c.num = 109;
                if c.playing(i.zombie[109]) {
                    return Err(Skip::Busy);
                }
                let p = c.replace(&mut i.zombie[109], a.zombie[109], vol * 0.3, false)?;
                c.pitch_draw(&p, -10, 11, 0.01);
                Ok(Some(p))
            }
            46 => {
                if c.playing(i.zombie[110]) || c.playing(i.zombie[111]) {
                    return Err(Skip::Busy);
                }
                let mut num = c.rng.next_range(110, 112);
                if c.rng.next_int(300) == 0 {
                    if c.rng.next_int(3) != 0 {
                        num = if c.rng.next_int(2) != 0 { 112 } else { 113 };
                    } else {
                        num = 114;
                    }
                }
                c.num = num;
                let n = at(a.zombie.len(), num)?;
                let p = c.replace(&mut i.zombie[n], a.zombie[n], vol * 0.9, false)?;
                c.pitch_draw(&p, -10, 11, 0.01);
                Ok(Some(p))
            }
            _ => self.arm_default(c),
        }
    }

    /// The inner `default:` switch (lines 1101-1421): types 30-42, 47-62, 65-69. Other types do nothing.
    fn arm_default(&mut self, c: &mut PlayCtx) -> ArmResult {
        let a = &self.assets;
        let i = &mut self.inst;
        let vol = c.vol;
        let ty = c.ty;
        match ty {
            30 => {
                let mut num = c.rng.next_range(10, 12);
                if c.rng.next_int(300) == 0 {
                    num = 12;
                    if c.playing(i.zombie[12]) {
                        return Err(Skip::Busy);
                    }
                }
                c.num = num;
                let n = at(a.zombie.len(), num)?;
                let p = c.replace(&mut i.zombie[n], a.zombie[n], vol * 0.75, false)?;
                if num != 12 {
                    c.pitch_draw(&p, -70, 1, 0.01);
                } else {
                    c.pitch_draw(&p, -40, 21, 0.01);
                }
                Ok(Some(p))
            }
            31 => {
                c.num = 13;
                let p = c.replace(&mut i.zombie[13], a.zombie[13], vol * 0.35, false)?;
                c.pitch_draw(&p, -40, 21, 0.01);
                Ok(Some(p))
            }
            32 => {
                // `num` is still `Style` here.
                let n = at(a.zombie.len(), c.num)?;
                if c.playing(i.zombie[n]) {
                    return Err(Skip::Busy);
                }
                let p = c.replace(&mut i.zombie[n], a.zombie[n], vol * 0.15, false)?;
                c.pitch_draw(&p, -70, 26, 0.01);
                Ok(Some(p))
            }
            67 | 68 | 69 => {
                let (lo, hi, k) = match ty {
                    67 => (118, 121, 0.3),
                    68 => (126, 129, 0.22),
                    _ => (129, 131, 0.2),
                };
                c.num = c.rng.next_range(lo, hi);
                let n = at(a.zombie.len(), c.num)?;
                if c.playing(i.zombie[n]) {
                    return Err(Skip::Busy);
                }
                let p = c.replace(&mut i.zombie[n], a.zombie[n], vol * k, false)?;
                c.pitch_draw(&p, -5, 6, 0.01);
                Ok(Some(p))
            }
            66 => {
                c.num = c.rng.next_range(121, 124);
                if c.playing(i.zombie[121]) || c.playing(i.zombie[122]) || c.playing(i.zombie[123]) {
                    return Err(Skip::Busy);
                }
                let n = at(a.zombie.len(), c.num)?;
                let p = c.replace(&mut i.zombie[n], a.zombie[n], vol * 0.45, false)?;
                c.pitch_draw(&p, -15, 16, 0.01);
                Ok(Some(p))
            }
            33 => {
                c.num = 15;
                if c.playing(i.zombie[15]) {
                    return Err(Skip::Busy);
                }
                let p = c.replace(&mut i.zombie[15], a.zombie[15], vol * 0.2, false)?;
                c.pitch_draw(&p, -10, 31, 0.01);
                Ok(Some(p))
            }
            47..=52 => {
                let num = 133 + ty - 47;
                c.num = num;
                for k in 133..=138usize {
                    if c.playing(i.item[k]) {
                        if let Some(id) = i.item[k] {
                            c.be.stop(id, true);
                        }
                    }
                }
                let n = at(a.item.len(), num)?;
                Ok(Some(c.replace(&mut i.item[n], a.item[n], vol * 0.45, false)?))
            }
            53..=62 => {
                let num = 139 + ty - 53;
                c.num = num;
                let n = at(a.item.len(), num)?;
                if c.playing(i.item[n]) {
                    if let Some(id) = i.item[n] {
                        c.be.stop(id, true);
                    }
                }
                Ok(Some(c.replace(&mut i.item[n], a.item[n], vol * 0.7, false)?))
            }
            34 | 35 => {
                // The two liquid loops: the sound keeps playing and is retuned from the call's volume.
                let (k, scale, retune_pitch) = if ty == 34 { (0usize, 0.2f32, -0.2f32) } else { (1usize, 0.65f32, -0.0f32) };
                let mut num9 = c.style as f32 / 50.0;
                if num9 > 1.0 {
                    num9 = 1.0;
                }
                let mut num2 = vol;
                num2 *= num9;
                num2 *= scale;
                num2 *= 1.0 - c.env.shimmer_alpha;
                if num2 <= 0.0 || c.x == -1 || c.y == -1 {
                    if c.playing(i.liquid[k]) {
                        if let Some(id) = i.liquid[k] {
                            c.be.stop(id, true);
                        }
                    }
                    Ok(None)
                } else if c.playing(i.liquid[k]) {
                    if let Some(id) = i.liquid[k] {
                        c.be.set_volume(id, num2);
                        c.be.set_pan(id, c.pan);
                        c.be.set_pitch(id, retune_pitch);
                    }
                    Ok(None)
                } else {
                    Ok(Some(c.replace(&mut i.liquid[k], a.liquid[k], num2, false)?))
                }
            }
            36 => {
                let style = c.style;
                let num8 = if style == -1 { 0 } else { style };
                let n = at(a.roar.len(), num8)?;
                let p = c.replace(&mut i.roar[n], a.roar[n], vol, false)?;
                if style == -1 {
                    let cur = c.be.pitch(p.id);
                    c.be.set_pitch(p.id, cur + 0.6);
                }
                Ok(Some(p))
            }
            37 => {
                let n = c.rng.next_range(57, 59);
                let num2 = if !c.env.star_game { vol * (c.style as f32 * 0.05) } else { vol * 0.15 };
                let n = at(a.item.len(), n)?;
                let p = c.replace(&mut i.item[n], a.item[n], num2, false)?;
                c.pitch_draw(&p, -40, 41, 0.01);
                Ok(Some(p))
            }
            38 => {
                let mut num2 = vol;
                if c.env.star_game {
                    num2 *= 0.15;
                }
                let n = c.rng.next_int(5);
                let n = at(a.coin.len(), n)?;
                let p = c.replace(&mut i.coin[n], a.coin[n], num2, false)?;
                c.pitch_draw(&p, -40, 41, 0.002);
                Ok(Some(p))
            }
            39 => {
                c.num = c.style;
                let n = at(a.drip.len(), c.num)?;
                let p = c.replace(&mut i.drip[n], a.drip[n], vol * 0.5, false)?;
                c.pitch_draw(&p, -30, 31, 0.01);
                Ok(Some(p))
            }
            40 => Ok(Some(c.replace(&mut i.camera, a.camera, vol, true)?)),
            41 => {
                // Volume is not the scaled one: 1 / (1 + distance to the local player).
                let h = a.npc_killed[10];
                let id = c.be.create(h.ok_or(Skip::Thrown)?).ok_or(Skip::Thrown)?;
                i.moonlord_cry = Some(id);
                let dx = c.x as f32 - c.env.my_player_position.x;
                let dy = c.y as f32 - c.env.my_player_position.y;
                let len = ((dx * dx + dy * dy) as f64).sqrt() as f32;
                let v = 1.0 / (1.0 + len);
                c.be.set_volume(id, v);
                c.be.set_pan(id, c.pan);
                let p = Pending { id, handle: h.ok_or(Skip::Thrown)?, volume: v };
                c.pitch_draw(&p, -10, 11, 0.01);
                Ok(Some(p))
            }
            42 => {
                let n = at(a.trackable.len(), c.num)?;
                let p = c.replace(&mut i.trackable[n], a.trackable[n], vol, false)?;
                Ok(Some(p))
            }
            65 => {
                if c.playing(i.zombie[115]) || c.playing(i.zombie[116]) || c.playing(i.zombie[117]) {
                    return Err(Skip::Busy);
                }
                let n = c.rng.next_range(115, 118);
                c.num = n;
                let n = at(a.zombie.len(), n)?;
                Ok(Some(c.replace(&mut i.zombie[n], a.zombie[n], vol * 0.5, false)?))
            }
            _ => Ok(None),
        }
    }

    /// `StopAmbientSounds`: stops the two liquid loops.
    pub fn stop_ambient_sounds(&mut self, be: &mut dyn AudioBackend) {
        for slot in self.inst.liquid.iter().flatten() {
            be.stop(*slot, true);
        }
    }

    /// `DoesSoundScaleWithAmbientVolume`: types 30-35, 39, 43-46 and 67-69 use the ambient volume setting.
    pub fn does_sound_scale_with_ambient_volume(sound_type: i32) -> bool {
        matches!(sound_type, 30..=35 | 39 | 43..=46 | 67..=69)
    }

    /// `GetTrackableSoundByStyleId` (`TrackableSounds[id].Value`); `None` where C# would throw.
    pub fn get_trackable_sound_by_style_id(&self, id: i32) -> Option<SoundHandle> {
        usize::try_from(id).ok().and_then(|i| self.assets.trackable.get(i).copied().flatten())
    }
}

#[cfg(test)]
mod tests {
    use crate::backend::fake::Call;
    use crate::backend::{InstanceState, LegacySoundSink};
    use crate::env::Vec2;
    use crate::ids::SoundRegistry;
    use crate::legacy_player::testkit::Draw::{Int, Range};
    use crate::legacy_player::testkit::*;
    use crate::legacy_player::{Outcome, Skip, SoundRequest};

    /// (type, style, scripted draws, asset, volume, pitch, draw log)
    type Row = (i32, i32, &'static [i32], &'static str, f32, f32, &'static [Draw]);

    /// Every arm 21..=69 with a fixed random sequence: the asset chosen, the volume and the pitch, and the draw
    /// order. (Types 34, 35, 41, 42 depend on position or trackable names: their own tests below.)
    #[test]
    fn arms_21_to_69_table() {
        let z = |n: i32| -> &'static str { Box::leak(format!("Sounds/Zombie_{n}").into_boxed_str()) };
        let rows: Vec<Row> = vec![
            (21, 1, &[2], "Sounds/Tink_2", 1.0, 0.0, &[Int(3)]),
            (22, 1, &[], "Sounds/Unlock", 1.0, 0.0, &[]),
            (23, 1, &[], "Sounds/Drown", 1.0, 0.0, &[]),
            (24, 1, &[], "Sounds/Chat", 1.0, 0.0, &[]),
            (25, 1, &[], "Sounds/MaxMana", 1.0, 0.0, &[]),
            (26, 1, &[4, 5], z(4), 0.9, 0.05, &[Range(3, 5), Range(-10, 11)]),
            (27, 1, &[3], "Sounds/Pixie", 1.0, 0.03, &[Range(-10, 11)]),
            (28, 0, &[3], "Sounds/Mech_0", 1.0, 0.03, &[Range(-10, 11)]),
            (29, 1, &[0], z(1), 1.0, 0.0, &[Range(-10, 11)]),
            (29, 24, &[0], z(24), 0.5, 0.0, &[Range(-10, 11)]),
            (29, 87, &[0], z(87), 0.5, 0.0, &[Range(-10, 11)]),
            (29, 88, &[0], z(88), 0.7, 0.0, &[Range(-10, 11)]),
            (29, 92, &[0], z(92), 0.5, 0.0, &[Range(-10, 11)]),
            (29, 93, &[0], z(93), 0.4, 0.0, &[Range(-10, 11)]),
            (29, 100, &[0], z(100), 0.25, 0.0, &[Range(-10, 11)]),
            (29, 101, &[0], z(101), 0.25, 0.0, &[Range(-10, 11)]),
            (29, 102, &[0], z(102), 0.4, 0.0, &[Range(-10, 11)]),
            (29, 103, &[0], z(103), 0.4, 0.0, &[Range(-10, 11)]),
            (29, 104, &[0], z(104), 0.55, 0.0, &[Range(-10, 11)]),
            (30, 1, &[11, 5, -20], z(11), 0.75, -0.2, &[Range(10, 12), Int(300), Range(-70, 1)]),
            (30, 1, &[10, 0, 5], z(12), 0.75, 0.05, &[Range(10, 12), Int(300), Range(-40, 21)]),
            (31, 1, &[20], z(13), 0.35, 0.2, &[Range(-40, 21)]),
            (32, 14, &[25], z(14), 0.15, 0.25, &[Range(-70, 26)]),
            (33, 1, &[30], z(15), 0.2, 0.3, &[Range(-10, 31)]),
            (36, 1, &[], "Sounds/Roar_1", 1.0, 0.0, &[]),
            (36, 2, &[], "Sounds/Roar_2", 1.0, 0.0, &[]),
            (36, -1, &[], "Sounds/Roar_0", 1.0, 0.6, &[]),
            (37, 10, &[58, 10], "Sounds/Item_58", 0.5, 0.1, &[Range(57, 59), Range(-40, 41)]),
            (38, 1, &[3, 5], "Sounds/Coin_3", 1.0, 0.01, &[Int(5), Range(-40, 41)]),
            (39, 2, &[10], "Sounds/Drip_2", 0.5, 0.1, &[Range(-30, 31)]),
            (40, 1, &[], "Sounds/Camera", 1.0, 0.0, &[]),
            (43, 1, &[2, 5], "Sounds/Thunder_2", 1.0, 0.05, &[Int(6), Range(-10, 11)]),
            (44, 1, &[107, -30], z(107), 0.2, -0.3, &[Range(106, 109), Range(-70, 1)]),
            (45, 1, &[10], z(109), 0.3, 0.1, &[Range(-10, 11)]),
            (46, 1, &[111, 5, 3], z(111), 0.9, 0.03, &[Range(110, 112), Int(300), Range(-10, 11)]),
            (46, 1, &[110, 0, 1, 0, 3], z(113), 0.9, 0.03, &[Range(110, 112), Int(300), Int(3), Int(2), Range(-10, 11)]),
            (46, 1, &[110, 0, 1, 1, 3], z(112), 0.9, 0.03, &[Range(110, 112), Int(300), Int(3), Int(2), Range(-10, 11)]),
            (46, 1, &[110, 0, 0, 3], z(114), 0.9, 0.03, &[Range(110, 112), Int(300), Int(3), Range(-10, 11)]),
            (47, 1, &[], "Sounds/Item_133", 0.45, 0.0, &[]),
            (48, 1, &[], "Sounds/Item_134", 0.45, 0.0, &[]),
            (49, 1, &[], "Sounds/Item_135", 0.45, 0.0, &[]),
            (50, 1, &[], "Sounds/Item_136", 0.45, 0.0, &[]),
            (51, 1, &[], "Sounds/Item_137", 0.45, 0.0, &[]),
            (52, 1, &[], "Sounds/Item_138", 0.45, 0.0, &[]),
            (53, 1, &[], "Sounds/Item_139", 0.7, 0.0, &[]),
            (54, 1, &[], "Sounds/Item_140", 0.7, 0.0, &[]),
            (55, 1, &[], "Sounds/Item_141", 0.7, 0.0, &[]),
            (56, 1, &[], "Sounds/Item_142", 0.7, 0.0, &[]),
            (57, 1, &[], "Sounds/Item_143", 0.7, 0.0, &[]),
            (58, 1, &[], "Sounds/Item_144", 0.7, 0.0, &[]),
            (59, 1, &[], "Sounds/Item_145", 0.7, 0.0, &[]),
            (60, 1, &[], "Sounds/Item_146", 0.7, 0.0, &[]),
            (61, 1, &[], "Sounds/Item_147", 0.7, 0.0, &[]),
            (62, 1, &[], "Sounds/Item_148", 0.7, 0.0, &[]),
            (63, 1, &[2], "Sounds/Research_2", 1.0, 0.0, &[Range(1, 4)]),
            (64, 1, &[], "Sounds/Research_0", 1.0, 0.0, &[]),
            (65, 1, &[116], z(116), 0.5, 0.0, &[Range(115, 118)]),
            (66, 1, &[122, 5], z(122), 0.45, 0.05, &[Range(121, 124), Range(-15, 16)]),
            (67, 1, &[119, 3], z(119), 0.3, 0.03, &[Range(118, 121), Range(-5, 6)]),
            (68, 1, &[127, 3], z(127), 0.22, 0.03, &[Range(126, 129), Range(-5, 6)]),
            (69, 1, &[130, 3], z(130), 0.2, 0.03, &[Range(129, 131), Range(-5, 6)]),
        ];
        for (ty, style, draws, asset, vol, pitch, log) in rows {
            let mut r = Rig::new();
            r.draws(draws);
            let id = r.play(req(ty, style)).unwrap_or_else(|| panic!("type {ty} style {style}: no sound"));
            assert_eq!(r.asset_of(id), asset, "type {ty} style {style}");
            let Outcome::Played { volume: v, pitch: p, pan, .. } = r.last().outcome else { panic!("not played") };
            // 30-35 and 39 and 43-46, 67-69 scale with the ambient volume (1.0 here), the rest with the sound volume.
            assert!(close(v, vol), "type {ty} style {style}: volume {v} != {vol}");
            assert!(close(p, pitch), "type {ty} style {style}: pitch {p} != {pitch}");
            assert_eq!(pan, 0.0);
            assert_eq!(r.rng.draws, log, "type {ty} style {style}: draw order");
            assert!(r.rng.q.is_empty(), "type {ty} style {style}: unused draws");
            assert_eq!(r.be.get(id).state, InstanceState::Playing);
        }
    }

    #[test]
    fn trackable_sounds_arm_42() {
        let reg = SoundRegistry::vanilla();
        let mut r = Rig::new();
        let id = r.play(req(42, 5)).unwrap();
        assert_eq!(r.asset_of(id), format!("Sounds/Custom/{}", reg.trackable_path(5).unwrap()));
        assert_eq!(r.pl.inst.trackable[5], Some(id));
        let h = r.pl.get_trackable_sound_by_style_id(5).unwrap();
        assert_eq!(r.pl.asset_name(h), r.pl.asset_name(r.be.get(id).sound));
        assert!(r.pl.get_trackable_sound_by_style_id(-1).is_none());
        assert!(r.pl.get_trackable_sound_by_style_id(reg.trackable_count() as i32).is_none());
        assert!(r.play(req(42, 100_000)).is_none());
        assert_eq!(r.last().outcome, Outcome::Skipped(Skip::Thrown));
        use crate::backend::TrackableSounds;
        assert_eq!(r.pl.trackable_sound(5), Some(h));
    }

    /// The instance caps: arms that refuse while the same sound is still playing (the second call returns null).
    #[test]
    fn instance_caps() {
        let rows: &[(i32, i32, &[i32], &[i32], bool)] = &[
            (27, 1, &[0], &[0], true),
            (28, 0, &[0], &[0], true),
            (29, 24, &[0], &[0], true),
            (30, 1, &[10, 0, 0], &[10, 0], true),
            (32, 14, &[0], &[0], true),
            (33, 1, &[0], &[0], true),
            (45, 1, &[0], &[0], true),
            (46, 1, &[110, 5, 0], &[], true),
            (65, 1, &[115], &[], true),
            (66, 1, &[121, 0], &[121], true),
            (67, 1, &[118, 0], &[118], true),
            (68, 1, &[126, 0], &[126], true),
            (69, 1, &[129, 0], &[129], true),
            (21, 1, &[0], &[0], false),
            (44, 1, &[106, 0], &[106, 0], false),
        ];
        for &(ty, style, d1, d2, none) in rows {
            let mut r = Rig::new();
            r.draws(d1);
            assert!(r.play(req(ty, style)).is_some(), "first {ty}/{style}");
            r.draws(d2);
            let second = r.play(req(ty, style));
            if !none && second.is_none() {
                panic!("second {ty}/{style} refused");
            }
            assert_eq!(second.is_none(), none, "second {ty}/{style}");
            if none {
                assert_eq!(r.last().outcome, Outcome::Skipped(Skip::Busy), "{ty}/{style}");
            }
        }
    }

    #[test]
    fn pixie_is_retuned_while_playing() {
        let mut r = Rig::new();
        r.env.volumes.sound = 1.0;
        r.draws(&[3]);
        let a = r.play(req(27, 1)).unwrap();
        r.be.log.clear();
        r.draws(&[-7]);
        assert!(r.play(SoundRequest { volume_scale: 0.5, ..req(27, 1) }).is_none());
        assert_eq!(r.be.log, vec![Call::Volume(a, 1.0), Call::Pan(a, 0.0), Call::Pitch(a, -0.07)], "no pitch offset, no scale, no Play");
    }

    #[test]
    fn thunder_redraws_while_the_pick_is_playing() {
        let mut r = Rig::new();
        r.draws(&[2, 5]);
        r.play(req(43, 1)).unwrap();
        r.draws(&[2, 4, 0]);
        let id = r.play(req(43, 1)).unwrap();
        assert_eq!(r.asset_of(id), "Sounds/Thunder_4");
        assert_eq!(r.rng.draws, vec![Int(6), Int(6), Range(-10, 11)]);
    }

    #[test]
    fn item_fan_stops_the_others() {
        let mut r = Rig::new();
        let a = r.play(req(47, 1)).unwrap();
        let b = r.play(req(48, 1)).unwrap();
        assert_eq!(r.be.get(a).state, InstanceState::Stopped);
        assert_eq!(r.be.get(b).state, InstanceState::Playing);
        // 53-62 stops its own playing instance only.
        let c = r.play(req(53, 1)).unwrap();
        let d = r.play(req(53, 1)).unwrap();
        assert_eq!(r.be.get(c).state, InstanceState::Stopped);
        assert_eq!(r.be.get(d).state, InstanceState::Playing);
        assert_eq!(r.be.get(b).state, InstanceState::Playing);
    }

    #[test]
    fn liquid_loops() {
        let mut r = Rig::new();
        r.env.shimmer_alpha = 0.5;
        // 100 px from the camera: attenuation 0.96, style 50 gives 1.0, x0.2, x(1 - shimmer 0.5) = 0.096.
        let at_100 = |ty, style| SoundRequest { x: 100, y: 0, style, ..req(ty, style) };
        let a = r.play(at_100(34, 50)).unwrap();
        assert_eq!(r.asset_of(a), "Sounds/Liquid_0");
        assert!(close(r.be.get(a).volume, 0.096));
        // Playing: retuned (volume, pan, pitch -0.2), no new instance, nothing returned.
        r.be.log.clear();
        assert!(r.play(at_100(34, 25)).is_none());
        assert_eq!(r.be.log.len(), 3);
        assert!(close(r.be.get(a).volume, 0.96 * 0.5 * 0.2 * 0.5));
        assert!(close(r.be.get(a).pitch, -0.2));
        assert_eq!(r.last().outcome, Outcome::Skipped(Skip::NoInstance));
        // Out of the camera's reach, or a global call (x = -1), stops it.
        assert!(r.play(req(34, 50)).is_none());
        assert_eq!(r.be.get(a).state, InstanceState::Stopped);
        // 35: x0.65, pitch -0 retune.
        r.env.shimmer_alpha = 0.0;
        let b = r.play(at_100(35, 50)).unwrap();
        assert_eq!(r.asset_of(b), "Sounds/Liquid_1");
        assert!(close(r.be.get(b).volume, 0.96 * 0.65));
        // StopAmbientSounds stops both loops.
        let c = r.play(at_100(34, 50)).unwrap();
        r.pl.stop_ambient_sounds(&mut r.be);
        assert_eq!(r.be.get(b).state, InstanceState::Stopped);
        assert_eq!(r.be.get(c).state, InstanceState::Stopped);
        // Shimmer fully on: volume 0 passes the prologue (34 and 35 are exempt) and stops the loop.
        r.env.shimmer_alpha = 1.0;
        assert!(r.play(at_100(35, 50)).is_none());
    }

    #[test]
    fn moon_lord_cry_volume_is_distance_to_the_player() {
        let mut r = Rig::new();
        r.env.my_player_position = Vec2::new(100.0, 100.0);
        r.draws(&[0]);
        let id = r.play(SoundRequest { x: 103, y: 104, ..req(41, 1) }).unwrap_or_else(|| panic!("no sound"));
        assert_eq!(r.asset_of(id), "Sounds/NPC_Killed_10");
        assert!(close(r.be.get(id).volume, 1.0 / (1.0 + 5.0)));
        assert_eq!(r.pl.inst.moonlord_cry, Some(id));
    }

    #[test]
    fn roar_36_negative_style_adds_pitch() {
        let mut r = Rig::new();
        let id = r.play(req(36, -1)).unwrap();
        assert!(close(r.be.get(id).pitch, 0.6));
        // Style 3 has no roar: C# throws.
        assert!(r.play(req(36, 3)).is_none());
        assert_eq!(r.last().outcome, Outcome::Skipped(Skip::Thrown));
    }

    #[test]
    fn star_game_scales() {
        let mut r = Rig::new();
        r.env.star_game = true;
        r.draws(&[57, 0]);
        let id = r.play(req(37, 10)).unwrap();
        assert!(close(r.be.get(id).volume, 0.15));
        r.draws(&[0, 0]);
        let id = r.play(req(38, 1)).unwrap();
        assert!(close(r.be.get(id).volume, 0.15));
    }

    #[test]
    fn ambient_scaling_focus_and_menu() {
        let mut r = Rig::new();
        r.env.volumes.sound = 0.25;
        r.env.volumes.ambient = 0.5;
        // Ambient types use the ambient volume, the others the sound volume.
        r.draws(&[0, 0]);
        let id = r.play(req(43, 1)).unwrap();
        assert!(close(r.be.get(id).volume, 0.5));
        let id = r.play(req(10, 1)).unwrap();
        assert!(close(r.be.get(id).volume, 0.25));
        // Focus lost (QuietAmbientSounds): ambient types go silent; a plain sound is untouched.
        r.env.quiet_ambient_sounds = true;
        r.draws(&[0, 0]);
        assert!(r.play(req(43, 1)).is_none());
        assert_eq!(r.last().outcome, Outcome::Skipped(Skip::Silent));
        assert!(r.play(req(10, 1)).is_some());
        // 30-35 and 39 still play at volume 0 (their arms handle it).
        r.draws(&[10, 5, 0]);
        let id = r.play(req(30, 1)).unwrap();
        assert_eq!(r.be.get(id).volume, 0.0);
        r.draws(&[0]);
        let id = r.play(req(39, 1)).unwrap();
        assert_eq!(r.be.get(id).volume, 0.0);
        // The menu silences ambient types the same way.
        r.env.quiet_ambient_sounds = false;
        r.env.game_menu = true;
        r.draws(&[0, 0]);
        assert!(r.play(req(43, 1)).is_none());
        assert_eq!(r.last().outcome, Outcome::Skipped(Skip::Silent));
        assert!(r.play(req(10, 1)).is_some());
        // Sound volume 0: 30-35 still pass the early check, 43 does not.
        r.env.game_menu = false;
        r.env.volumes.sound = 0.0;
        assert!(r.play(req(43, 1)).is_none());
        assert_eq!(r.last().outcome, Outcome::Skipped(Skip::SoundVolumeZero));
        r.draws(&[10, 5, 0]);
        assert!(r.play(req(30, 1)).is_some());
        // Positioned ambient sound: attenuation x ambient volume.
        let mut r = Rig::new();
        r.env.volumes.ambient = 0.5;
        r.draws(&[0, 0]);
        let id = r.play(SoundRequest { x: 1250, y: 0, ..req(43, 1) }).unwrap();
        assert!(close(r.be.get(id).volume, 0.5 * 0.5));
    }

    #[test]
    fn scale_with_ambient_set_is_exact() {
        use crate::legacy_player::LegacySoundPlayer as P;
        let yes: Vec<i32> = (-5..200).filter(|t| P::does_sound_scale_with_ambient_volume(*t)).collect();
        assert_eq!(yes, vec![30, 31, 32, 33, 34, 35, 39, 43, 44, 45, 46, 67, 68, 69]);
    }

    #[test]
    fn unknown_types_play_nothing() {
        let mut r = Rig::new();
        for ty in [-1, 70, 100, 1000] {
            assert!(r.play(req(ty, 1)).is_none());
            assert!(r.be.log.is_empty());
            assert_eq!(r.last().outcome, Outcome::Skipped(Skip::NoInstance));
        }
    }

    /// Every type 0..=69 reaches an arm that plays on a fresh player with a stream that returns the minimum.
    #[test]
    fn every_type_has_an_arm() {
        for ty in 0..=69 {
            let mut r = Rig::new();
            r.env.my_player_position = Vec2::new(0.0, 0.0);
            // Generous scripted draws: the first value of every range is allowed by a 0 only if it fits, so use a
            // random stream that returns the minimum of each range.
            struct Min;
            impl crate::backend::AudioRandom for Min {
                fn next_int(&mut self, _: i32) -> i32 {
                    1
                }
                fn next_range(&mut self, min: i32, _: i32) -> i32 {
                    min
                }
                fn next_float(&mut self) -> f32 {
                    0.0
                }
            }
            let req = SoundRequest { x: 10, y: 10, style: if ty == 28 { 0 } else { 1 }, ..SoundRequest::new(ty) };
            let _ = r.pl.play_sound(&mut r.be, &mut Min, &r.env, &req);
            let rec = r.last();
            assert!(matches!(rec.outcome, Outcome::Played { .. }), "type {ty}: {:?}", rec.outcome);
        }
    }

    #[test]
    fn sink_reload_and_stop_ambient() {
        let mut r = Rig::new();
        let n = r.be.inst.len();
        r.pl.sink(&mut r.be, &mut r.rng, &r.env).reload();
        assert!(r.be.inst.len() > n, "Reload creates the instances again");
        r.pl.sink(&mut r.be, &mut r.rng, &r.env).stop_ambient_sounds();
    }
}
