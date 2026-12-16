//! The player, NPC and head icons of the map (plan 70, 8f2a): `Main.DrawPlayerMapIcon_CanBeSeen` (Main.cs 57262-57284),
//! `DrawNPCMapIcons3` (57285-57340), `DrawNPCMapIcons2` (57341-57421), `DrawNPCMapIcons` (57422-57494),
//! `DrawNPCMapIcon_CanBeSeen_Townie` (57495-57499), `DrawNPCHeadFriendly` and `DrawNPCHeadBoss` (57812-57825),
//! `GetPlayerHeadBordersColor` (57869-57889), `DrawPlayerDeathMarker` (57695-57715), and the inline minimap player loop of
//! `Main.DrawMap` (56877-56958, style 1, the head and the death marker of each player).
//!
//! Every draw is a sprite on the batch the caller opened. The head textures are caller inputs through [`MapHeads`]: a town or
//! boss head is the outlined texture of `OutlinedTextureRenderer` (vanilla draws the render target at its centre, with the
//! outline baked in) and the raw head's size (the hover box is the raw texture's size times the head scale, as vanilla reads
//! `TextureAssets.NpcHead[i].Width()`). A player head is the `MapHeadRenderer` target with the border colour baked in.
//! `None` for a head means the target is not ready (vanilla draws nothing and requests it) or the texture is missing.
//!
//! Out values: the hover text (`ref string mouseTextString`) and, for the player loops, the index of the player whose death
//! marker is under the mouse (vanilla then formats `Game.PlayerDeathTime` with the death time, which is the caller's text).
//!
//! Values the snapshot lacks are caller inputs (plan 70, 8e3 pattern): the town head index (`TownNPCProfiles.GetHeadIndexSafe`),
//! the boss head index, rotation and flip (`GetBossHeadTextureIndex`, `GetBossHeadRotation`, `GetBossHeadSpriteEffects`), the
//! boss position of the type 134 chain (the centre of up to 15 linked NPCs), the names, and the team colours (`Main.teamColor`).
//! No writes, no snapshot field, no input bit, no CALL op.
//!
//! Not here: the revenge markers (`NPC.RevengeManager.DrawMapIcons`, decision 6), the chat indicator (`Utils.DrawNotificationIcon`
//! on a town NPC's `nextDialogue`, see the status), `DrawMiscMapIcons` (8f2b) and the full map's gate (8f2d, 8f2e).

use trs_render::ui::{UiBatch, UiError, FLIP_HORIZONTALLY};

use crate::draw::{color_mul, Assets, Tex};

/// `TextureAssets.MapDeath` (`Images\MapDeath`, AssetInitializer.cs 637).
pub const MAP_DEATH: &str = "Images/MapDeath";

/// `Color.Transparent`.
pub const TRANSPARENT: [u8; 4] = [0, 0, 0, 0];

/// A head as the map needs it: the raw texture's size (the hover box) and the outlined texture to draw (`None` when not ready).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapHeadTex {
    pub raw_size: [u32; 2],
    pub outlined: Option<Tex>,
}

/// The head textures, by the caller. A town head is `NpcHead[i]`, a boss head `NpcHeadBoss[i]`, a player head the `MapHeadRenderer`
/// target of the player with the border colour baked in.
pub trait MapHeads {
    fn town_head(&self, head: i32) -> Option<MapHeadTex>;
    fn boss_head(&self, head: i32) -> Option<MapHeadTex>;
    fn player_head(&self, player: usize, border: [u8; 4]) -> Option<Tex>;
}

/// The per-player values the icons read (`Player` fields), for one frame.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerIcon {
    /// `whoAmI` (the slot).
    pub index: usize,
    pub active: bool,
    /// `ShouldNotDraw`.
    pub should_not_draw: bool,
    pub hostile: bool,
    pub team: i32,
    pub dead: bool,
    pub ghost: bool,
    pub show_last_death: bool,
    pub name: String,
    /// The map centre of the player: `(position.X + width / 2, position.Y + gfxOffY + height / 2)` as the map loop reads it.
    pub map_centre: [f32; 2],
    /// `lastDeathPostion`.
    pub last_death: [f32; 2],
}

