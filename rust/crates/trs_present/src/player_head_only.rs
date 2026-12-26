//! Head-only draws (plan 69, 7e4-g): `PlayerDrawHeadSet.BoringSetup` (PlayerDrawHeadSet.cs 92-193, the parts the layers read)
//! and the layers 00-08 of `PlayerDrawHeadLayers` (PlayerDrawHeadLayers.cs 13-467), as `LegacyPlayerRenderer.DrawPlayerHead`
//! runs them for the map heads (without its outlines, and without the pixel-shader step of `DrawPlayer_RenderAllLayers`).
//!
//! The draw position is the caller's (X, Y): BoringSetup sets `Position = screen + (X, Y) - (6, 4) - HeightMapOffset`. The quads read `Position - screen`, so the screen position cancels as in vanilla.
//!
//! Not ported or not checked: the display
//! doll colour (`isDisplayDollOrInanimate`, the probe's states are not dolls); the hair colour `GetHairColor(false)` when the
//! caller gives none (the snapshot has only the lit colour); `isHatRackDoll` (false for a player).

use crate::player_body::{hair_draw_offset, hair_settings, named_tex, players_hair_alt_tex, players_hair_tex, players_tex, BodyDraw, BodyEnv};
use crate::player_colour::{Rgba, WHITE};
use crate::player_head::{
    add, face_draw_offset, face_head_offset_from_helmet, front_to_back_id, helmet_draw_offset, hat_stacks, mul, tv_screen,
    FACE_COUNT, FACE_UNDER_HAIR, FLOWER_PREVENT, HIDES_HEAD, MASK_PREVENT, MASK_UNDER_HEAD, USE_SKIN_COLOR,
};
use crate::player_quad::{DrawData, Tex};

/// `ArmorIDs.Head.Count` (ArmorIDs.cs 619).
const HEAD_COUNT: i32 = 293;

/// `PlayerDrawHelper.DISPLAY_DOLL_DEFAULT_SKIN_COLOR` (163, 121, 92).
const DISPLAY_DOLL_SKIN: Rgba = Rgba { r: 163, g: 121, b: 92, a: 255 };

/// The inputs of the head-only draw that the body inputs do not carry: the raw colours of `drawPlayer.skinColor` and
/// `drawPlayer.eyeColor` (BoringSetup uses them unlit), `GetHairColor(false)` (`None` when the caller has no value), and the
/// draw position (X, Y) of `DrawPlayerHead`.
#[derive(Clone, Copy, Debug)]
pub struct HeadOnlyInputs {
    pub x: f32,
    pub y: f32,
    /// `drawPlayer.HeightMapOffset` (subtracted from `Position.Y`; the probe's `hmo`, not in the snapshot yet).
    pub height_map_offset: f32,
    pub skin: Rgba,
    pub eye: Rgba,
    pub hair_unlit: Option<Rgba>,
}

/// One quad of the head-only draw, with the layer it belongs to (`HeadOnly_<layer>` in the probe record).
#[derive(Clone, Debug)]
pub struct HeadOnlyQuad {
    pub layer: &'static str,
    pub draw: DrawData,
}

#[derive(Clone, Debug, Default)]
pub struct HeadOnlyOut {
    pub quads: Vec<HeadOnlyQuad>,
    pub unported: Vec<&'static str>,
}

/// `PlayerDrawHeadLayers.DrawPlayer_00..08` on `PlayerDrawHeadSet.BoringSetup`, in the layer order of
/// `LegacyPlayerRenderer.DrawPlayerHead`.
pub fn head_only<'b, 'e>(b: &'b BodyDraw, env: &'b BodyEnv<'e>, inp: &HeadOnlyInputs) -> HeadOnlyOut {
    let mut s = Set::new(b, env, inp);
    s.layer = "HeadOnly_00_BackHelmet";
    s.l00();
    s.layer = "HeadOnly_01_FaceSkin";
    s.l01();
    s.layer = "HeadOnly_02_ArmorFullHair";
    s.l02();
    s.layer = "HeadOnly_03_HelmetHair";
    s.l03();
    s.layer = "HeadOnly_04_HatsFullHair";
    s.l04();
    s.layer = "HeadOnly_05_TallHats";
    s.l05();
    s.layer = "HeadOnly_06_NormalHats";
    s.l06();
    s.layer = "HeadOnly_07_JustHair";
    s.l07();
    s.layer = "HeadOnly_08_FaceAcc";
    s.l08();
    HeadOnlyOut { quads: s.quads, unported: s.unported }
}

