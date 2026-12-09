//! Plan 69 (7e1): vanilla's player draw layers as an **ordered list that mods can read and insert into** (PLATFORM_ARCHITECTURE.md
//! §10, the draw layer list). The order is vanilla's: `LegacyPlayerRenderer.DrawPlayer_UseNormalLayers` (the full player draw,
//! 67 layer calls with their `if` conditions) and the head-only list in `DrawPlayerHead` (10 calls). The table is generated from
//! the pristine source by `tools/gen-player-layer-order.py` (`player_layer_table.rs`); this module builds the registry from it.
//!
//! How a mod reads or changes the list (the API):
//!   1. `PlayerLayerRegistry::vanilla()` builds both lists; `list(LayerList::Main)` reads them in draw order;
//!   2. `insert_before(list, "DrawPlayer_12_Skin", layer)` / `insert_after(...)` add a layer next to a vanilla one. The anchor is
//!      the layer's id: the vanilla call's short name, with `#n` (from 1) when the call appears more than once in the list
//!      (`DrawPlayer_27_HeldItem#2` is the second of its three calls, `DrawPlayer_extra_TorsoPlus#1` the first of its six);
//!   3. a mod layer carries its own `id` (use "Mod:Name"), an empty `call`, and a `draw` function (`LayerDraw`), or none (the
//!      layer is then listed as not ported, see `render_all_layers`).
//! There is no parent/child tree in vanilla: the layers are one flat list, and the `extra_*` brackets (TorsoPlus/Minus,
//! MountPlus/Minus) are layers themselves. Their `kind` is `bracket:<name>`; `render` marks RenderAllLayers (the head list's last
//! call). The conditions are kept as vanilla's text and evaluated by [`cond_holds`].
//!
//! `render_all_layers` runs the list in order: each layer whose condition holds is run (its `draw`, when it has one) or counted as
//! not ported. In 7e1 no vanilla layer has a draw (7e3-7e7 port them); the report says which layers would run.

use crate::player_drawset::{PlayerDrawSet, WeaponDrawOrder};
use crate::player_layer_table::{VanillaLayer, VANILLA_HEAD, VANILLA_MAIN};

/// A layer's draw: it reads and writes the draw set (vanilla's `ref PlayerDrawSet drawinfo`).
pub type LayerDraw = fn(&mut PlayerDrawSet);

/// Which ordered list: the full player draw (`DrawPlayer_UseNormalLayers`) or the head-only draw (`DrawPlayerHead`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerList {
    Main,
    Head,
}

/// One entry of the list.
/// The `draw` field compares by function address: equal layers are the same entry, which is all the list needs.
#[allow(unpredictable_function_pointer_comparisons)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerLayer {
    /// Unique within its list (see the module doc for the vanilla ids).
    pub id: String,
    /// The vanilla call (`Class.Method`); empty for a mod's layer.
    pub call: String,
    /// The conditions around the call, as vanilla writes them; empty = always.
    pub cond: String,
    /// "" (a layer), `bracket:<name>` (the `extra_*` brackets), or `render` (RenderAllLayers).
    pub kind: String,
    /// The draw, when the layer is ported (`None` in 7e1 for every vanilla layer).
    pub draw: Option<LayerDraw>,
}

/// An insert or lookup that failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LayerError {
    UnknownAnchor(String),
    DuplicateId(String),
}

/// The two ordered lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerLayerRegistry {
    main: Vec<PlayerLayer>,
    head: Vec<PlayerLayer>,
}

