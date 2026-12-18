//! The content inventory (plan 72, 10a.3): every texture, font, effect and sound the C# client requests, read from the
//! pristine sources at test time (nothing derived from the game is committed), checked against what `trs_assets` can
//! stream from the content folder. Skipped when the pristine tree or the content is not present.
//!
//! Run with `--nocapture` to print the finding table:
//! `cargo test --release -p trs_client --test content_inventory -- --nocapture`

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use trs_assets::AssetRoot;
use trs_client::loading::{FONT_KEYS, SHADER_KEYS};

#[derive(Debug)]
struct Site {
    class: String,
    file: String,
    line: usize,
    kind: Kind,
    key: String,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
enum Kind {
    Literal,
    Pattern,
    Expr,
}

fn pristine_root() -> Option<PathBuf> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../pristine/Terraria");
    p.is_dir().then_some(p)
}

fn collect_cs(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect_cs(&p, out);
        } else if p.extension().is_some_and(|x| x == "cs") {
            out.push(p);
        }
    }
}

/// Reads a C# string literal starting at `s[0] == '"'`: the text (escapes kept as written) and the byte length.
fn literal(s: &str) -> Option<(String, usize)> {
    let rest = s.strip_prefix('"')?;
    let mut text = String::new();
    let mut chars = rest.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Some((text, i + 2)),
            '\\' => {
                let (_, n) = chars.next()?;
                text.push(n);
            }
            _ => text.push(c),
        }
    }
    None
}

/// The asset requests of one source text: `LoadAsset<T>(` and `Request<T>(` with the first argument.
fn scan(file: &str, text: &str, out: &mut Vec<Site>) {
    for marker in ["LoadAsset<", "Request<"] {
        let mut from = 0;
        while let Some(found) = text[from..].find(marker) {
            let at = from + found;
            from = at + marker.len();
            // `Request<` also ends `RequestAsset<`-style names; keep only the exact call names.
            let before = text[..at].chars().last();
            if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                continue;
            }
            let after = &text[at + marker.len()..];
            let Some(close) = after.find('>') else { continue };
            let class = after[..close].trim().to_string();
            let call = &after[close + 1..];
            let Some(args) = call.trim_start().strip_prefix('(') else { continue };
            let args = args.trim_start();
            let line = text[..at].matches('\n').count() + 1;
            let (kind, key) = if let Some((lit, len)) = literal(args) {
                let rest = args[len..].trim_start();
                if rest.starts_with('+') {
                    (Kind::Pattern, lit)
                } else {
                    (Kind::Literal, lit)
                }
            } else {
                (Kind::Expr, args.chars().take(40).collect())
            };
            let key = key.replace('\\', "/");
            out.push(Site { class: class.clone(), file: file.to_string(), line, kind, key });
        }
    }
}

fn inventory() -> Option<Vec<Site>> {
    let root = pristine_root()?;
    let mut files = Vec::new();
    collect_cs(&root, &mut files);
    files.sort();
    let mut sites = Vec::new();
    for f in files {
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        let rel = f.strip_prefix(&root).unwrap_or(&f).display().to_string();
        scan(&rel, &text, &mut sites);
    }
    Some(sites)
}

/// Whether some `.xnb` file exists under the pattern's prefix (`Images/Female_Body_` matches `Images/Female_Body_0.xnb`).
fn pattern_has_files(root: &AssetRoot, prefix: &str) -> bool {
    let (dir, name) = match prefix.rfind('/') {
        Some(i) => (&prefix[..i], &prefix[i + 1..]),
        None => ("", prefix),
    };
    let Ok(rd) = std::fs::read_dir(root.content_dir().join(dir)) else { return false };
    // A prefix that ends in a separator names a folder whose entries are chosen at run time (the minimap frame sets): the
    // folder is enough. Otherwise the prefix names files: one `.xnb` must start with it.
    rd.flatten().any(|e| {
        let n = e.file_name().to_string_lossy().to_string();
        if name.is_empty() {
            true
        } else {
            n.starts_with(name) && n.ends_with(".xnb")
        }
    })
}