/// The values of the player icons of one frame: the local player's slot, the team colours (`Main.teamColor`) and the net mode.
#[derive(Clone, Copy, Debug)]
pub struct HeadContext<'a> {
    /// `Main.myPlayer`.
    pub local: usize,
    /// `Main.netMode`.
    pub net_mode: i32,
    /// `Main.teamColor`, six entries.
    pub team_colors: &'a [[u8; 4]; 6],
}

/// `Main.DrawPlayerMapIcon_CanBeSeen` (57262-57284): the local player always; another player when active, not hidden, and either
/// both are not hostile or both are on the same non-zero team.
pub fn player_can_be_seen(ctx: &HeadContext, players: &[PlayerIcon], j: usize) -> bool {
    if j == ctx.local {
        return true;
    }
    let local = &players[ctx.local];
    let other = &players[j];
    if !other.active || other.should_not_draw {
        return false;
    }
    if !local.hostile && !other.hostile {
        return true;
    }
    local.team == other.team && other.team != 0
}

/// `Main.GetPlayerHeadBordersColor` (57869-57889): transparent for a ghost or a dead player and for a hostile player of another
/// team (or of no team); team colour 0 in single player; the team colour otherwise.
pub fn head_borders_colour(ctx: &HeadContext, local_team: i32, p: &PlayerIcon) -> [u8; 4] {
    if p.ghost || p.dead {
        return TRANSPARENT;
    }
    if ctx.net_mode == 0 {
        return ctx.team_colors[0];
    }
    if p.index == ctx.local {
        return ctx.team_colors[p.team as usize];
    }
    if p.hostile && (p.team != local_team || p.team == 0) {
        return TRANSPARENT;
    }
    ctx.team_colors[p.team as usize]
}

/// An NPC as the icons read it, for one frame. `town` is set for a town NPC whose head index is above 0 (`GetHeadIndexSafe`);
/// `boss` for an NPC with a boss head (`GetBossHeadTextureIndex` not -1).
#[derive(Clone, Debug, PartialEq)]
pub struct NpcIcon {
    pub active: bool,
    pub town: Option<TownHead>,
    pub boss: Option<BossIcon>,
    /// `FullName` (the hover of a town head) and `GivenOrTypeName` (the hover of a boss head).
    pub full_name: String,
    pub given_or_type_name: String,
}

/// A town NPC's head: `GetHeadIndexSafe`, the flip (`direction > 0`), and the position (`Center + (0, gfxOffY) + netOffset`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TownHead {
    pub head: i32,
    pub flip: bool,
    pub position: [f32; 2],
}

/// A boss head: the index, the rotation and flip, and the position (the type 134 chain's centre where it applies).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BossIcon {
    pub head: i32,
    pub rotation: f32,
    pub flip: bool,
    pub position: [f32; 2],
}

/// The colour of a head: `new Color(alpha, alpha, alpha, alpha)`.
fn head_colour(alpha: u8) -> [u8; 4] {
    [alpha, alpha, alpha, alpha]
}

/// One sprite of a head: the outlined texture at `pos`, origin at its centre, uniform scale, the flip and the rotation.
fn draw_head(batch: &mut UiBatch, tex: Tex, pos: [f32; 2], color: [u8; 4], rot: f32, scale: f32, flip: bool) -> Result<(), UiError> {
    let origin = [tex.size[0] as f32 / 2.0, tex.size[1] as f32 / 2.0];
    let fx = if flip { FLIP_HORIZONTALLY } else { 0 };
    batch.draw_at(tex.id, tex.size, None, pos, color, rot, origin, [scale, scale], fx, 0.0)
}

/// `Utils` head hover box (57422-57494): the raw texture's size times `head_scale`, centred on the position. Inclusive bounds.
fn head_hit(mouse: [i32; 2], pos: [f32; 2], raw: [u32; 2], head_scale: f32) -> bool {
    let x0 = pos[0] - (raw[0] as i32 / 2) as f32 * head_scale;
    let y0 = pos[1] - (raw[1] as i32 / 2) as f32 * head_scale;
    let x1 = x0 + raw[0] as f32 * head_scale;
    let y1 = y0 + raw[1] as f32 * head_scale;
    let (mx, my) = (mouse[0] as f32, mouse[1] as f32);
    mx >= x0 && mx <= x1 && my >= y0 && my <= y1
}

