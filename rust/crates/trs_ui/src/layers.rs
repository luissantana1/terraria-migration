//! The interface layers of vanilla (Main.SetupDrawInterfaceLayers, Main.cs 45645-45860), as data (plan 70, 8b2 slice 3).
//! A layer is a name, a scale type (the transform its draw runs under: `GameInterfaceLayer.Draw`) and its draw method, which
//! the drawing side supplies (`trs_client`, plans 70 8c1/8c2). Vanilla has no per-layer active flag: `DrawInterface` runs
//! each layer's `Draw()` in order and stops at the first one that returns false, and that return value is the flag.
//! Mods insert and remove layers by name (plan 70, mod-readiness: the layer table is data).

/// `InterfaceScaleType`: the transform a layer draws under.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScaleType {
    /// `Main.GameViewMatrix.ZoomMatrix` (after `PlayerInput.SetZoom_World`).
    Game,
    /// `Main.UIScaleMatrix` (after `PlayerInput.SetZoom_UI`).
    Ui,
    /// `Matrix.Identity` (after `PlayerInput.SetZoom_Unscaled`).
    None,
}

impl ScaleType {
    /// The name the probe prints.
    pub fn name(self) -> &'static str {
        match self {
            ScaleType::Game => "Game",
            ScaleType::Ui => "UI",
            ScaleType::None => "None",
        }
    }
}

/// One `GameInterfaceLayer` (or `LegacyGameInterfaceLayer`, which every vanilla layer is).
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    pub name: String,
    pub scale: ScaleType,
}

impl Layer {
    pub fn new(name: &str, scale: ScaleType) -> Self {
        Layer { name: name.to_string(), scale }
    }
}

/// The layer list of `DrawInterface` (`_gameInterfaceLayers`), in order.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerTable {
    layers: Vec<Layer>,
}

impl LayerTable {
    pub fn new(layers: Vec<Layer>) -> Self {
        LayerTable { layers }
    }

