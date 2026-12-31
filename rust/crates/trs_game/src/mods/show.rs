//! Plan 82, 14d and 14e: what mods want to have shown and heard: their music, texts, boxes and pictures in the world or on the window, layers of
//! vanilla's interface they put something else in the place of, the color of the sky and their shaders. Said anew each tick, from `player_draw` of the one
//! who plays here; the window gets it when it changes (kind 0x9C).

use super::hooks::{Of, Player};
use crate::game::Game;
use super::reach::numbers::world;
use std::cell::{Cell, RefCell};
pub use terraria_rs::item::modded::{place, Drawn, DrawnWhat, Show};

#[derive(Default)]
pub struct Shown {
    now: RefCell<Show>,
    /// What the window has.
    sent: RefCell<Show>,
    view: Cell<View>,
    /// What was typed since a mod asked last: a control character for a key that is no letter (8, 13, 27, 127; 17 to 20 the arrows, 1 and 5 home and end).
    typed: RefCell<String>,
    /// Since the last tick, in 120ths of a notch.
    wheel: Cell<i32>,
    sizes: RefCell<std::collections::HashMap<String, (i32, i32)>>,
    /// The names of the mods' pictures: large mods have thousands, and each one drawn is looked up.
    names: std::cell::OnceCell<std::collections::HashSet<String>>,
}

/// The window of the one who plays here, for what mods draw on it: its size and the pointer in its own points, how large the interface is, and what is held.
#[derive(Clone, Copy, Default)]
struct View {
    size: [i32; 2],
    scale: f32,
    pointer: [i32; 2],
    /// Left button, right button, shift, alt, control, middle button.
    held: u8,
    /// Buttons that were down since something was drawn last, however short.
    pressed: u8,
    /// What item vanilla's own windows have at the pointer, how many, and its word (prefix).
    hovered: [i32; 3],
}
/// The window has told (action 13).
pub fn look(g: &Game, f: &[u8]) -> Option<()> {
    let n = |at: usize| Some(i32::from_le_bytes(f.get(at..at + 4)?.try_into().ok()?));
    let (held, scale) = (*f.get(2)?, f32::from_bits(n(12)? as u32));
    let pressed = g.mods.shown.view.get().pressed | held;
    g.mods.shown.view.set(View { size: [n(4)?, n(8)?], scale: if scale.is_finite() { scale.clamp(0.1, 10.0) } else { 1.0 }, pointer: [n(16)?, n(20)?], held, pressed, hovered: [n(24)?, n(28)?, n(32)?] });
    Some(())
}
/// The wheel over something of a mod, in 120ths of a notch, and what was typed (action 14).
pub fn turned(g: &Game, f: &[u8]) -> Option<()> {
    let s = &g.mods.shown;
    s.wheel.set(s.wheel.get().saturating_add(i32::from_le_bytes(f.get(4..8)?.try_into().ok()?).clamp(-12_000, 12_000)));
    let n = u16::from_le_bytes([*f.get(8)?, *f.get(9)?]) as usize;
    let mut t = s.typed.borrow_mut();
    if t.len() < 4096 {
        t.push_str(&String::from_utf8_lossy(f.get(10..10 + n)?));
    }
    Some(())
}
/// What was typed, once.
pub fn typed(g: &Game) -> String {
    g.mods.shown.typed.take()
}
pub fn write_on(g: &Game) {
    g.mods.shown.now.borrow_mut().writing = true;
}
pub fn hint(g: &Game, t: &str, kind: i32, stack: i32) {
    g.mods.shown.now.borrow_mut().hint = Some((t.to_string(), kind, stack));
}
pub fn hovered(g: &Game) -> [i32; 3] {
    g.mods.shown.view.get().hovered
}
pub fn view(g: &Game, field: i32) -> Option<f64> {
    let v = g.mods.shown.view.get();
    Some(match field {
        world::VIEW_WIDTH => v.size[0] as f64,
        world::VIEW_HEIGHT => v.size[1] as f64,
        world::VIEW_SCALE => v.scale as f64,
        world::POINTER_X => v.pointer[0] as f64,
        world::POINTER_Y => v.pointer[1] as f64,
        world::POINTER_LEFT => (v.pressed & 1) as f64,
        world::POINTER_RIGHT => (v.pressed >> 1 & 1) as f64,
        world::SHIFT => (v.held >> 2 & 1) as f64,
        world::ALT => (v.held >> 3 & 1) as f64,
        world::CONTROL => (v.held >> 4 & 1) as f64,
        world::POINTER_MIDDLE => (v.pressed >> 5 & 1) as f64,
        world::WHEEL => g.mods.shown.wheel.get() as f64,
        _ => return None,
    })
}

/// More than a window can sensibly show: the rest is left out.
const MOST_DRAWN: usize = 16384;

fn me(g: &Game) -> Option<Player> {
    let p = (g.main.net_mode.get() != 2).then(|| g.main.player.get().at(g.main.my_player.get() as usize).get())?;
    p.active.get().then_some(p)
}