/// `DrawNPCHeadFriendly` (57812-57818) without the chat indicator (a gap, see the module doc).
fn draw_town_head(batch: &mut UiBatch, heads: &dyn MapHeads, head: i32, flip: bool, alpha: u8, head_scale: f32, pos: [f32; 2]) -> Result<(), UiError> {
    if let Some(tex) = heads.town_head(head).and_then(|h| h.outlined) {
        draw_head(batch, tex, pos, head_colour(alpha), 0.0, head_scale, flip)?;
    }
    Ok(())
}

/// `DrawNPCHeadBoss` (57819-57825).
fn draw_boss_head(batch: &mut UiBatch, heads: &dyn MapHeads, boss: BossIcon, alpha: u8, head_scale: f32, pos: [f32; 2]) -> Result<(), UiError> {
    if let Some(tex) = heads.boss_head(boss.head).and_then(|h| h.outlined) {
        draw_head(batch, tex, pos, head_colour(alpha), boss.rotation, head_scale, boss.flip)?;
    }
    Ok(())
}

/// `Main.DrawPlayerDeathMarker` (57695-57715), the full map's marker: drawn at the death position (centred, the marker's half
/// size as origin, scale `head_scale`); returns whether the mouse is over its box (the box of `28 * head_scale` at `-14`).
#[allow(clippy::too_many_arguments)]
pub fn draw_player_death_marker(batch: &mut UiBatch, assets: &Assets, mouse: [i32; 2], x: f32, y: f32, scale: f32, left: f32, top: f32, head_scale: f32, alpha: i32, death: [f32; 2]) -> Result<bool, UiError> {
    let tex = assets.get(MAP_DEATH);
    let mut num = (death[0] / 16.0 - left) * scale;
    let mut num2 = (death[1] / 16.0 - top) * scale;
    num += x;
    num2 += y;
    num2 -= 2.0 - scale / 5.0 * 2.0;
    num -= 10.0 * scale;
    num2 -= 10.0 * scale;
    let origin = [tex.size[0] as f32 * 0.5, tex.size[1] as f32 * 0.5];
    batch.draw_at(tex.id, tex.size, None, [num, num2], color_mul([255, 255, 255, 255], alpha as f32 / 255.0), 0.0, origin, [head_scale, head_scale], 0, 0.0)?;
    let num3 = num + 4.0 - 14.0 * head_scale;
    let num4 = num2 + 2.0 - 14.0 * head_scale;
    let num5 = num3 + 28.0 * head_scale;
    let num6 = num4 + 28.0 * head_scale;
    let (mx, my) = (mouse[0] as f32, mouse[1] as f32);
    Ok(mx >= num3 && mx <= num5 && my >= num4 && my <= num6)
}

/// `Main.DrawNPCMapIcons3` (57285-57340), the full map's pass with no hover: the town heads (head index above 0) and the boss heads,
/// each at its map position minus `10 * scale`.
pub fn draw_npc_icons3(batch: &mut UiBatch, heads: &dyn MapHeads, npcs: &[NpcIcon], x: f32, y: f32, scale: f32, alpha: u8, head_scale: f32) -> Result<(), UiError> {
    for npc in npcs.iter().filter(|n| n.active) {
        if let Some(t) = npc.town {
            let pos = [t.position[0] / 16.0 * scale + x - 10.0 * scale, t.position[1] / 16.0 * scale + y - 10.0 * scale];
            draw_town_head(batch, heads, t.head, t.flip, alpha, head_scale, pos)?;
        }
        if let Some(b) = npc.boss {
            let pos = [b.position[0] / 16.0 * scale + x - 10.0 * scale, b.position[1] / 16.0 * scale + y - 10.0 * scale];
            draw_boss_head(batch, heads, b, alpha, head_scale, pos)?;
        }
    }
    Ok(())
}