    /// Vanilla's 43 layers in their order (the `SetupDrawInterfaceLayers` array).
    pub fn vanilla() -> Self {
        LayerTable::new(vec![
        Layer::new("Vanilla: Interface Logic 1", ScaleType::Game),
        Layer::new("Vanilla: MP Player Names", ScaleType::Game),
        Layer::new("Vanilla: Emote Bubbles", ScaleType::Game),
        Layer::new("Vanilla: Entity Markers", ScaleType::Game),
        Layer::new("Vanilla: Smart Cursor Targets", ScaleType::Game),
        Layer::new("Vanilla: Laser Ruler", ScaleType::Game),
        Layer::new("Vanilla: Ruler", ScaleType::Game),
        Layer::new("Vanilla: Gamepad Lock On", ScaleType::Game),
        Layer::new("Vanilla: Tile Grid Option", ScaleType::Game),
        Layer::new("Vanilla: Town NPC House Banners", ScaleType::Game),
        Layer::new("Vanilla: Hide UI Toggle", ScaleType::Ui),
        Layer::new("Vanilla: Wire Selection", ScaleType::Ui),
        Layer::new("Vanilla: Capture Manager Check", ScaleType::Game),
        Layer::new("Vanilla: Ingame Options", ScaleType::Ui),
        Layer::new("Vanilla: Fancy UI", ScaleType::Ui),
        Layer::new("Vanilla: Achievement Complete Popups", ScaleType::Ui),
        Layer::new("Vanilla: Entity Health Bars", ScaleType::Game),
        Layer::new("Vanilla: Invasion Progress Bars", ScaleType::Ui),
        Layer::new("Vanilla: Map / Minimap", ScaleType::Ui),
        Layer::new("Vanilla: Diagnose Net", ScaleType::Ui),
        Layer::new("Vanilla: Sign Tile Bubble", ScaleType::Game),
        Layer::new("Vanilla: Hair Window", ScaleType::Ui),
        Layer::new("Vanilla: Dresser Window", ScaleType::Ui),
        Layer::new("Vanilla: NPC / Sign Dialog", ScaleType::Ui),
        Layer::new("Vanilla: Interface Logic 2", ScaleType::Game),
        Layer::new("Vanilla: Resource Bars", ScaleType::Ui),
        Layer::new("Vanilla: Interface Logic 3", ScaleType::Game),
        Layer::new("Vanilla: Inventory", ScaleType::Ui),
        Layer::new("Vanilla: Info Accessories Bar", ScaleType::Ui),
        Layer::new("Vanilla: Settings Button", ScaleType::Ui),
        Layer::new("Vanilla: Control Hints", ScaleType::Ui),
        Layer::new("Vanilla: Hotbar", ScaleType::Ui),
        Layer::new("Vanilla: Builder Accessories Bar", ScaleType::Ui),
        Layer::new("Vanilla: Radial Hotbars", ScaleType::Ui),
        Layer::new("Vanilla: Mouse Text", ScaleType::Ui),
        Layer::new("Vanilla: Player Chat", ScaleType::Ui),
        Layer::new("Vanilla: Death Text", ScaleType::Ui),
        Layer::new("Vanilla: Cursor", ScaleType::Ui),
        Layer::new("Vanilla: Debug Stuff", ScaleType::Ui),
        Layer::new("Vanilla: Mouse Item / NPC Head", ScaleType::Ui),
        Layer::new("Vanilla: Mouse Over", ScaleType::Game),
        Layer::new("Vanilla: Interact Item Icon", ScaleType::Ui),
        Layer::new("Vanilla: Interface Logic 4", ScaleType::Ui),
        ])
    }

    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }

    pub fn position(&self, name: &str) -> Option<usize> {
        self.layers.iter().position(|l| l.name == name)
    }

    /// Inserts a layer after the named one (appends when the name is not in the list). A mod's layer goes here.
    pub fn insert_after(&mut self, after: &str, layer: Layer) {
        match self.position(after) {
            Some(i) => self.layers.insert(i + 1, layer),
            None => self.layers.push(layer),
        }
    }

    /// Inserts a layer before the named one (appends when the name is not in the list).
    pub fn insert_before(&mut self, before: &str, layer: Layer) {
        match self.position(before) {
            Some(i) => self.layers.insert(i, layer),
            None => self.layers.push(layer),
        }
    }

    /// Replaces the first layer with this name by `layer` (name and scale); false when there is none.
    pub fn replace(&mut self, name: &str, layer: Layer) -> bool {
        match self.position(name) {
            Some(i) => {
                self.layers[i] = layer;
                true
            }
            None => false,
        }
    }

    /// Removes the first layer with this name; false when there is none.
    pub fn remove(&mut self, name: &str) -> bool {
        match self.position(name) {
            Some(i) => {
                self.layers.remove(i);
                true
            }
            None => false,
        }
    }

    /// `DrawInterface`: `while (enumerator.MoveNext() && enumerator.Current.Draw())`. Calls `draw` on each layer in order
    /// and stops after the first call that returns false. Returns how many layers ran (the one that returned false included).
    pub fn draw_all(&self, mut draw: impl FnMut(&Layer) -> bool) -> usize {
        let mut ran = 0;
        for layer in &self.layers {
            ran += 1;
            if !draw(layer) {
                break;
            }
        }
        ran
    }
}

/// A pre or post hook: runs around a layer's draw (a mod's overlay or a state tweak). It cannot stop the chain.
pub type LayerHook = Box<dyn FnMut(&Layer)>;
/// A replace hook: runs instead of the layer's own draw and returns what `Draw()` returns (false stops `DrawInterface`).
pub type LayerReplace = Box<dyn FnMut(&Layer) -> bool>;

/// The pre, post and replace hooks of the layer table, keyed by layer name (plan 70, mod-readiness: each entry has pre, post
/// and replace hooks). Hooks are separate from the table so the table stays plain data. A layer with no hook draws as in
/// vanilla; with a replace hook the vanilla draw is skipped (the last replace set wins), the pre hooks still run before it
/// and the post hooks after it, in the order they were added.
#[derive(Default)]
pub struct LayerHooks {
    pre: Vec<(String, LayerHook)>,
    post: Vec<(String, LayerHook)>,
    replace: Vec<(String, LayerReplace)>,
}