/// `Frame(horizontalFrames, verticalFrames, frameX, frameY)` (the texture's frame rectangle).
fn frame_tex(t: &Tex, h: i32, v: i32, fx: i32, fy: i32) -> [i32; 4] {
    [t.w / h * fx, t.h / v * fy, t.w / h, t.h / v]
}

/// `Frame(h, v, fx, fy, sizeOffsetX, sizeOffsetY)`.
fn frame_tex_off(t: &Tex, h: i32, v: i32, fx: i32, fy: i32, ox: i32, oy: i32) -> [i32; 4] {
    [t.w / h * fx, t.h / v * fy, t.w / h + ox, t.h / v + oy]
}

struct Set<'b, 'e> {
    b: &'b BodyDraw,
    env: &'b BodyEnv<'e>,
    /// `Main.screenPosition`.
    screen: [f32; 2],
    /// `Position` (BoringSetup): `screen + (X, Y) - (6, 4)`.
    pos: [f32; 2],
    /// `bodyFrameMemory`: the body frame with Y = 0.
    bfm: [i32; 4],
    /// `headVect` (legFrame.Width * 0.5, legFrame.Height * 0.4).
    hv: [f32; 2],
    /// `helmetOffset` (GetHelmetDrawOffset(minimap: true), then Y times Directions.Y).
    helmet: [f32; 2],
    /// `hairOffset` (GetHairDrawOffset, then Y times Directions.Y).
    hair_off: [f32; 2],
    /// `Directions` = (direction, gravDir).
    dirs: [f32; 2],
    full_hair: bool,
    hat_hair: bool,
    hide_hair: bool,
    helmet_is_tall: bool,
    helmet_is_over_full_hair: bool,
    helmet_is_normal: bool,
    armour: Rgba,
    head_col: Rgba,
    eye_whites: Rgba,
    eyes: Rgba,
    hair_col: Option<Rgba>,
    doll_skin: Rgba,
    effect: u8,
    layer: &'static str,
    quads: Vec<HeadOnlyQuad>,
    unported: Vec<&'static str>,
}

impl<'b, 'e> Set<'b, 'e> {
    /// `BoringSetup` (PlayerDrawHeadSet.cs 92-193): the fields the layers read.
    fn new(b: &'b BodyDraw, env: &'b BodyEnv<'e>, inp: &HeadOnlyInputs) -> Self {
        let screen = env.screen;
        // Position = screenPosition; X += x; X -= 6; Y += y; Y -= 4; Y -= HeightMapOffset (0).
        let pos = [(screen[0] + inp.x) - 6.0, ((screen[1] + inp.y) - 4.0) - inp.height_map_offset];
        let bfm = [b.body_frame[0], 0, b.body_frame[2], b.body_frame[3]];
        let grav = b.grav_dir;
        let dirs = [b.direction as f32, grav];
        let s = hair_settings(b.head, b.hair, b.face, b.face_head);
        let hair_off = hair_draw_offset(b.hair, s.hat_hair, b.direction as f32, grav);
        let helmet = helmet_draw_offset(b.head, b.hair, b.face_head, 0, b.direction, grav);
        let helmet_is_tall = matches!(b.head, 14 | 56 | 158);
        let helmet_is_normal = !helmet_is_tall
            && !s.draws_back_hair_without_headgear
            && b.head > 0
            && b.head < HEAD_COUNT
            && b.head != 28;
        let doll_skin = if b.display_doll { DISPLAY_DOLL_SKIN } else { inp.skin };
        Set {
            b,
            env,
            screen,
            pos,
            bfm,
            hv: [b.leg_frame[2] as f32 * 0.5, b.leg_frame[3] as f32 * 0.4],
            helmet: [helmet[0], helmet[1] * grav],
            hair_off: [hair_off[0], hair_off[1] * grav],
            dirs,
            full_hair: s.full_hair,
            hat_hair: s.hat_hair,
            hide_hair: s.hide_hair,
            helmet_is_tall,
            helmet_is_over_full_hair: s.draws_back_hair_without_headgear,
            helmet_is_normal,
            armour: WHITE,
            head_col: inp.skin,
            eye_whites: WHITE,
            eyes: inp.eye,
            hair_col: inp.hair_unlit,
            doll_skin,
            effect: if b.direction < 0 { 1 } else { 0 },
            layer: "",
            quads: Vec::new(),
            unported: Vec::new(),
        }
    }