/// After each tick, where somebody plays.
pub fn tick(g: &Game) {
    let l = &g.mods.loaded;
    if l.mods.is_empty() {
        return;
    }
    let mut new = Show::default();
    let me = me(g);
    // A boss has its own music, also in a biome of a mod.
    let boss = || (0..200).map(|i| g.main.npc.get().at(i).get()).any(|n| n.active.get() && n.boss.get());
    if let Some(m) = me.as_ref().and_then(|p| super::biomes::music(g, p)).filter(|_| !boss()) {
        new.music = m;
    }
    g.mods.shown.now.replace(new);
    if let Some(p) = me {
        g.mods.who(Of::Player, 0).iter().for_each(|m| m.draw(g, &p));
    }
    let v = g.mods.shown.view.get();
    g.mods.shown.view.set(View { pressed: v.held, ..v });
    g.mods.shown.wheel.set(0);
    if !g.mods.shown.now.borrow().writing {
        g.mods.shown.typed.take();
    }
}
/// For the window, if it is new.
pub fn now(g: &Game) -> Show {
    g.mods.shown.now.borrow().clone()
}
pub fn frame(g: &Game) -> Option<Vec<u8>> {
    let now = g.mods.shown.now.borrow();
    if *now == *g.mods.shown.sent.borrow() {
        return None;
    }
    g.mods.shown.sent.replace(now.clone());
    Some(terraria_rs::item::modded::show_frame(&now))
}

/// `{key:name}` in a text is a key of the mod itself, `{key:mod:name}` one of any.
pub fn own_keys(of: &str, t: &str) -> String {
    let mut parts = t.split("{key:");
    let first = parts.next().unwrap_or_default().to_string();
    parts.fold(first, |s, p| s + "{key:" + &if p.split('}').next().is_some_and(|k| k.contains(':')) { p.to_string() } else { format!("{of}:{p}") })
}

/// The width and height of a picture of a mod: what its .png says at its beginning.
/// What stands for one of vanilla's pictures: the picture of a mod's own thing, or of the one it looks like.
fn instead(g: &Game, key: &str) -> Option<[i32; 2]> {
    use terraria_rs::item::modded::{size_of_picture, VANILLA_NPCS};
    let l = &g.mods.loaded;
    let of_file = |f: &std::path::Path| trs_assets::texture::size_of_file(&std::fs::read(f).ok()?);
    if let Some((_, f)) = l.replaced().find(|r| r.0 == key) {
        return of_file(f);
    }
    let (kind, id) = key.strip_prefix("Images/")?.rsplit_once('_')?;
    let id = id.parse::<i32>().ok()?;
    let (image, like) = match kind {
        "Item" => l.item(id).map(|i| (&i.image, i.like))?,
        "NPC" if id >= VANILLA_NPCS => l.npc(id).map(|n| (&n.image, n.like))?,
        _ => return None,
    };
    image.as_ref().map_or_else(|| size_of_picture(&format!("Images/{kind}_{like}")), |i| of_file(&i.0))
}
/// How large vanilla's pictures and letters are, out of the game's own files: the mods run here, and the window that draws is another program.
pub fn know_sizes() {
    use std::sync::OnceLock;
    use terraria_rs::item::modded;
    use trs_assets::{font::Font, root::AssetRoot, texture::size_of_file};
    static ROOT: OnceLock<Option<AssetRoot>> = OnceLock::new();
    static LETTERS: OnceLock<Option<[Font; 3]>> = OnceLock::new();
    fn read(key: &str) -> Option<Vec<u8>> {
        ROOT.get_or_init(|| AssetRoot::find().ok()).as_ref()?.read(key).ok()
    }
    fn font(n: usize) -> Option<&'static Font> {
        let one = |key| Some(Font { pages: vec![], ..Font::from_xnb(&read(key)?).ok()? });
        LETTERS.get_or_init(|| Some([one("Fonts/Item_Stack")?, one("Fonts/Mouse_Text")?, one("Fonts/Death_Text")?])).as_ref().map(|f| &f[n.min(2)])
    }
    fn wide(n: usize, t: &str) -> [f32; 2] {
        font(n).map_or([t.chars().count() as f32 * 10.0, 28.0], |f| f.measure_units(&t.encode_utf16().collect::<Vec<_>>()).into())
    }
    /// Without the marks for colors.
    fn plain(t: &str) -> String {
        let (mut out, mut rest) = (String::new(), t);
        while let Some(at) = rest.find("[c/") {
            let Some((to, end)) = rest[at..].find(':').and_then(|c| Some((at + c + 1, at + rest[at..].find(']').filter(|e| *e > c)?))) else { break };
            out.push_str(&rest[..at]);
            out.push_str(&rest[to..end]);
            rest = &rest[end + 1..];
        }
        out + rest
    }
    modded::set_sizes(Box::new(|key| size_of_file(&read(key)?)));
    modded::set_fonts(Box::new(|n, t| wide(n as usize, t)));
    modded::set_letters(Box::new(|t| wide(1, &plain(t))));
}
pub fn size_of(g: &Game, of: &str, name: &str) -> Result<(i32, i32), String> {
    use std::io::Read;
    let key = if name.contains(':') { name.to_string() } else { format!("{of}:{name}") };
    if let Some(s) = g.mods.shown.sizes.borrow().get(&key) {
        return Ok(*s);
    }
    if name.starts_with("Images/") {
        // One of vanilla's, or what stands for it. Without the game's files nobody knows: a square of the usual size.
        let size = instead(g, name).or_else(|| terraria_rs::item::modded::size_of_picture(name)).unwrap_or([32, 32]);
        g.mods.shown.sizes.borrow_mut().insert(key, (size[0], size[1]));
        return Ok((size[0], size[1]));
    }
    let (_, file) = g.mods.loaded.pictures().find(|(k, _)| *k == key).ok_or(format!("there is no picture {key}"))?;
    let mut b = [0u8; 24];
    std::fs::File::open(file).and_then(|mut f| f.read_exact(&mut b)).map_err(|e| format!("{key}: {e}"))?;
    let n = |at: usize| i32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
    let size = (n(16), n(20));
    g.mods.shown.sizes.borrow_mut().insert(key, size);
    Ok(size)
}

