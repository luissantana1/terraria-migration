//! One-time copy of the game's `Content/` from the install into the port's own folder, so the port runs with no
//! Steam install afterwards (user, 2026-12-10).
//!
//! Usage: `trs-extract-assets [--force]`
//! - Source: `TRS_CONTENT` when set, otherwise the usual Steam locations (never the port's own copy).
//! - Destination: `trs_assets::root::owned_content_dir()` (`$TRS_DATA/Content`, or `terraria-rs/Content` under the
//!   platform's data folder).
//! - `--force` replaces an existing copy (after the new one is complete).

use trs_assets::{extract, root, AssetRoot};

fn main() {
    let mut force = false;
    for a in std::env::args().skip(1) {
        match a.as_str() {
            "--force" => force = true,
            "-h" | "--help" => {
                println!("usage: trs-extract-assets [--force]\n  source: TRS_CONTENT or the Steam install\n  destination: TRS_DATA/Content or the platform data folder");
                return;
            }
            other => {
                eprintln!("unknown argument {other:?} (try --help)");
                std::process::exit(2);
            }
        }
    }
    let src = match AssetRoot::find_install() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    let Some(dest) = root::owned_content_dir() else {
        eprintln!("no home or data folder known; set TRS_DATA");
        std::process::exit(1);
    };
    eprintln!("copying {} -> {}", src.content_dir().display(), dest.display());
    match extract::extract(src.content_dir(), &dest, force) {
        Ok(r) => println!("extracted {} files, {} MB, to {}", r.files, r.bytes / (1024 * 1024), r.dest.display()),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