    fn dx(&self) -> f32 {
        self.pos[0] - self.screen[0]
    }

    fn dy(&self) -> f32 {
        self.pos[1] - self.screen[1]
    }

    /// `Position.X - screen.X - (float)(bodyFrameMemory.Width / 2) + (float)(width / 2)`.
    fn xa(&self) -> f32 {
        self.dx() - (self.bfm[2] / 2) as f32 + (self.b.width / 2) as f32
    }

    /// `Position.Y - screen.Y + (float)height - (float)bodyFrameMemory.Height + 4f`.
    fn ya(&self) -> f32 {
        self.dy() + self.b.height as f32 - self.bfm[3] as f32 + 4.0
    }

    fn base(&self) -> [f32; 2] {
        [self.xa(), self.ya()]
    }

    /// The `(int)` x of the base (the layers that truncate x).
    fn ibase(&self) -> [f32; 2] {
        [(self.xa() as i32) as f32, self.ya()]
    }

    /// `v + headPosition + headVect`.
    fn tail(&self, v: [f32; 2]) -> [f32; 2] {
        add(add(v, self.b.head_position), self.hv)
    }

    /// `helmetOffset + v + headPosition + headVect` (the helmet-offset layers).
    fn helmet_tail(&self, v: [f32; 2]) -> [f32; 2] {
        self.tail(add(self.helmet, v))
    }

    /// `HairFrame`: the body frame memory, one row shorter.
    fn hair_frame(&self) -> [i32; 4] {
        [self.bfm[0], self.bfm[1], self.bfm[2], self.bfm[3] - 1]
    }

    /// `hairFrame` with `Y -= 336`, clamped at 0 (the hair layers).
    fn hair_frame_up(&self) -> [i32; 4] {
        let mut f = self.hair_frame();
        f[1] -= 336;
        if f[1] < 0 {
            f[1] = 0;
        }
        f
    }

    /// `color` and `shaderTechnique` of the armour head (UseSkinColor heads take the skin colour and the skin dye).
    fn armour_colour_shader(&self) -> (Rgba, i32) {
        if USE_SKIN_COLOR.contains(&self.b.head) {
            let c = if self.b.display_doll { self.doll_skin } else { self.head_col };
            (c, self.b.skin_dye)
        } else {
            (self.armour, self.b.c_head)
        }
    }

    /// `colorHair` (GetHairColor(false)); a missing value is reported and the quad takes white.
    fn hair_colour(&mut self) -> Rgba {
        match self.hair_col {
            Some(c) => c,
            None => {
                self.note("head-only hair colour GetHairColor(false) not given");
                WHITE
            }
        }
    }

    fn note(&mut self, s: &'static str) {
        if !self.unported.contains(&s) {
            self.unported.push(s);
        }
    }

    fn quad(&mut self, shader: i32, tex: Option<Tex>, pos: [f32; 2], src: [i32; 4], colour: Rgba, origin: [f32; 2]) {
        let Some(tex) = tex else {
            self.note("head-only texture missing from the asset table");
            return;
        };
        let mut d = DrawData::new8(Some(tex), pos, Some(src), colour, self.b.head_rotation, origin, 1.0, self.effect);
        d.shader = shader;
        self.quads.push(HeadOnlyQuad { layer: self.layer, draw: d });
    }

    fn tex(&self, name: &str) -> Option<Tex> {
        named_tex(self.env, name)
    }