/// Vanilla's table as layers. The id is the short call name; when the same call appears more than once in the list, every
/// occurrence is numbered from 1 (`DrawPlayer_27_HeldItem#1`, `#2`, `#3`).
fn vanilla_list(table: &[VanillaLayer]) -> Vec<PlayerLayer> {
    let mut seen: Vec<(&str, usize)> = Vec::new();
    let total = |call: &str| table.iter().filter(|v| v.call == call).count();
    let mut out = Vec::with_capacity(table.len());
    for v in table {
        let short = v.call.split('.').nth(1).unwrap_or(v.call);
        let n = match seen.iter_mut().find(|(c, _)| *c == v.call) {
            Some(entry) => {
                entry.1 += 1;
                entry.1
            }
            None => {
                seen.push((v.call, 1));
                1
            }
        };
        let id = if total(v.call) > 1 { format!("{short}#{n}") } else { short.to_string() };
        out.push(PlayerLayer {
            id,
            call: v.call.to_string(),
            cond: v.cond.to_string(),
            kind: v.kind.to_string(),
            draw: None,
        });
    }
    out
}

impl PlayerLayerRegistry {
    /// The registry with vanilla's two lists and no mod layers.
    pub fn vanilla() -> Self {
        PlayerLayerRegistry { main: vanilla_list(VANILLA_MAIN), head: vanilla_list(VANILLA_HEAD) }
    }

    fn list_mut(&mut self, list: LayerList) -> &mut Vec<PlayerLayer> {
        match list {
            LayerList::Main => &mut self.main,
            LayerList::Head => &mut self.head,
        }
    }

    /// The list in draw order.
    pub fn list(&self, list: LayerList) -> &[PlayerLayer] {
        match list {
            LayerList::Main => &self.main,
            LayerList::Head => &self.head,
        }
    }

    /// The index of a layer by id.
    pub fn position(&self, list: LayerList, id: &str) -> Option<usize> {
        self.list(list).iter().position(|l| l.id == id)
    }

    /// Inserts `layer` before the layer with id `anchor`; returns its index. Ids stay unique within the list.
    pub fn insert_before(&mut self, list: LayerList, anchor: &str, layer: PlayerLayer) -> Result<usize, LayerError> {
        self.insert_at(list, anchor, layer, false)
    }

    /// Inserts `layer` after the layer with id `anchor`; returns its index.
    pub fn insert_after(&mut self, list: LayerList, anchor: &str, layer: PlayerLayer) -> Result<usize, LayerError> {
        self.insert_at(list, anchor, layer, true)
    }

    fn insert_at(&mut self, list: LayerList, anchor: &str, layer: PlayerLayer, after: bool) -> Result<usize, LayerError> {
        let at = self.position(list, anchor).ok_or_else(|| LayerError::UnknownAnchor(anchor.to_string()))?;
        if self.position(list, &layer.id).is_some() {
            return Err(LayerError::DuplicateId(layer.id));
        }
        let index = if after { at + 1 } else { at };
        self.list_mut(list).insert(index, layer);
        Ok(index)
    }
}

/// The vanilla condition text, evaluated over the draw set. Supported: `&&`, `!`, parentheses, `==` / `!=` on
/// `WeaponDrawOrder` values and on the body id, and the boolean fields listed in [`bool_field`]. An unknown atom is an error
/// (the caller reports it; nothing is guessed).
pub fn cond_holds(cond: &str, d: &PlayerDrawSet) -> Result<bool, String> {
    let cond = cond.trim();
    if cond.is_empty() {
        return Ok(true);
    }
    let parts: Vec<&str> = split_top(cond, "&&");
    if parts.len() > 1 {
        for p in parts {
            if !cond_holds(p, d)? {
                return Ok(false);
            }
        }
        return Ok(true);
    }
    if let Some(rest) = cond.strip_prefix('!') {
        return Ok(!cond_holds(rest.trim(), d)?);
    }
    if cond.starts_with('(') && cond.ends_with(')') && matching_close(cond) == Some(cond.len() - 1) {
        return cond_holds(&cond[1..cond.len() - 1], d);
    }
    if let Some((lhs, rhs)) = cond.split_once("==") {
        return compare(lhs.trim(), rhs.trim(), d, true);
    }
    if let Some((lhs, rhs)) = cond.split_once("!=") {
        return compare(lhs.trim(), rhs.trim(), d, false);
    }
    bool_field(cond, d).ok_or_else(|| format!("unknown condition atom `{cond}`"))
}