/// `Main.DrawNPCMapIcons` (57422-57494), the full map's pass with the hover: the positions of `draw_npc_icons3`. The hover text is a
/// town head's `FullName` or a boss head's `GivenOrTypeName`; a later icon overwrites an earlier one, as vanilla does.
#[allow(clippy::too_many_arguments)]
pub fn draw_npc_icons(batch: &mut UiBatch, heads: &dyn MapHeads, npcs: &[NpcIcon], mouse: [i32; 2], x: f32, y: f32, scale: f32, alpha: u8, head_scale: f32, text: &mut Option<String>) -> Result<(), UiError> {
    for npc in npcs.iter().filter(|n| n.active) {
        if let Some(t) = npc.town {
            if let Some(h) = heads.town_head(t.head) {
                let pos = [t.position[0] / 16.0 * scale + x - 10.0 * scale, t.position[1] / 16.0 * scale + y - 10.0 * scale];
                if head_hit(mouse, pos, h.raw_size, head_scale) {
                    *text = Some(npc.full_name.clone());
                }
                draw_town_head(batch, heads, t.head, t.flip, alpha, head_scale, pos)?;
            }
        }
        if let Some(b) = npc.boss {
            if let Some(h) = heads.boss_head(b.head) {
                let pos = [b.position[0] / 16.0 * scale + x - 10.0 * scale, b.position[1] / 16.0 * scale + y - 10.0 * scale];
                draw_boss_head(batch, heads, b, alpha, head_scale, pos)?;
                if head_hit(mouse, pos, h.raw_size, head_scale) {
                    *text = Some(npc.given_or_type_name.clone());
                }
            }
        }
    }
    Ok(())
}

/// The minimap's view of `DrawNPCMapIcons2` (57341-57421): a head's map position is `(position / 16 - left, top) * scale`, then `+ X2`
/// and `- 2 * scale / 5` on y, then `+ xOff`, `+ yOff`. A head is drawn only inside the minimap rectangle `rect` (`x + 12` to
/// `x + w - 16` and `y + 10` to `y + h - 14`, strict), for both the town heads and the boss heads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NpcMinimapIn {
    pub x2: f32,
    pub y2: f32,
    pub scale: f32,
    pub alpha: u8,
    pub x_off: f32,
    pub y_off: f32,
    pub left: f32,
    pub top: f32,
    pub head_scale: f32,
    /// The minimap rectangle (`miniMapX`, `miniMapY`, `miniMapWidth`, `miniMapHeight`).
    pub rect: [i32; 4],
}

impl NpcMinimapIn {
    fn place(&self, v: [f32; 2]) -> [f32; 2] {
        let mut x = (v[0] / 16.0 - self.left) * self.scale;
        let mut y = (v[1] / 16.0 - self.top) * self.scale;
        x += self.x2;
        y += self.y2;
        y -= 2.0 * self.scale / 5.0;
        x += self.x_off;
        y += self.y_off;
        [x, y]
    }

    fn inside(&self, p: [f32; 2]) -> bool {
        let [rx, ry, rw, rh] = self.rect.map(|v| v as f32);
        p[0] > rx + 12.0 && p[0] < rx + rw - 16.0 && p[1] > ry + 10.0 && p[1] < ry + rh - 14.0
    }
}

/// `Main.DrawNPCMapIcons2` (57341-57421): the minimap's NPC heads with their hover texts.
pub fn draw_npc_icons2(batch: &mut UiBatch, heads: &dyn MapHeads, npcs: &[NpcIcon], mouse: [i32; 2], m: &NpcMinimapIn, text: &mut Option<String>) -> Result<(), UiError> {
    for npc in npcs.iter().filter(|n| n.active) {
        if let Some(t) = npc.town {
            let pos = m.place(t.position);
            if m.inside(pos) {
                if let Some(h) = heads.town_head(t.head) {
                    if head_hit(mouse, pos, h.raw_size, m.head_scale) {
                        *text = Some(npc.full_name.clone());
                    }
                    draw_town_head(batch, heads, t.head, t.flip, m.alpha, m.head_scale, pos)?;
                }
            }
        }
        if let Some(b) = npc.boss {
            let pos = m.place(b.position);
            if m.inside(pos) {
                if let Some(h) = heads.boss_head(b.head) {
                    if head_hit(mouse, pos, h.raw_size, m.head_scale) {
                        *text = Some(npc.given_or_type_name.clone());
                    }
                    draw_boss_head(batch, heads, b, m.alpha, m.head_scale, pos)?;
                }
            }
        }
    }
    Ok(())
}

