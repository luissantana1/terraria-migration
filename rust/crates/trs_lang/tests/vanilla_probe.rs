//! Plan 70, 8b5: the port against vanilla's localisation probe (`csharp/spike/headless/LangProbe.cs`).
//!
//! Needs two folders (both outside the repository, derived from the install):
//!   TRS_LANG_PROBE  the probe's output folder (lang-out: tables_json.tsv, tables_init.tsv, categories.tsv, variations.tsv,
//!                   names.tsv, battery.tsv, resources.txt, idfields.tsv)
//!   TRS_LANG_DATA   the data folder tools/gen-lang-data.sh wrote for that probe run (trs_lang::data)
//! and the battery list csharp/spike/headless/lang_battery.tsv (committed: operation names and keys only).
//! Without TRS_LANG_PROBE the test does nothing (it says so). Every compare is line by line: no hashes.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use terraria_rs::unified_random::UnifiedRandom;
use trs_lang::data::Localization;
use trs_lang::format::Arg;
use trs_lang::manager::{LanguageManager, LocalizedText};
use trs_lang::network::{NetworkText, Reader, Sub};
use trs_lang::variable::Lookup;
use trs_lang::Lang;

/// `Esc` of the probe: backslash, newline, carriage return and tab are escaped; other controls as \uXXXX.
fn esc(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn write_lines(lines: &[String]) -> String {
    let mut s = lines.join("\n");
    s.push('\n');
    s
}

fn table_dump(m: &LanguageManager) -> String {
    let lines: Vec<String> = m
        .entries()
        .iter()
        .enumerate()
        .map(|(i, t)| format!("{}\t{}\t{}\t{}", i, esc(t.key()), if t.is_variable() { "V" } else { "S" }, esc(t.unformatted())))
        .collect();
    write_lines(&lines)
}

fn category_dump(m: &LanguageManager) -> String {
    let mut lines = Vec::new();
    for (cat, keys) in m.categories() {
        for (i, k) in keys.iter().enumerate() {
            lines.push(format!("{}\t{}\t{}", esc(cat), i, esc(k)));
        }
    }
    write_lines(&lines)
}

fn tx(t: &LocalizedText, g: &HashMap<String, Arg>) -> String {
    format!("key={}\tvalue={}\tunf={}", esc(t.key()), esc(&t.value(g).unwrap()), esc(t.unformatted()))
}

fn names_dump(loc: &Localization, data: &trs_lang::IdData) -> String {
    let m = &loc.manager;
    let l = &loc.lang;
    let g = &m.globals;
    let count = |c: &str| data.count(c).unwrap();
    let (item, npc, proj, buff, prefix, emoji) = (count("ItemID"), count("NPCID"), count("ProjectileID"), count("BuffID"), count("PrefixID"), count("EmoteID"));
    let mut v = vec![format!("counts\titem={item}\tnpc={npc}\tproj={proj}\tbuff={buff}\tprefix={prefix}\temoji={emoji}")];
    for i in 0..item as i32 {
        v.push(format!("item\t{i}\t{}", tx(l.item_name(m, i), g)));
    }
    for i in -65..npc as i32 {
        v.push(format!("npc\t{i}\t{}", tx(l.npc_name(m, i), g)));
    }
    for i in 0..proj as i32 {
        v.push(format!("proj\t{i}\t{}", tx(l.projectile_name(m, i), g)));
    }
    for i in 0..buff as i32 {
        v.push(format!("buff\t{i}\t{}\t{}", esc(&l.buff_name(m, i).unwrap()), esc(&l.buff_description(m, i).unwrap())));
    }
    for i in 0..prefix {
        v.push(format!("prefix\t{i}\t{}", tx(l.prefix_name(m, i), g)));
    }
    for i in 0..emoji as i32 {
        v.push(format!("emoji\t{i}\t{}", tx(l.emoji_name(m, i), g)));
    }
    for i in 1..item {
        for p in 1..prefix {
            if i % 37 == 0 || p % 11 == 0 || i == 1 {
                v.push(format!("affix\t{i}\t{p}\t{}", esc(&l.prefixed_item_name(m, i as i32, p).unwrap())));
            }
        }
    }
    for i in -200..0 {
        v.push(format!("itemneg\t{i}\t{}", tx(l.item_name(m, i), g)));
    }
    for i in -1000..0 {
        v.push(format!("itemnet\t{i}\t{}", data.item_from_net_id(i)));
    }
    for i in -65..0 {
        v.push(format!("npcnet\t{i}\t{}", data.npc_from_net_id(i)));
    }
    write_lines(&v)
}

/// The object of the battery's `WITH`, `FMTW`, `TRYW` and `COND` (vanilla's `LangBatteryObj`): its properties, then globals.
fn obj_props(name: &str) -> Option<Arg> {
    match name {
        "PlayerName" => Some(Arg::Str("Tester".into())),
        "Count" => Some(Arg::Int(3)),
        "Day" => Some(Arg::Bool(true)),
        _ => None,
    }
}

fn parse_arg(a: &str) -> Result<Sub, String> {
    if let Some(v) = a.strip_prefix("i:") {
        return Ok(Sub::Obj(Arg::Int(v.parse().map_err(|_| a.to_string())?)));
    }
    if let Some(v) = a.strip_prefix("s:") {
        return Ok(Sub::Obj(Arg::Str(v.to_string())));
    }
    if let Some(v) = a.strip_prefix("b:") {
        return Ok(Sub::Obj(Arg::Bool(v == "1")));
    }
    if let Some(v) = a.strip_prefix("k:") {
        return Ok(Sub::Nt(NetworkText::key(v, vec![]).map_err(|e| e.0)?));
    }
    if let Some(v) = a.strip_prefix("l:") {
        return Ok(Sub::Nt(NetworkText::literal(v)));
    }
    Err(a.to_string())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn serialized(n: &NetworkText) -> String {
    let mut out = Vec::new();
    n.serialize(&mut out);
    hex(&out)
}

fn named(parts: &[&str]) -> Result<HashMap<String, Arg>, String> {
    let mut d = HashMap::new();
    for p in parts {
        let eq = p.find('=').ok_or("named")?;
        let arg = match parse_arg(&p[eq + 1..])? {
            Sub::Obj(a) => a,
            Sub::Nt(_) => return Err("named NetworkText".into()),
        };
        d.insert(p[..eq].to_string(), arg);
    }
    Ok(d)
}

struct NamedOnly<'a>(&'a HashMap<String, Arg>);
impl Lookup for NamedOnly<'_> {
    fn lookup(&self, name: &str) -> Option<Arg> {
        self.0.get(name).cloned()
    }
}