/// Splits on `sep` outside parentheses.
fn split_top<'a>(s: &'a str, sep: &str) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0usize;
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => depth += 1,
            b')' => depth -= 1,
            _ => {}
        }
        if depth == 0 && s[i..].starts_with(sep) {
            out.push(s[start..i].trim());
            i += sep.len();
            start = i;
            continue;
        }
        i += 1;
    }
    out.push(s[start..].trim());
    out
}

/// The index of the `)` that closes the `(` at position 0.
fn matching_close(s: &str) -> Option<usize> {
    let mut depth = 0i32;
    for (i, b) in s.bytes().enumerate() {
        match b {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

fn compare(lhs: &str, rhs: &str, d: &PlayerDrawSet, eq: bool) -> Result<bool, String> {
    let same = if lhs == "drawInfo.weaponDrawOrder" {
        let want = match rhs {
            "WeaponDrawOrder.BehindBackArm" => WeaponDrawOrder::BehindBackArm,
            "WeaponDrawOrder.BehindFrontArm" => WeaponDrawOrder::BehindFrontArm,
            "WeaponDrawOrder.OverFrontArm" => WeaponDrawOrder::OverFrontArm,
            _ => return Err(format!("unknown WeaponDrawOrder `{rhs}`")),
        };
        d.weapon_draw_order == want
    } else if lhs == "drawInfo.drawPlayer.body" {
        let want: i32 = rhs.parse().map_err(|_| format!("bad body id `{rhs}`"))?;
        d.draw_player_body == want
    } else {
        return Err(format!("unknown comparison `{lhs}`"));
    };
    Ok(same == eq)
}

/// The boolean atoms of the vanilla conditions, read from the draw set.
fn bool_field(atom: &str, d: &PlayerDrawSet) -> Option<bool> {
    Some(match atom {
        "drawInfo.drawPlayer.wearsRobe" => d.wears_robe,
        "drawInfo.mountHandlesHeadDraw" => d.mount_handles_head_draw,
        "drawInfo.drawFrontAccInNeckAccLayer" => d.draw_front_acc_in_neck_acc_layer,
        "drawPlayer.ShouldNotDraw" => d.should_not_draw,
        _ => return None,
    })
}

/// What `render_all_layers` did for one list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RenderReport {
    /// Ids of the layers whose condition held and that have a draw (run, in order).
    pub ran: Vec<String>,
    /// Ids of the layers whose condition held and that have no draw yet (7e3-7e7 port them).
    pub not_ported: Vec<String>,
    /// Ids of the layers whose condition is not evaluable (an atom the draw set does not model): nothing is run for them.
    pub unknown: Vec<(String, String)>,
    /// Ids of the layers whose condition is false.
    pub skipped: Vec<String>,
}

/// RenderAllLayers over one list, in order: a layer whose condition holds runs its draw (or is counted as not ported).
pub fn render_all_layers(reg: &PlayerLayerRegistry, list: LayerList, d: &mut PlayerDrawSet) -> RenderReport {
    let mut report = RenderReport::default();
    for layer in reg.list(list) {
        match cond_holds(&layer.cond, d) {
            Err(e) => report.unknown.push((layer.id.clone(), e)),
            Ok(false) => report.skipped.push(layer.id.clone()),
            Ok(true) => match layer.draw {
                Some(f) => {
                    f(d);
                    report.ran.push(layer.id.clone());
                }
                None => report.not_ported.push(layer.id.clone()),
            },
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vanilla_counts_and_ids() {
        let reg = PlayerLayerRegistry::vanilla();
        assert_eq!(reg.list(LayerList::Main).len(), 67);
        assert_eq!(reg.list(LayerList::Head).len(), 10);
        assert!(reg.position(LayerList::Main, "DrawPlayer_27_HeldItem#1").is_some());
        assert_eq!(reg.position(LayerList::Main, "DrawPlayer_27_HeldItem"), None);
        assert!(reg.position(LayerList::Main, "DrawPlayer_27_HeldItem#2").is_some());
        assert!(reg.position(LayerList::Main, "DrawPlayer_27_HeldItem#3").is_some());
        assert!(reg.position(LayerList::Main, "DrawPlayer_12_Skin").is_some());
        // ids are unique within each list
        let mut ids: Vec<&str> = reg.list(LayerList::Main).iter().map(|l| l.id.as_str()).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), 67);
    }

    #[test]
    fn insert_before_and_after() {
        let mut reg = PlayerLayerRegistry::vanilla();
        let mod_layer = PlayerLayer { id: "Mod:Halo".into(), call: String::new(), cond: String::new(), kind: String::new(), draw: None };
        let at = reg.insert_before(LayerList::Main, "DrawPlayer_12_Skin", mod_layer.clone()).unwrap();
        assert_eq!(reg.list(LayerList::Main)[at + 1].id, "DrawPlayer_12_Skin");
        assert_eq!(reg.list(LayerList::Main).len(), 68);
        let after = reg.insert_after(LayerList::Main, "DrawPlayer_12_Skin", PlayerLayer { id: "Mod:Tag".into(), ..mod_layer.clone() }).unwrap();
        assert_eq!(after, reg.position(LayerList::Main, "DrawPlayer_12_Skin").unwrap() + 1);
        assert_eq!(reg.insert_before(LayerList::Main, "nope", mod_layer.clone()), Err(LayerError::UnknownAnchor("nope".into())));
        assert_eq!(reg.insert_before(LayerList::Main, "DrawPlayer_12_Skin", mod_layer), Err(LayerError::DuplicateId("Mod:Halo".into())));
    }

    #[test]
    fn conditions_evaluate() {
        let mut d = PlayerDrawSet::default();
        d.weapon_draw_order = WeaponDrawOrder::BehindFrontArm;
        d.draw_player_body = 10;
        d.wears_robe = false;
        assert_eq!(cond_holds("drawInfo.weaponDrawOrder == WeaponDrawOrder.BehindFrontArm", &d), Ok(true));
        assert_eq!(cond_holds("drawInfo.weaponDrawOrder == WeaponDrawOrder.OverFrontArm", &d), Ok(false));
        assert_eq!(cond_holds("!(drawInfo.drawPlayer.wearsRobe && drawInfo.drawPlayer.body != 166)", &d), Ok(true));
        d.wears_robe = true;
        d.draw_player_body = 166;
        assert_eq!(cond_holds("drawInfo.drawPlayer.wearsRobe && drawInfo.drawPlayer.body != 166", &d), Ok(false));
        assert_eq!(cond_holds("!(drawInfo.drawPlayer.wearsRobe && drawInfo.drawPlayer.body != 166)", &d), Ok(true));
        assert!(cond_holds("drawInfo.something", &d).is_err());
        assert_eq!(cond_holds("", &d), Ok(true));
    }

    #[test]
    fn render_reports_unported_layers() {
        let reg = PlayerLayerRegistry::vanilla();
        let mut d = PlayerDrawSet::default();
        let r = render_all_layers(&reg, LayerList::Main, &mut d);
        assert!(r.ran.is_empty());
        assert!(r.unknown.is_empty(), "{:?}", r.unknown);
        assert_eq!(r.not_ported.len() + r.skipped.len(), 67);
        // the default weapon order is BehindBackArm: the first held-item call holds, the other two do not
        assert!(r.not_ported.iter().any(|id| id == "DrawPlayer_27_HeldItem#1"));
        assert!(r.skipped.iter().any(|id| id == "DrawPlayer_27_HeldItem#2"));
    }
}
