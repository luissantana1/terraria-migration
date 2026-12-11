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