/// The minimap's map-space inputs of the player pass (`Main.DrawMap` style 1): `num12`, `num13` (the top left of the map view in
/// tiles), `num5` (the scale), `num3`, `num4` (the minimap's position, the `X` and `Y` of the draw), `num10`, `num11` (the pan), the
/// minimap rectangle and the head scale `num48`. The order of the float adds is vanilla's (`base` before the `-6`, `pan` after it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MinimapPlayersIn {
    pub top_left: [f32; 2],
    pub scale: f32,
    pub base: [f32; 2],
    pub pan: [f32; 2],
    pub rect: [i32; 4],
    pub head_scale: f32,
    pub alpha: u8,
}

/// The minimap's player pass of `Main.DrawMap` (56845-56951, the style 1 branch). Each player who can be seen gets a head at its
/// minimap position when alive and inside the rectangle (`x + 6` to `x + w - 16`, `y + 6` to `y + h - 14`; the hover names the
/// other players), and a death marker when `showLastDeath` (inside `x + 8` to `x + w - 18`, `y + 8` to `y + h - 16`). The returned
/// index is the player whose death marker is under the mouse (the caller formats `Game.PlayerDeathTime`).
#[allow(clippy::too_many_arguments)]
pub fn draw_minimap_players(
    batch: &mut UiBatch,
    assets: &Assets,
    heads: &dyn MapHeads,
    ctx: &HeadContext,
    players: &[PlayerIcon],
    mouse: [i32; 2],
    m: &MinimapPlayersIn,
    text: &mut Option<String>,
) -> Result<Option<usize>, UiError> {
    let [rx, ry, rw, rh] = m.rect.map(|v| v as f32);
    let (mx, my) = (mouse[0] as f32, mouse[1] as f32);
    let local_team = players.get(ctx.local).map_or(0, |p| p.team);
    let shift = 2.0 - m.scale / 5.0 * 2.0;
    let tex_death = assets.get(MAP_DEATH);
    let death_origin = [tex_death.size[0] as f32 * 0.5, tex_death.size[1] as f32 * 0.5];
    let death_colour = color_mul([255, 255, 255, 255], m.alpha as f32 / 255.0);
    let mut death_hover = None;
    for (j, p) in players.iter().enumerate() {
        if !player_can_be_seen(ctx, players, j) {
            continue;
        }
        let mut x = (p.map_centre[0] / 16.0 - m.top_left[0]) * m.scale;
        let mut y = (p.map_centre[1] / 16.0 - m.top_left[1]) * m.scale;
        x += m.base[0];
        y += m.base[1];
        x -= 6.0;
        y -= 6.0;
        y -= shift;
        x += m.pan[0];
        y += m.pan[1];
        if !p.dead && x > rx + 6.0 && x < rx + rw - 16.0 && y > ry + 6.0 && y < ry + rh - 14.0 {
            let border = head_borders_colour(ctx, local_team, p);
            if let Some(tex) = heads.player_head(p.index, border) {
                let origin = [tex.size[0] as f32 / 2.0, tex.size[1] as f32 / 2.0];
                batch.draw_at(tex.id, tex.size, None, [x, y], [255, 255, 255, 255], 0.0, origin, [m.head_scale, m.head_scale], 0, 0.0)?;
            }
            if j != ctx.local {
                let hx0 = x + 4.0 - 14.0 * m.head_scale;
                let hy0 = y + 2.0 - 14.0 * m.head_scale;
                let hx1 = hx0 + 28.0 * m.head_scale;
                let hy1 = hy0 + 28.0 * m.head_scale;
                if mx >= hx0 && mx <= hx1 && my >= hy0 && my <= hy1 {
                    *text = Some(p.name.clone());
                }
            }
        }
        if !p.show_last_death {
            continue;
        }
        let mut dx = (p.last_death[0] / 16.0 - m.top_left[0]) * m.scale;
        let mut dy = (p.last_death[1] / 16.0 - m.top_left[1]) * m.scale;
        dx += m.base[0];
        dy += m.base[1];
        dy -= shift;
        dx += m.pan[0];
        dy += m.pan[1];
        if dx > rx + 8.0 && dx < rx + rw - 18.0 && dy > ry + 8.0 && dy < ry + rh - 16.0 {
            batch.draw_at(tex_death.id, tex_death.size, None, [dx, dy], death_colour, 0.0, death_origin, [m.head_scale, m.head_scale], 0, 0.0)?;
            let hx0 = dx + 4.0 - 14.0 * m.head_scale - 4.0;
            let hy0 = dy + 2.0 - 14.0 * m.head_scale - 4.0;
            let hx1 = hx0 + 28.0 * m.head_scale;
            let hy1 = hy0 + 28.0 * m.head_scale;
            if mx >= hx0 && mx <= hx1 && my >= hy0 && my <= hy1 {
                death_hover = Some(j);
            }
        }
    }
    Ok(death_hover)
}

