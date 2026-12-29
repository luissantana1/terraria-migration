//! `load::kept`: a program of its own, as what is kept is one for all of a program.

use std::path::Path;
use trs_game::mods::load;

fn put(d: &Path, file: &str, text: &str) {
    let f = d.join(file);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, text).unwrap();
}

/// The menu's pages ask for the mods again and again: they are read only after a change of a file, or of which are enabled.
#[test]
fn mods_are_read_again_only_after_a_change() {
    let d = std::env::temp_dir().join(format!("trs-mods-kept-{}", std::process::id()));
    put(&d, "a/mod.toml", "name = \"a\"\nversion = \"1\"");
    put(&d, "b/mod.toml", "name = \"b\"");
    assert!(!load::is_kept(&d, false));
    let one = load::kept(&d, false);
    assert!(load::is_kept(&d, false) && load::is_kept(&d, true) && std::sync::Arc::ptr_eq(&one, &load::kept(&d, false)));
    // What the game writes beside them is no change.
    put(&d, "last-load.txt", "x");
    put(&d, "settings.txt", "x");
    assert!(std::sync::Arc::ptr_eq(&one, &load::kept(&d, false)));
    // One is disabled: both ways are kept.
    put(&d, "disabled.txt", "b\n");
    assert!(!load::is_kept(&d, false) && load::is_kept(&d, true));
    assert_eq!((load::kept(&d, false).mods.len(), load::kept(&d, true).mods.len()), (1, 2));
    assert!(load::is_kept(&d, false) && load::is_kept(&d, true));
    // A file of a mod, a new mod, one that is gone.
    put(&d, "a/items.toml", "[[item]]\nname = \"x\"\nlike = \"Wood\"");
    assert!(!load::is_kept(&d, false) && load::kept(&d, false).id("a:x").is_some());
    put(&d, "c/mod.toml", "name = \"c\"");
    assert_eq!(load::kept(&d, false).mods.len(), 2);
    std::fs::remove_dir_all(d.join("a")).unwrap();
    assert_eq!(load::kept(&d, false).mods.len(), 1);
    std::fs::remove_dir_all(d).unwrap();
}