/// The number of a mod by its name.
fn number(g: &Game, of: &str) -> i32 {
    g.mods.loaded.mods.iter().position(|m| m.name == of).map_or(-1, |n| n as i32)
}
#[allow(clippy::too_many_arguments)]
pub fn draw(g: &Game, of: &str, place: i32, id: i32, at: [f32; 2], size: [f32; 2], color: i32, what: DrawnWhat) -> Result<(), String> {
    if !(place::BEHIND..=place::OVER_PROJECTILES).contains(&place) {
        return Err(format!("nothing is drawn at the place {place}"));
    }
    if at.iter().chain(&size).any(|v| !v.is_finite()) {
        return Err("a place that is no number".into());
    }
    let named = |p: String| {
        let key = if p.contains(':') { p } else { [of, ":", &p].concat() };
        let names = g.mods.shown.names.get_or_init(|| g.mods.loaded.pictures().map(|p| p.0.clone()).collect());
        if names.contains(&key) { Ok(key) } else { Err(format!("there is no picture {key}")) }
    };
    let what = match what {
        DrawnWhat::Picture(p) if !p.starts_with("Images/") => DrawnWhat::Picture(named(p)?),
        DrawnWhat::Sprite { picture, part, turn, origin, flip } if !picture.starts_with("Images/") => DrawnWhat::Sprite { picture: named(picture)?, part, turn, origin, flip },
        w => w,
    };
    let mut now = g.mods.shown.now.borrow_mut();
    if now.drawn.len() < MOST_DRAWN {
        now.drawn.push(Drawn { place, id, of: number(g, of), at, size, color: (color as u32).to_be_bytes(), what });
    }
    Ok(())
}
pub fn hide(g: &Game, layer: &str) {
    let mut now = g.mods.shown.now.borrow_mut();
    let layer = if layer.starts_with("Vanilla: ") { layer.to_string() } else { format!("Vanilla: {layer}") };
    // Vanilla's chain of layers holds rules too; without the pointer nothing could be clicked any more.
    if !layer.contains("Interface Logic") && !layer.ends_with("Cursor") && !now.hidden.contains(&layer) {
        now.hidden.push(layer);
    }
}
pub fn music(g: &Game, music: i32) {
    g.mods.shown.now.borrow_mut().music = music.max(0);
}
pub fn sky(g: &Game, color: [f32; 3], much: f32) {
    g.mods.shown.now.borrow_mut().sky = (much > 0.0).then(|| (color.map(|c| c.clamp(0.0, 1.0)), much.min(1.0)));
}
/// Light on every tile, beside what its wall gives.
pub fn light(g: &Game, more: [f32; 3]) {
    let now = &mut g.mods.shown.now.borrow_mut().light;
    (0..3).for_each(|i| now[i] = if more[i].is_finite() { (now[i] + more[i]).clamp(0.0, 1.0) } else { now[i] });
}
pub fn shader(g: &Game, of: &str, name: &str, with: [f32; 4]) -> Result<(), String> {
    let key = if name.contains(':') { name.to_string() } else { format!("{of}:{name}") };
    if !g.mods.loaded.shaders().any(|s| s.key == key) {
        return Err(format!("there is no shader {key}"));
    }
    let mut now = g.mods.shown.now.borrow_mut();
    now.shaders.retain(|s| s.0 != key);
    if with[0] > 0.0 {
        now.shaders.push((key, with));
    }
    Ok(())
}

/// Something of a mod was clicked: the mod's number, the thing's, and the button (0 left, 1 right).
pub fn clicked(g: &Game, of: i32, id: i32, button: i32) {
    let Some(p) = me(g) else { return };
    let Some(m) = usize::try_from(of).ok().and_then(|n| g.mods.loaded.mods.get(n)) else { return };
    g.mods.who(Of::Player, 0).iter().filter(|h| h.name() == m.name).for_each(|h| h.click(g, &p, id, button));
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_key_without_a_mod_is_its_own() {
        assert_eq!(super::own_keys("a", "Hold {key:Go} or {key:b:Go}: now"), "Hold {key:a:Go} or {key:b:Go}: now");
        assert_eq!(super::own_keys("a", "none"), "none");
    }
}