    /// `DrawPlayer_04_GetHatDrawPosition` (usedGravDir as a float).
    fn hat_position(&self, hat: [f32; 2], used_grav: f32) -> [f32; 2] {
        let v = [self.b.direction as f32, used_grav];
        let ix = (-self.bfm[2] / 2 + self.b.width / 2) as f32;
        let iy = (self.b.height - self.bfm[3] + 4) as f32;
        let p = [self.dx() + ix, self.dy() + iy];
        let scaled = [(hat[0] * v[0]) * 1.0, (hat[1] * v[1]) * 1.0];
        add(add(p, scaled), add(self.b.head_position, self.hv))
    }

    /// `DrawPlayer_00_BackHelmet`.
    fn l00(&mut self) {
        let head = self.b.head;
        if head >= 0 && head < HEAD_COUNT {
            let num = front_to_back_id(head);
            if num >= 0 {
                let src = self.hair_frame();
                let tex = self.tex(&format!("Images/Armor_Head_{num}"));
                let pos = self.helmet_tail(self.base());
                self.quad(self.b.c_head, tex, pos, src, self.armour, self.hv);
            }
        }
    }

    /// `DrawPlayer_01_FaceSkin`.
    fn l01(&mut self) {
        let b = self.b;
        let flag = b.head >= 0 && HIDES_HEAD.contains(&b.head);
        if !flag && b.face_head > 0 && b.face_head < FACE_COUNT {
            let fho = face_head_offset_from_helmet(b.head, b.face_head, self.dirs);
            let pos = add(self.tail(self.base()), fho);
            let tex = self.tex(&format!("Images/Acc_Face_{}", b.face_head));
            self.quad(b.c_face_head, tex, pos, self.bfm, self.armour, self.hv);
            if b.face <= 0 || b.face >= FACE_COUNT || !FACE_UNDER_HAIR.contains(&b.face) {
                return;
            }
            let num = if b.face == 5 && (10..=13).contains(&b.face_head) { 2.0 * b.direction as f32 } else { 0.0 };
            let x = (self.xa() as i32) as f32 + num;
            let pos = self.tail([x, self.ya()]);
            let tex = self.tex(&format!("Images/Acc_Face_{}", b.face));
            self.quad(b.c_face, tex, pos, self.bfm, self.armour, self.hv);
        } else if !flag {
            let pos = self.tail(self.base());
            let skin = b.skin_var;
            let t0 = players_tex(self.env, skin, 0);
            self.quad(b.skin_dye, t0, pos, self.bfm, self.head_col, self.hv);
            let t1 = players_tex(self.env, skin, 1);
            self.quad(0, t1, pos, self.bfm, self.eye_whites, self.hv);
            let t2 = players_tex(self.env, skin, 2);
            self.quad(0, t2, pos, self.bfm, self.eyes, self.hv);
            if b.yoraiz0r_darkness {
                let t = self.tex("Images/Extra_67");
                self.quad(b.skin_dye, t, pos, self.bfm, self.head_col, self.hv);
            }
        }
        if b.face > 0 && b.face < FACE_COUNT && FACE_UNDER_HAIR.contains(&b.face) {
            let pos = self.tail(self.ibase());
            let tex = self.tex(&format!("Images/Acc_Face_{}", b.face));
            self.quad(b.c_face, tex, pos, self.bfm, self.armour, self.hv);
        }
    }

    /// `DrawPlayer_02_DrawArmorWithFullHair`.
    fn l02(&mut self) {
        let b = self.b;
        let mut flag = b.face_mask > 0 && b.face_mask < FACE_COUNT;
        if flag && b.head > 0 && b.head < HEAD_COUNT && !MASK_UNDER_HEAD.contains(&b.head) {
            flag = false;
        }
        if flag {
            // GetFaceDrawOffset applies Directions itself; the layer multiplies by Directions again.
            let v = mul(face_draw_offset(b.face_mask, b.head, self.dirs), self.dirs);
            let pos = self.tail(add(v, self.ibase()));
            let tex = self.tex(&format!("Images/Acc_Face_{}", b.face_mask));
            self.quad(b.c_face_mask, tex, pos, self.bfm, self.armour, self.hv);
        }
        if !self.full_hair {
            return;
        }
        let (c, sh) = self.armour_colour_shader();
        let pos = self.helmet_tail(self.base());
        let tex = self.tex(&format!("Images/Armor_Head_{}", b.head));
        let src = self.hair_frame();
        self.quad(sh, tex, pos, src, c, self.hv);
        if !self.hide_hair {
            let hf = self.hair_frame_up();
            let hc = self.hair_colour();
            let pos = add(self.tail(self.base()), self.hair_off);
            let tex = players_hair_tex(self.env, b.hair);
            self.quad(b.hair_dye_packed, tex, pos, hf, hc, self.hv);
        }
    }