#[cfg(test)]
mod tests {
    use super::*;
    use trs_render::{Blend, SpriteSampler, TextureId};
    use trs_render::ui::UiCall;

    /// Town head 1 and 2 are 20 by 20 raw, drawn as 24 by 24 outlined targets; boss head 2 is 30 by 30, drawn 34 by 34.
    struct Heads;

    impl MapHeads for Heads {
        fn town_head(&self, head: i32) -> Option<MapHeadTex> {
            Some(MapHeadTex { raw_size: [20, 20], outlined: Some(Tex { id: TextureId(10 + head as u32), size: [24, 24] }) })
        }
        fn boss_head(&self, head: i32) -> Option<MapHeadTex> {
            Some(MapHeadTex { raw_size: [30, 30], outlined: Some(Tex { id: TextureId(40 + head as u32), size: [34, 34] }) })
        }
        fn player_head(&self, _player: usize, _border: [u8; 4]) -> Option<Tex> {
            Some(Tex { id: TextureId(70), size: [20, 20] })
        }
    }

    fn assets() -> Assets {
        let mut a = Assets::new();
        a.add(MAP_DEATH, 14, 14);
        a
    }

    fn begun() -> UiBatch {
        let mut b = UiBatch::new();
        b.begin(Blend::Alpha, SpriteSampler::Linear, None).unwrap();
        b
    }

    fn town(head: i32, pos: [f32; 2]) -> NpcIcon {
        NpcIcon {
            active: true,
            town: Some(TownHead { head, flip: false, position: pos }),
            boss: None,
            full_name: "Guide".into(),
            given_or_type_name: String::new(),
        }
    }

    fn player(index: usize, team: i32, hostile: bool, centre: [f32; 2]) -> PlayerIcon {
        PlayerIcon {
            index,
            active: true,
            should_not_draw: false,
            hostile,
            team,
            dead: false,
            ghost: false,
            show_last_death: false,
            name: format!("p{index}"),
            map_centre: centre,
            last_death: [0.0, 0.0],
        }
    }

    const COLOURS: [[u8; 4]; 6] = [[1, 2, 3, 255], [10, 20, 30, 255], [40, 50, 60, 255], [0, 0, 0, 255], [0, 0, 0, 255], [0, 0, 0, 255]];