#[test]
fn every_literal_request_resolves_in_the_content() {
    let Some(sites) = inventory() else {
        eprintln!("content inventory: pristine sources not present, skipped");
        return;
    };
    let Ok(root) = AssetRoot::find() else {
        eprintln!("content inventory: no content folder, skipped");
        return;
    };

    let literals: Vec<&Site> = sites.iter().filter(|s| s.kind == Kind::Literal).collect();
    let mut missing = Vec::new();
    for s in &literals {
        if root.resolve(&s.key).is_err() {
            missing.push(format!("{} {}:{} {}", s.class, s.file, s.line, s.key));
        }
    }
    assert!(missing.is_empty(), "literal keys with no file: {missing:#?}");

    // The fonts and the shaders the loading state names are exactly vanilla's literal requests of those classes.
    let fonts: BTreeSet<&str> = literals.iter().filter(|s| s.class == "DynamicSpriteFont").map(|s| s.key.as_str()).collect();
    let want_fonts: BTreeSet<&str> = FONT_KEYS.iter().copied().collect();
    assert_eq!(fonts, want_fonts, "sprite fonts requested by the C# client");
    let effects: BTreeSet<&str> = literals.iter().filter(|s| s.class == "Effect").map(|s| s.key.as_str()).collect();
    let want_effects: BTreeSet<&str> = SHADER_KEYS.iter().copied().collect();
    assert_eq!(effects, want_effects, "effects requested by the C# client");

    // Patterns: a `"prefix" + n` request is checked by its prefix. Three groups have no file in the install.
    let mut no_files: Vec<String> = Vec::new();
    for s in sites.iter().filter(|s| s.kind == Kind::Pattern) {
        if !pattern_has_files(&root, &s.key) {
            no_files.push(format!("{} {}:{} {}*", s.class, s.file, s.line, s.key));
        }
    }
    no_files.sort();
    let known = [
        "Texture2D Initializers/AssetInitializer.cs:468 Images/Female_Body_*",
        "Texture2D Initializers/AssetInitializer.cs:472 Images/Armor_Body_*",
        "Texture2D Initializers/AssetInitializer.cs:480 Images/Armor_Arm_*",
    ];
    assert_eq!(no_files, known, "pattern requests with no file in the content (known, vanilla loads them without failing)");

    // The finding table.
    let mut by_class: std::collections::BTreeMap<(String, &str), usize> = Default::default();
    for s in &sites {
        let k = match s.kind {
            Kind::Literal => "literal",
            Kind::Pattern => "pattern",
            Kind::Expr => "runtime path",
        };
        *by_class.entry((s.class.clone(), k)).or_default() += 1;
    }
    eprintln!("content inventory: {} request sites in the C# client", sites.len());
    for ((class, kind), n) in &by_class {
        eprintln!("  {class:20} {kind:13} {n:5}");
    }
    eprintln!("  literal keys resolved: {} of {}", literals.len(), literals.len());
    eprintln!("  pattern groups with no file: {}", no_files.len());
}

#[test]
fn runtime_path_requests_have_a_streamable_reader() {
    // The data-driven requests (mods, bestiary and profile paths, resource sets, tile paint) take their key at run time, so
    // they cannot be checked statically: they are streamable only if `trs_assets` reads their class. Texture2D is read by
    // `Texture::from_xnb`, DynamicSpriteFont by `Font::from_xnb`, SoundEffect by `Sound::from_xnb`. Effect is not read by
    // `trs_assets` at all (no FXB reader): an Effect request is a finding, not a streamable class.
    let Some(sites) = inventory() else { return };
    let classes: BTreeSet<&str> = sites.iter().filter(|s| s.kind == Kind::Expr).map(|s| s.class.as_str()).collect();
    let streamable = ["Texture2D", "DynamicSpriteFont", "SoundEffect", "T"];
    for c in &classes {
        assert!(streamable.contains(c) || *c == "Effect", "runtime request class {c} has no reader");
    }
    let effect_runtime = sites.iter().filter(|s| s.kind == Kind::Expr && s.class == "Effect").count();
    assert_eq!(effect_runtime, 0, "a runtime Effect request exists: trs_assets has no effect reader");
}