    /// `DrawPlayer_03_HelmetHair`.
    fn l03(&mut self) {
        if !self.hide_hair && self.hat_hair {
            let hf = self.hair_frame_up();
            if !self.b.invis {
                let hc = self.hair_colour();
                let pos = self.tail(self.base());
                let tex = players_hair_alt_tex(self.env, self.b.hair);
                self.quad(self.b.hair_dye_packed, tex, pos, hf, hc, self.hv);
            }
        }
    }

    /// `DrawPlayer_04_HatsWithFullHair`.
    fn l04(&mut self) {
        let b = self.b;
        if b.head == 259 {
            self.rabbit_order();
            return;
        }
        if !self.helmet_is_over_full_hair {
            return;
        }
        if !self.hide_hair {
            let hf = self.hair_frame_up();
            let hc = self.hair_colour();
            let pos = add(self.tail(self.base()), self.hair_off);
            let tex = players_hair_tex(self.env, b.hair);
            self.quad(b.hair_dye_packed, tex, pos, hf, hc, self.hv);
        }
        if b.head != 0 {
            let (c, sh) = self.armour_colour_shader();
            let pos = self.helmet_tail(self.base());
            let tex = self.tex(&format!("Images/Armor_Head_{}", b.head));
            self.quad(sh, tex, pos, self.bfm, c, self.hv);
        }
    }

    /// `DrawPlayer_04_RabbitOrder` (head 259).
    fn rabbit_order(&mut self) {
        let b = self.b;
        let Some(tex) = self.tex(&format!("Images/Armor_Head_{}", b.head)) else {
            self.note("head-only texture missing from the asset table");
            return;
        };
        let rect = frame_tex(&tex, 1, 27, 0, b.rabbit_order_frame);
        let origin = [rect[2] as f32 / 2.0, rect[3] as f32 / 2.0];
        let vector = self.hat_position([1.0, -26.0], 1.0);
        let hs = hat_stacks(b, 4955);
        let num = std::f32::consts::PI / 60.0;
        let num2 = (num * b.player_position[0]) % (std::f32::consts::PI * 2.0);
        for num3 in (0..hs).rev() {
            // Vector2.UnitY.RotatedBy(a).X = -sin(a).
            let a = num2 + num * num3 as f32;
            let sx = (-(a as f64).sin()) as f32;
            let x = sx * (num3 as f32 / 30.0) * 2.0 - (num3 * 2 * b.direction) as f32;
            let pos = add(vector, [x, (num3 * -14) as f32 * 1.0]);
            self.quad(b.c_head, Some(tex.clone()), pos, rect, self.armour, origin);
        }
        if !self.hide_hair {
            let hf = self.hair_frame_up();
            let hc = self.hair_colour();
            let pos = add(self.tail(self.base()), self.hair_off);
            let tex = players_hair_tex(self.env, b.hair);
            self.quad(b.hair_dye_packed, tex, pos, hf, hc, self.hv);
        }
    }