    fn hctx() -> HeadContext<'static> {
        HeadContext { local: 0, net_mode: 1, team_colors: &COLOURS }
    }

    #[test]
    fn can_be_seen_follows_the_hostile_and_team_rule() {
        let c = hctx();
        let ps = vec![player(0, 0, false, [0.0; 2]), player(1, 0, false, [0.0; 2]), player(2, 0, true, [0.0; 2])];
        assert!(player_can_be_seen(&c, &ps, 0), "the local player always");
        assert!(player_can_be_seen(&c, &ps, 1), "neither is hostile");
        assert!(!player_can_be_seen(&c, &ps, 2), "hostile, the local is not, and not the same team");
        let ps2 = vec![player(0, 2, true, [0.0; 2]), player(1, 2, true, [0.0; 2]), player(2, 0, true, [0.0; 2])];
        assert!(player_can_be_seen(&c, &ps2, 1), "both hostile on the same non-zero team");
        assert!(!player_can_be_seen(&c, &ps2, 2), "team 0 does not count as a team");
        let mut hidden = player(1, 0, false, [0.0; 2]);
        hidden.should_not_draw = true;
        assert!(!player_can_be_seen(&c, &[player(0, 0, false, [0.0; 2]), hidden], 1));
    }

    #[test]
    fn borders_colour_follows_vanilla_order() {
        let c = hctx();
        let mut p = player(1, 1, false, [0.0; 2]);
        assert_eq!(head_borders_colour(&c, 0, &p), COLOURS[1], "net mode 1: the team colour");
        p.dead = true;
        assert_eq!(head_borders_colour(&c, 0, &p), TRANSPARENT, "dead: transparent");
        p.dead = false;
        p.hostile = true;
        assert_eq!(head_borders_colour(&c, 0, &p), TRANSPARENT, "hostile, another team");
        assert_eq!(head_borders_colour(&c, 1, &p), COLOURS[1], "hostile on the local team keeps its colour");
        let single = HeadContext { net_mode: 0, ..c };
        assert_eq!(head_borders_colour(&single, 0, &p), COLOURS[0], "single player: teamColor[0]");
    }

    #[test]
    fn npc_heads_are_drawn_at_their_centre_with_the_outline_target_size() {
        // Scale 1, X 0: the centre (160, 320) is (10, 20) on the map, then minus 10: (0, 10). The 24 by 24 target has origin 12, 12.
        let npcs = vec![town(1, [160.0, 320.0]), NpcIcon { active: false, ..town(2, [0.0, 0.0]) }];
        let mut b = begun();
        let mut text = None;
        draw_npc_icons(&mut b, &Heads, &npcs, [-500, -500], 0.0, 0.0, 1.0, 255, 1.0, &mut text).unwrap();
        assert_eq!(b.sprites().len(), 1, "the inactive NPC is skipped");
        assert_eq!(b.sprites()[0].dst, [0.0, 10.0, 24.0, 24.0]);
        assert_eq!(b.sprites()[0].origin, [12.0, 12.0]);
        assert_eq!(b.sprites()[0].src, [0.0, 0.0, 24.0, 24.0]);
        assert!(text.is_none(), "the mouse is far away");
    }

    #[test]
    fn town_head_hover_gives_the_full_name_inside_the_raw_box() {
        // The head is at (0, 10); the raw 20 by 20 box is -10..10 by 0..20, inclusive.
        let npcs = vec![town(1, [160.0, 320.0])];
        let mut b = begun();
        let mut text = None;
        draw_npc_icons(&mut b, &Heads, &npcs, [10, 20], 0.0, 0.0, 1.0, 255, 1.0, &mut text).unwrap();
        assert_eq!(text.as_deref(), Some("Guide"));
        let mut b2 = begun();
        let mut text2 = None;
        draw_npc_icons(&mut b2, &Heads, &npcs, [11, 20], 0.0, 0.0, 1.0, 255, 1.0, &mut text2).unwrap();
        assert!(text2.is_none(), "x 11 is outside the box");
    }

    #[test]
    fn boss_head_draws_with_rotation_flip_and_hover_name() {
        // Boss at (320, 160): (20, 10) minus 10 gives (10, 0). Raw 30 by 30 box is -5..25 by -15..15.
        let npcs = vec![NpcIcon {
            active: true,
            town: None,
            boss: Some(BossIcon { head: 2, rotation: 0.5, flip: true, position: [320.0, 160.0] }),
            full_name: String::new(),
            given_or_type_name: "Eye".into(),
        }];
        let mut b = begun();
        draw_npc_icons3(&mut b, &Heads, &npcs, 0.0, 0.0, 1.0, 128, 1.0).unwrap();
        assert_eq!(b.sprites().len(), 1);
        assert_eq!(b.sprites()[0].dst, [10.0, 0.0, 34.0, 34.0]);
        assert_eq!(b.sprites()[0].rot, 0.5);
        assert!(b.sprites()[0].flip_x);
        let mut b2 = begun();
        let mut text = None;
        draw_npc_icons(&mut b2, &Heads, &npcs, [20, 10], 0.0, 0.0, 1.0, 128, 1.0, &mut text).unwrap();
        assert_eq!(text.as_deref(), Some("Eye"));
    }

    #[test]
    fn minimap_npc_heads_are_drawn_only_inside_the_rectangle() {
        let npcs = vec![town(1, [160.0, 320.0]), town(1, [16.0 * 300.0, 16.0 * 300.0])];
        let m = NpcMinimapIn { x2: 0.0, y2: 0.0, scale: 1.0, alpha: 255, x_off: 0.0, y_off: 0.0, left: 0.0, top: 0.0, head_scale: 1.0, rect: [0, 0, 240, 240] };
        let inside = vec![town(1, [16.0 * 50.0, 16.0 * 50.0])];
        let mut b = begun();
        let mut text = None;
        draw_npc_icons2(&mut b, &Heads, &npcs, [-500, -500], &m, &mut text).unwrap();
        assert_eq!(b.sprites().len(), 0, "x 10 is not past x + 12, x 300 is past the right edge");
        draw_npc_icons2(&mut b, &Heads, &inside, [-500, -500], &m, &mut text).unwrap();
        assert_eq!(b.sprites().len(), 1, "(50, 49.6) is inside the rectangle");
        assert!((b.sprites()[0].dst[1] - 49.6).abs() < 1e-4, "the y shift is 2 * scale / 5");
    }

    #[test]
    fn minimap_players_draw_a_head_and_a_death_marker_inside_the_rectangle() {
        let a = assets();
        let local = player(0, 0, false, [16.0 * 50.0, 16.0 * 50.0]);
        let mut other = player(1, 0, false, [16.0 * 100.0, 16.0 * 100.0]);
        other.show_last_death = true;
        other.last_death = [16.0 * 100.0, 16.0 * 100.0];
        let players = vec![local, other];
        let m = MinimapPlayersIn { top_left: [0.0, 0.0], scale: 1.0, base: [0.0, 0.0], pan: [0.0, 0.0], rect: [0, 0, 240, 240], head_scale: 1.0, alpha: 255 };
        let mut b = begun();
        let mut text = None;
        // Local: x = 50 - 6 = 44, y = 50 - 6 - 1.6 = 42.4: a head (alive, inside). Other: x = 94, y = 92.4 and a death marker at (100, 98.4).
        let death = draw_minimap_players(&mut b, &a, &Heads, &hctx(), &players, [-500, -500], &m, &mut text).unwrap();
        assert_eq!(death, None);
        let textures = b.calls().iter().filter(|c| matches!(c, UiCall::Texture { .. })).count();
        assert_eq!(textures, 3, "two heads and one death marker");
        assert!(text.is_none());
        let d: Vec<[f32; 4]> = b.sprites().iter().map(|s| s.dst).collect();
        assert_eq!(d.len(), 3);
        assert!((d[0][0] - 44.0).abs() < 1e-4 && (d[0][1] - 42.4).abs() < 1e-4, "the local head");
        assert!((d[1][0] - 94.0).abs() < 1e-4 && (d[1][1] - 92.4).abs() < 1e-4, "the other head");
        assert!((d[2][0] - 100.0).abs() < 1e-4 && (d[2][1] - 98.4).abs() < 1e-4, "the death marker");
    }

    #[test]
    fn full_map_death_marker_hover_box_and_draw() {
        let a = assets();
        let mut b = begun();
        // Position: (160 / 16 - 0) * 1 = 10 on both axes, then x = 10 - 10 = 0 and y = 10 - 1.6 - 10 = -1.6.
        let hit = draw_player_death_marker(&mut b, &a, [0, 0], 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 255, [160.0, 160.0]).unwrap();
        // The box runs from x 0 + 4 - 14 = -10 for 28 wide, so the origin (0, 0) is inside.
        assert!(hit);
        assert_eq!(b.sprites().len(), 1);
        assert_eq!(b.sprites()[0].dst[0], 0.0);
        assert!((b.sprites()[0].dst[1] + 1.6).abs() < 1e-4);
    }
}
