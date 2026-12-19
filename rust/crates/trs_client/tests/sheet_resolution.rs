//! Plan 72, 10a.11 follow-up 7a: every static UI sheet name resolves to a file in the content (skipped without an install).
use trs_assets::AssetRoot;
use trs_client::ui_sheets::static_sheet_keys;

#[test]
fn every_static_sheet_resolves() {
    let Ok(root) = AssetRoot::find() else { eprintln!("no content install: skipped"); return };
    let bad: Vec<&str> = static_sheet_keys().filter(|k| root.resolve(k).is_err()).collect();
    assert!(bad.is_empty(), "unresolved static sheets: {bad:#?}");
}