    /// `DrawPlayer_04_BadgersHat` (head 265).
    fn badgers_hat(&mut self) {
        let b = self.b;
        let Some(tex) = self.tex(&format!("Images/Armor_Head_{}", b.head)) else {
            self.note("head-only texture missing from the asset table");
            return;
        };
        let rect0 = frame_tex(&tex, 1, 6, 0, b.rabbit_order_frame);
        let origin = [rect0[2] as f32 / 2.0, rect0[3] as f32 / 2.0];
        let num = 1;
        let vector = self.hat_position([0.0, -9.0], num as f32);
        let hs = hat_stacks(b, 5004);
        let num2 = std::f32::consts::PI / 60.0;
        let num3 = (num2 * b.player_position[0]) % (std::f32::consts::PI * 2.0);
        let num4 = hs * 4 + 2;
        let mut num5 = 0;
        let flag = (self.env.global_time + 180.0) % 600.0 < 60.0;
        for num6 in (0..num4).rev() {
            let mut num7 = 0;
            let mut rect = rect0;
            if num6 == num4 - 1 {
                rect[1] = 0;
                num7 = 2;
            } else if num6 == 0 {
                rect[1] = rect[3] * 5;
            } else {
                rect[1] = rect[3] * (num5 % 4 + 1);
                num5 += 1;
            }
            if !((rect[1] == rect[3] * 3) && flag) {
                let a = num3 + num2 * num6 as f32;
                let sx = (-(a as f64).sin()) as f32;
                let x = sx * (num6 as f32 / 10.0) * 4.0 - (num6 as f32) * 0.1 * b.direction as f32;
                let y = ((num6 * -4 + num7) * num) as f32;
                let pos = add(vector, [x * 1.0, y * 1.0]);
                self.quad(b.c_head, Some(tex.clone()), pos, rect, self.armour, origin);
            }
        }
    }

    /// `DrawPlayer_04_DeadCellsBeheadedHead` (head 282).
    fn dead_cells(&mut self) {
        let b = self.b;
        let mut bf = b.body_frame;
        let num = 9;
        let num2 = 4;
        let num3 = b.misc_counter % (num * num2) / num2;
        bf[1] = bf[3] * num3;
        let pos = self.helmet_tail(self.base());
        let tex = self.tex(&format!("Images/Armor_Head_{}", b.head));
        self.quad(b.c_head, tex, pos, bf, self.armour, self.hv);
    }

    /// `DrawPlayer_04_CapricornMask` (head 270; the hair frame two pixels wider).
    fn capricorn(&mut self) {
        let mut hf = self.hair_frame();
        hf[2] += 2;
        let pos = self.helmet_tail(self.base());
        let tex = self.tex(&format!("Images/Armor_Head_{}", self.b.head));
        self.quad(self.b.c_head, tex, pos, hf, self.armour, self.hv);
    }

    /// `DrawPlayer_04_HatsWithFullHair` is l04; `DrawPlayer_05_TallHats`.
    fn l05(&mut self) {
        if !self.helmet_is_tall {
            return;
        }
        let b = self.b;
        let mut hf = self.hair_frame();
        let mut num = 0;
        if b.head == 158 {
            hf[3] -= 2;
        }
        if hf[1] == hf[3] * 6 {
            hf[3] -= 2;
        } else if hf[1] == hf[3] * 7 || hf[1] == hf[3] * 8 || hf[1] == hf[3] * 9 || hf[1] == hf[3] * 10 {
            num = -2;
        } else if hf[1] == hf[3] * 13 {
            hf[3] -= 2;
        } else if hf[1] == hf[3] * 14 || hf[1] == hf[3] * 15 || hf[1] == hf[3] * 16 {
            num = -2;
        }
        hf[1] += num;
        let (c, sh) = self.armour_colour_shader();
        let x = self.xa();
        let y = self.ya() + num as f32;
        let pos = self.helmet_tail([x, y]);
        let tex = self.tex(&format!("Images/Armor_Head_{}", b.head));
        self.quad(sh, tex, pos, hf, c, self.hv);
    }

    /// `DrawPlayer_06_NormalHats`.
    fn l06(&mut self) {
        let b = self.b;
        if b.head == 270 {
            self.capricorn();
        } else if b.head == 265 {
            self.badgers_hat();
        } else if b.head == 282 {
            self.dead_cells();
        } else {
            if !self.helmet_is_normal {
                return;
            }
            let hf = self.hair_frame();
            let (c, sh) = self.armour_colour_shader();
            let pos = self.helmet_tail(self.base());
            let tex = self.tex(&format!("Images/Armor_Head_{}", b.head));
            self.quad(sh, tex, pos, hf, c, self.hv);
            if b.head == 109 {
                let t = self.tex("Images/Extra_276");
                self.quad(0, t, pos, hf, c, self.hv);
            }
            if b.head != 271 {
                return;
            }
            let num = tv_screen(&b.tv);
            if num == 0 {
                return;
            }
            let mut frame_y = b.misc_counter % 20 / 5;
            if num == 5 {
                frame_y = 0;
                if b.eye_frame > 0 {
                    frame_y = 2;
                }
            }
            let tex = self.tex("Images/Glow_309");
            let src = match tex.as_ref() {
                Some(t) => frame_tex_off(t, 6, 4, num, frame_y, -2, 0),
                None => {
                    self.note("head-only texture missing from the asset table");
                    return;
                }
            };
            let pos = self.helmet_tail(self.base());
            self.quad(b.c_head, tex, pos, src, self.armour, self.hv);
        }
    }

