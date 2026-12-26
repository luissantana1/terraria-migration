//! The game's content, read from the user's own Terraria install at runtime (PLATFORM_ARCHITECTURE.md §7;
//! plans/66-assets.md). Nothing here is ever redistributed: the repository holds no game data, and the tests build
//! their XNB files by hand.
//!
//! - [`AssetRoot`]: finds `Content/` and resolves keys such as `Images/Tiles_1` (exact case first, then a cached
//!   case-insensitive scan; `..` rejected).
//! - [`xnb`]: the container (versions 4 and 5, LZX).
//! - [`Texture`], [`Font`] (ReLogic's `DynamicSpriteFont`), [`Sound`]: the object readers.
//! - [`dotnet`]: the files inside the game's program (its texts).
//! - [`stream`]: the asset thread that reads and decodes off the render thread.
//! - [`xact`]: the XACT wave bank reader (music; plan 70, step 8h1).
//! - [`atlas`]: edge extrusion for the texture atlas (the packer is `trs_render::atlas`).

pub mod atlas;
pub mod dotnet;
pub mod extract;
pub mod font;
pub mod root;
pub mod sound;
pub mod stream;
pub mod texture;
pub mod xact;
pub mod xnb;

pub use font::{Font, Glyph, Placed};
pub use root::AssetRoot;
pub use sound::Sound;
pub use texture::Texture;

#[derive(Debug, Clone, PartialEq)]
pub enum AssetError {
    /// No install found; carries the paths searched.
    NoInstall(Vec<String>),
    NotFound(String),
    BadKey(String),
    Io(String),
    Truncated,
    Corrupt(String),
    Unsupported(String),
    /// The file holds a different type than asked for.
    WrongType { expected: &'static str, found: String },
}

impl std::fmt::Display for AssetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AssetError::NoInstall(paths) => write!(f, "no Terraria install found; searched: {}", paths.join(", ")),
            AssetError::NotFound(k) => write!(f, "asset not found: {k}"),
            AssetError::BadKey(k) => write!(f, "bad asset key: {k}"),
            AssetError::Io(e) => write!(f, "I/O: {e}"),
            AssetError::Truncated => f.write_str("truncated file"),
            AssetError::Corrupt(e) => write!(f, "corrupt file: {e}"),
            AssetError::Unsupported(e) => write!(f, "unsupported: {e}"),
            AssetError::WrongType { expected, found } => write!(f, "expected {expected}, found {found}"),
        }
    }
}

impl std::error::Error for AssetError {}