impl LayerHooks {
    pub fn new() -> Self {
        LayerHooks::default()
    }

    pub fn add_pre(&mut self, layer: &str, hook: LayerHook) {
        self.pre.push((layer.to_string(), hook));
    }

    pub fn add_post(&mut self, layer: &str, hook: LayerHook) {
        self.post.push((layer.to_string(), hook));
    }

    /// Sets the replace hook of a layer (a second set for the same name replaces the first).
    pub fn set_replace(&mut self, layer: &str, hook: LayerReplace) {
        self.replace.retain(|(n, _)| n != layer);
        self.replace.push((layer.to_string(), hook));
    }

    /// Drops every hook (pre, post, replace) of a layer; true when there was any.
    pub fn clear(&mut self, layer: &str) -> bool {
        let n = self.pre.len() + self.post.len() + self.replace.len();
        self.pre.retain(|(l, _)| l != layer);
        self.post.retain(|(l, _)| l != layer);
        self.replace.retain(|(l, _)| l != layer);
        n != self.pre.len() + self.post.len() + self.replace.len()
    }

    pub fn has_replace(&self, layer: &str) -> bool {
        self.replace.iter().any(|(n, _)| n == layer)
    }

    pub fn len(&self) -> usize {
        self.pre.len() + self.post.len() + self.replace.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Draws one layer: pre hooks, then the replace hook or `vanilla`, then post hooks. Returns the draw's result.
    pub fn draw_layer(&mut self, layer: &Layer, vanilla: &mut dyn FnMut(&Layer) -> bool) -> bool {
        for (n, h) in self.pre.iter_mut() {
            if *n == layer.name {
                h(layer);
            }
        }
        let result = match self.replace.iter_mut().find(|(n, _)| *n == layer.name) {
            Some((_, r)) => r(layer),
            None => vanilla(layer),
        };
        for (n, h) in self.post.iter_mut() {
            if *n == layer.name {
                h(layer);
            }
        }
        result
    }
}

impl LayerTable {
    /// `draw_all` with the hooks: `vanilla` is the drawing side's draw of a layer by name. Returns how many layers ran.
    pub fn draw_all_hooked(&self, hooks: &mut LayerHooks, mut vanilla: impl FnMut(&Layer) -> bool) -> usize {
        self.draw_all(|layer| hooks.draw_layer(layer, &mut vanilla))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// Re-derives the table from `Main.SetupDrawInterfaceLayers` (names, order, scale: the constructor's default is Game).
    fn pristine_layers() -> Option<Vec<Layer>> {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../pristine/Terraria/Main.cs");
        let src = std::fs::read_to_string(p).ok()?;
        let start = src.find("private void SetupDrawInterfaceLayers()")?;
        let end = start + src[start..].find("protected void DrawInterface(GameTime gameTime)")?;
        let body = &src[start..end];
        assert!(body.contains("new GameInterfaceLayer[43]"), "the array length literal changed");
        let key = "new LegacyGameInterfaceLayer(\"";
        let mut out = Vec::new();
        let chunks: Vec<&str> = body.split(key).skip(1).collect();
        for c in chunks {
            let name = &c[..c.find('"').unwrap()];
            let scale = if c.contains("InterfaceScaleType.UI)") {
                ScaleType::Ui
            } else if c.contains("InterfaceScaleType.None)") {
                ScaleType::None
            } else {
                assert!(!c.contains("InterfaceScaleType."), "unhandled scale in {name}");
                ScaleType::Game
            };
            out.push(Layer::new(name, scale));
        }
        Some(out)
    }

    #[test]
    fn vanilla_table_equals_pristine_main() {
        let Some(p) = pristine_layers() else { return };
        let t = LayerTable::vanilla();
        assert_eq!(p.len(), 43);
        assert_eq!(t.layers().len(), 43);
        for (i, (a, b)) in t.layers().iter().zip(p.iter()).enumerate() {
            assert_eq!(a, b, "layer {i}");
        }
        let ui = t.layers().iter().filter(|l| l.scale == ScaleType::Ui).count();
        let game = t.layers().iter().filter(|l| l.scale == ScaleType::Game).count();
        assert_eq!((game, ui), (p.iter().filter(|l| l.scale == ScaleType::Game).count(), p.iter().filter(|l| l.scale == ScaleType::Ui).count()));
    }

    #[test]
    fn add_remove_replace_by_name() {
        let mut t = LayerTable::vanilla();
        t.insert_after("Vanilla: Hotbar", Layer::new("Mod: After Hotbar", ScaleType::Ui));
        t.insert_before("Vanilla: Hotbar", Layer::new("Mod: Before Hotbar", ScaleType::Ui));
        let h = t.position("Vanilla: Hotbar").unwrap();
        assert_eq!(t.layers()[h - 1].name, "Mod: Before Hotbar");
        assert_eq!(t.layers()[h + 1].name, "Mod: After Hotbar");
        assert_eq!(t.layers().len(), 45);
        assert!(t.replace("Vanilla: Cursor", Layer::new("Mod: Cursor", ScaleType::None)));
        assert!(t.position("Vanilla: Cursor").is_none());
        assert_eq!(t.layers()[t.position("Mod: Cursor").unwrap()].scale, ScaleType::None);
        assert!(!t.replace("nope", Layer::new("x", ScaleType::Ui)));
        assert!(t.remove("Mod: After Hotbar") && t.remove("Mod: Before Hotbar") && !t.remove("Mod: After Hotbar"));
        t.insert_after("missing", Layer::new("Mod: Tail", ScaleType::Ui));
        assert_eq!(t.layers().last().unwrap().name, "Mod: Tail");
    }

    #[test]
    fn pre_post_replace_hooks() {
        let t = LayerTable::vanilla();
        let log: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
        let mut hooks = LayerHooks::new();
        let l = log.clone();
        hooks.add_pre("Vanilla: Hotbar", Box::new(move |x| l.borrow_mut().push(format!("pre {}", x.name))));
        let l = log.clone();
        hooks.add_post("Vanilla: Hotbar", Box::new(move |x| l.borrow_mut().push(format!("post {}", x.name))));
        let l = log.clone();
        hooks.set_replace("Vanilla: Inventory", Box::new(move |x| {
            l.borrow_mut().push(format!("replace {}", x.name));
            true
        }));
        let l = log.clone();
        let n = t.draw_all_hooked(&mut hooks, |x| {
            if x.name == "Vanilla: Hotbar" || x.name == "Vanilla: Inventory" {
                l.borrow_mut().push(format!("vanilla {}", x.name));
            }
            true
        });
        assert_eq!(n, 43);
        let log = log.borrow().clone();
        // Hotbar (32nd) comes after Inventory (28th): the replace skipped vanilla's inventory draw.
        assert_eq!(log, ["replace Vanilla: Inventory", "pre Vanilla: Hotbar", "vanilla Vanilla: Hotbar", "post Vanilla: Hotbar"]);
        assert_eq!(hooks.len(), 3);
        assert!(hooks.has_replace("Vanilla: Inventory"));
        assert!(hooks.clear("Vanilla: Inventory") && !hooks.clear("Vanilla: Inventory"));
        assert!(hooks.clear("Vanilla: Hotbar"));
        assert!(hooks.is_empty());
    }

    #[test]
    fn replace_result_stops_the_chain() {
        let t = LayerTable::vanilla();
        let mut hooks = LayerHooks::new();
        hooks.set_replace("Vanilla: Mouse Text", Box::new(|_| false));
        hooks.set_replace("Vanilla: Mouse Text", Box::new(|_| false));
        assert_eq!(hooks.len(), 1);
        let n = t.draw_all_hooked(&mut hooks, |_| true);
        assert_eq!(n, t.position("Vanilla: Mouse Text").unwrap() + 1);
    }
}