    /// `DrawPlayer_07_JustHair`.
    fn l07(&mut self) {
        if !self.helmet_is_normal && !self.helmet_is_over_full_hair && !self.helmet_is_tall && !self.hide_hair {
            let hf = self.hair_frame_up();
            let hc = self.hair_colour();
            let pos = add(self.tail(self.base()), self.hair_off);
            let tex = players_hair_tex(self.env, self.b.hair);
            self.quad(self.b.hair_dye_packed, tex, pos, hf, hc, self.hv);
        }
    }

    /// `DrawPlayer_08_FaceAcc`.
    fn l08(&mut self) {
        let b = self.b;
        let beard = self.env.extra.beard;
        if beard > 0 && !crate::player_head::BEARD_PREVENT.contains(&b.head) {
            let c = if (2..=4).contains(&beard) { self.hair_colour() } else { self.armour };
            let pos = add(crate::player_head::beard_helmet_offset(b.head, self.dirs), self.tail(self.base()));
            let tex = self.tex(&format!("Images/Acc_Beard_{beard}"));
            self.quad(b.copied.beard, tex, pos, self.bfm, c, self.hv);
        }
        let flag2 = b.head == 287;
        if b.face > 0 && b.face < FACE_COUNT && !FACE_UNDER_HAIR.contains(&b.face) && (b.face != 23 || !flag2) {
            let v = mul(face_draw_offset(b.face, b.head, self.dirs), self.dirs);
            let pos = self.tail(add(v, self.ibase()));
            let tex = self.tex(&format!("Images/Acc_Face_{}", b.face));
            self.quad(b.c_face, tex, pos, self.bfm, self.armour, self.hv);
        }
        let mut flag3 = b.face_mask > 0 && b.face_mask < FACE_COUNT;
        if flag3 && b.head > 0 && b.head < HEAD_COUNT && (MASK_PREVENT.contains(&b.head) || MASK_UNDER_HEAD.contains(&b.head)) {
            flag3 = false;
        }
        if flag3 {
            let v = mul(face_draw_offset(b.face_mask, b.head, self.dirs), self.dirs);
            let pos = self.tail(add(v, self.ibase()));
            let tex = self.tex(&format!("Images/Acc_Face_{}", b.face_mask));
            self.quad(b.c_face_mask, tex, pos, self.bfm, self.armour, self.hv);
        }
        let mut flag4 = b.face_flower > 0 && b.face_flower < FACE_COUNT;
        if flag4 && b.head > 0 && b.head < HEAD_COUNT && FLOWER_PREVENT.contains(&b.head) {
            flag4 = false;
        }
        if flag4 {
            let v = mul(face_draw_offset(b.face_flower, b.head, self.dirs), self.dirs);
            let pos = self.tail(add(v, self.ibase()));
            let tex = self.tex(&format!("Images/Acc_Face_{}", b.face_flower));
            self.quad(b.c_face_flower, tex, pos, self.bfm, self.armour, self.hv);
        }
        if b.has_unicorn_horn {
            let pos = self.tail(self.base());
            let tex = self.tex("Images/Extra_143");
            self.quad(b.c_unicorn_horn, tex, pos, self.bfm, self.armour, self.hv);
        }
        if b.has_angel_halo {
            let pos = self.tail(self.ibase());
            let tex = self.tex("Images/Acc_Face_7");
            self.quad(b.c_angel_halo, tex, pos, self.bfm, Rgba { r: 200, g: 200, b: 200, a: 200 }, self.hv);
        }
    }
}