/// One battery line: the output of the operation as the probe prints it (without the echo columns).
fn battery_line(loc: &mut Localization, raw: &str) -> String {
    let p: Vec<&str> = raw.split('\t').collect();
    let op = p[0];
    let exc = |_e: &str| "exception FormatException".to_string();
    let g = loc.manager.globals.clone();
    let out: Result<String, String> = (|| -> Result<String, String> {
        Ok(match op {
            "GET" => esc(&loc.manager.get_text_value(p[1]).map_err(|e| e.0)?),
            "GETV" => {
                let args: Vec<Arg> = p[2..].iter().map(|a| match parse_arg(a)? { Sub::Obj(a) => Ok(a), Sub::Nt(_) => Err("nt".to_string()) }).collect::<Result<_, String>>()?;
                esc(&loc.manager.get_text_value_args(p[1], &args).map_err(|e| e.0)?)
            }
            "GETV1" | "GETV2" | "GETV3" => {
                let args: Vec<Arg> = p[2..].iter().map(|a| match parse_arg(a)? { Sub::Obj(a) => Ok(a), Sub::Nt(_) => Err("nt".to_string()) }).collect::<Result<_, String>>()?;
                esc(&loc.manager.get_text_value_args(p[1], &args).map_err(|e| e.0)?)
            }
            "WITH" | "FMTW" => {
                esc(&loc.manager.get_text_value_with(p[1], &obj_props).map_err(|e| e.0)?)
            }
            "TRYW" => {
                loc.manager.get_text(p[1]);
                let t = loc.manager.find(p[1]).unwrap().clone();
                match t.try_format_with(&trs_lang::manager::ObjectLookup { props: &obj_props, globals: &g }).map_err(|e| e.0)? {
                    Some(s) => format!("1\t{}", esc(&s)),
                    None => "0\t<null>".to_string(),
                }
            }
            "COND" => {
                loc.manager.get_text(p[1]);
                let t = loc.manager.find(p[1]).unwrap().clone();
                if t.conditions_met_with(&trs_lang::manager::ObjectLookup { props: &obj_props, globals: &g }) { "1".into() } else { "0".into() }
            }
            "LOOK" | "TRYL" | "CONDL" => {
                let named = named(&p[2..])?;
                loc.manager.get_text(p[1]);
                let t = loc.manager.find(p[1]).unwrap().clone();
                let look = NamedOnly(&named);
                match op {
                    "LOOK" => esc(&t.format_with(&look, &g).map_err(|e| e.0)?),
                    "TRYL" => match t.try_format_with(&look).map_err(|e| e.0)? {
                        Some(s) => format!("1\t{}", esc(&s)),
                        None => "0\t<null>".to_string(),
                    },
                    _ => if t.conditions_met_with(&look) { "1".into() } else { "0".into() },
                }
            }
            "EXISTS" => if loc.manager.exists(p[1]) { "1".into() } else { "0".into() },
            "VAL" => {
                loc.manager.get_text(p[1]);
                let t = loc.manager.find(p[1]).unwrap();
                format!("{}\t{}", esc(&t.value(&g).map_err(|e| e.0)?), esc(t.unformatted()))
            }
            "VAR" => match loc.manager.try_get_variation(p[1], p[2]) {
                Some(v) => format!("1\t{}", esc(v)),
                None => "0\t<null>".to_string(),
            },
            "CAT" => loc.manager.category_size(p[1]).to_string(),
            "RAND" => {
                let mut r = UnifiedRandom::new(p[2].parse().map_err(|_| "seed".to_string())?);
                let t = loc.manager.random_from_category(p[1], &mut |n| r.next_max(n).unwrap_or(0));
                format!("{}\t{}", esc(t.key()), esc(&t.value(&g).map_err(|e| e.0)?))
            }
            "PICK" => {
                let mut r = UnifiedRandom::new(p[2].parse().map_err(|_| "seed".to_string())?);
                let prefix = p[1].to_string();
                let t = loc.manager.select_random(&move |key: &str, _t: &LocalizedText| key.starts_with(&prefix), &mut |n| r.next_max(n).unwrap_or(0));
                format!("{}\t{}", esc(t.key()), esc(&t.value(&g).map_err(|e| e.0)?))
            }
            "IDX" => esc(loc.lang.item_name(&loc.manager, p[1].parse().map_err(|_| "id".to_string())?).key()),
            "FINDP" => {
                let prefix = p[1].to_string();
                let found = loc.manager.find_all(&move |key: &str, _t: &LocalizedText| key.starts_with(&prefix));
                format!("{}\t{}", found.len(), found.iter().map(|k| esc(k)).collect::<Vec<_>>().join("|"))
            }
            "NT_LIT" => {
                let mut n = NetworkText::literal(p.get(1).copied().unwrap_or(""));
                let shown = n.to_display(&loc.manager);
                format!("{}\t{}", esc(&shown), serialized(&NetworkText::literal(p.get(1).copied().unwrap_or(""))))
            }
            "NT_KEY" | "NT_FMT" => {
                let raw: Vec<Sub> = p[2..].iter().map(|a| parse_arg(a)).collect::<Result<_, _>>()?;
                let build = |subs: Vec<Sub>| if op == "NT_KEY" { NetworkText::key(p[1], subs) } else { NetworkText::formattable(p[1], subs) };
                let mut n = build(raw.clone()).map_err(|e| e.0)?;
                let shown = n.to_display(&loc.manager);
                // vanilla's second text holds the same argument objects, which the first ToString resolved (a nested key is
                // emptied in place when it fails); the outer text itself may have been emptied, the second one is not.
                let again: Vec<Sub> = raw
                    .iter()
                    .map(|s| match s {
                        Sub::Nt(x) => {
                            let mut y = x.clone();
                            y.to_display(&loc.manager);
                            Sub::Nt(y)
                        }
                        Sub::Obj(a) => Sub::Obj(a.clone()),
                    })
                    .collect();
                let fresh = build(again).map_err(|e| e.0)?;
                format!("{}\t{}", esc(&shown), serialized(&fresh))
            }
            "NT_DESER" | "NT_DESERL" => {
                let subs: Vec<Sub> = p[2..].iter().map(|a| parse_arg(a)).collect::<Result<_, _>>()?;
                let nt = NetworkText::key(p[1], subs).map_err(|e| e.0)?;
                let bytes = {
                    let mut out = Vec::new();
                    nt.serialize(&mut out);
                    out
                };
                let mut r = Reader::new(&bytes);
                let mut back = if op == "NT_DESER" { NetworkText::deserialize(&mut r) } else { NetworkText::deserialize_literal(&mut r) }.map_err(|e| e.0)?;
                let shown = back.to_display(&loc.manager);
                format!("{}\t{}", esc(&shown), serialized(&back))
            }
            "ITEMNAME" => tx(loc.lang.item_name(&loc.manager, p[1].parse().map_err(|_| "id".to_string())?), &g),
            "AFFIX" => esc(&loc.lang.prefixed_item_name(&loc.manager, p[1].parse().map_err(|_| "id".to_string())?, p[2].parse().map_err(|_| "p".to_string())?).map_err(|e| e)?),
            other => return Err(format!("unknown-op {other}")),
        })
    })();
    match out {
        Ok(s) => format!("{}\t{}\t{}", op, esc(raw), s),
        Err(e) if e.starts_with("unknown-op") => format!("{}\t{}\t{}", op, esc(raw), e),
        Err(_) => format!("{}\t{}\t{}", op, esc(raw), exc("")),
    }
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn compare(what: &str, got: &str, want_path: &Path) -> usize {
    let want = read(want_path);
    let g: Vec<&str> = got.lines().collect();
    let w: Vec<&str> = want.lines().collect();
    let mut bad = 0;
    if g.len() != w.len() {
        println!("[{what}] line count rust={} vanilla={}", g.len(), w.len());
        bad += 1;
    }
    for (i, (a, b)) in g.iter().zip(w.iter()).enumerate() {
        if a != b {
            if bad < 5 {
                println!("[{what}] line {} differs\n  rust:    {a}\n  vanilla: {b}", i + 1);
            }
            bad += 1;
        }
    }
    println!("[{what}] {} lines, {} differing", w.len(), bad);
    bad
}

#[test]
fn english_tables_and_names_match_vanilla() {
    let Some(probe) = std::env::var_os("TRS_LANG_PROBE").map(PathBuf::from) else {
        println!("TRS_LANG_PROBE not set: the vanilla comparison is skipped");
        return;
    };
    let data_dir = PathBuf::from(std::env::var_os("TRS_LANG_DATA").expect("TRS_LANG_DATA"));
    let repo_battery = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../csharp/spike/headless/lang_battery.tsv");
    let mut bad = 0;

    // (1) the JSON-only table, then (2) the table after Lang's init; (3) categories; (4) names; (5) the battery.
    let files: Vec<String> = read(&data_dir.join("resources.txt")).lines().filter(|l| !l.is_empty()).map(|s| s.to_string()).collect();
    let texts: Vec<String> = files.iter().map(|f| read(&data_dir.join(f))).collect();
    let refs: Vec<(&str, &str)> = files.iter().map(|s| s.as_str()).zip(texts.iter().map(|s| s.as_str())).collect();
    let mut m = LanguageManager::new();
    let failures = m.load_english(&refs).expect("tables");
    assert!(failures.is_empty(), "{failures:?}");
    bad += compare("tables_json", &table_dump(&m), &probe.join("tables_json.tsv"));
    bad += compare("resources", &write_lines(&files), &probe.join("resources.txt"));

    let idfields = read(&data_dir.join("idfields.tsv"));
    let netids = read(&data_dir.join("netids.tsv"));
    let data = trs_lang::IdData::from_probe_lines(&idfields, &netids).expect("data");
    let lang = Lang::initialize(&mut m, data.clone()).expect("init");
    let mut loc = Localization { manager: m, lang };
    bad += compare("tables_init", &table_dump(&loc.manager), &probe.join("tables_init.tsv"));
    bad += compare("categories", &category_dump(&loc.manager), &probe.join("categories.tsv"));
    bad += compare("names", &names_dump(&loc, &data), &probe.join("names.tsv"));

    let battery_out: Vec<String> = read(&repo_battery)
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|raw| battery_line(&mut loc, raw))
        .collect();
    bad += compare("battery", &write_lines(&battery_out), &probe.join("battery.tsv"));
    assert_eq!(bad, 0, "{bad} differing lines against vanilla");
}
