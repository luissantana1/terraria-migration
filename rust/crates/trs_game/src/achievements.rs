//! `Main.Achievements`: who listens to whom. A condition tells its achievement, an achievement the manager, the manager the chat and the popup.

use crate::game::Game;
use crate::state::achievement_condition::{KIND_CUSTOM_FLOAT_CONDITION, KIND_CUSTOM_INT_CONDITION};
use crate::state::{achievement, achievement_condition, achievement_initializer, achievement_manager};
use std::path::{Path, PathBuf};
use trs_worldgen::rt::{Map, Ref, Str};

/// `new AchievementManager()` and `AchievementInitializer.Load` (nothing on a server).
pub fn load(g: &Game) {
    let m = Ref::new(achievement_manager::Object::default());
    m.achievements.set(Map::new());
    m.achievement_icon_indexes.set(Map::new());
    g.achievements.set(m);
    achievement_initializer::load(g);
}

/// `AchievementCondition.OnComplete`: `Achievement.OnConditionComplete` of the achievement it belongs to.
pub fn on_complete(g: &Game, condition: &Ref<achievement_condition::Object>) {
    let owner = g.achievements.get().achievements.get().to_vec().into_iter().find(|(_, a)| a.conditions.get().to_vec().iter().any(|(_, c)| c.same(condition)));
    if let Some((_, a)) = owner {
        achievement::on_condition_complete(g, &a, condition.clone());
    }
}

/// `Achievement.OnCompleted`: `AchievementManager.AchievementCompleted`.
pub fn on_completed(g: &Game, a: &Ref<achievement::Object>) {
    achievement_manager::achievement_completed(g, &g.achievements.get(), a.clone());
}

/// `AchievementManager.OnAchievementCompleted`: the line in the chat with its sound; the popup reads the effect.
pub fn on_achievement_completed(g: &Game, a: &Ref<achievement::Object>) {
    achievement_initializer::on_achievement_completed(g, a.clone());
    g.tell.popup(|b| crate::state::host_write::achieved(g, b, a.clone()));
    crate::given::note_text(g, "achievement", &[], a.name.get());
}

/// `AchievementTagHandler.GenerateTag`.
pub fn tag(a: &Ref<achievement::Object>) -> Str {
    Str::new(&format!("[a:{}]", a.name.get().0.as_deref().unwrap_or("")))
}

// ---- achievements.dat: BSON behind AES with one key for everybody, a document per achievement: `Conditions`, per condition `Completed` and, where it
// counts, `Value`. It belongs to the computer, not to a character.

const KEY: &[u8; 16] = b"RELOGIC-TERRARIA";

/// `AchievementManager._savePath`.
pub fn file(g: &Game) -> PathBuf {
    Path::new(g.save_path().0.as_deref().unwrap_or("")).join("achievements.dat")
}

fn element(out: &mut Vec<u8>, kind: u8, name: &Str, value: &[u8]) {
    out.push(kind);
    out.extend_from_slice(name.0.as_deref().unwrap_or("").as_bytes());
    out.push(0);
    out.extend_from_slice(value);
}
fn document(content: Vec<u8>) -> Vec<u8> {
    let mut out = (content.len() as i32 + 5).to_le_bytes().to_vec();
    out.extend(content);
    out.push(0);
    out
}

/// The file's bytes (`JsonSerializer.Serialize` through a `BsonWriter`).
pub fn to_bytes(g: &Game) -> Vec<u8> {
    let mut all = Vec::new();
    for (name, a) in g.achievements.get().achievements.get().to_vec() {
        let mut conditions = Vec::new();
        for (name, c) in a.conditions.get().to_vec() {
            let mut one = Vec::new();
            match c.kind.get() {
                KIND_CUSTOM_INT_CONDITION => element(&mut one, 0x10, &Str::new("Value"), &c.custom_int_condition_value.get().to_le_bytes()),
                KIND_CUSTOM_FLOAT_CONDITION => element(&mut one, 0x01, &Str::new("Value"), &(c.custom_float_condition_value.get() as f64).to_le_bytes()),
                _ => {}
            }
            element(&mut one, 0x08, &Str::new("Completed"), &[c.is_completed.get() as u8]);
            element(&mut conditions, 0x03, &name, &document(one));
        }
        let mut one = Vec::new();
        element(&mut one, 0x03, &Str::new("Conditions"), &document(conditions));
        element(&mut all, 0x03, &name, &document(one));
    }
    trs_world::aes::encrypt_cbc(&document(all), KEY, KEY)
}

/// `AchievementManager.Save`.
pub fn save(g: &Game) -> Result<(), String> {
    let to = file(g);
    if let Some(dir) = to.parent() {
        let _ = trs_saveguard::create_dir_all(dir);
    }
    trs_saveguard::write(&to, to_bytes(g)).map_err(|e| e.to_string())
}

#[derive(Debug)]
enum Value {
    Number(f64),
    Is(bool),
    Document(Vec<(String, Value)>),
}

/// One document from `at`; `None` when the bytes are no BSON of this file's kinds.
fn read(b: &[u8], at: &mut usize) -> Option<Value> {
    let take = |at: &mut usize, n: usize| {
        let r = b.get(*at..at.checked_add(n)?)?;
        *at += n;
        Some(r)
    };
    let (start, size) = (*at, i32::from_le_bytes(take(at, 4)?.try_into().ok()?));
    let mut all = Vec::new();
    loop {
        let kind = take(at, 1)?[0];
        if kind == 0 {
            break;
        }
        let end = *at + b.get(*at..)?.iter().position(|c| *c == 0)?;
        let name = std::str::from_utf8(&b[*at..end]).ok()?.to_string();
        *at = end + 1;
        let v = match kind {
            0x01 => Value::Number(f64::from_le_bytes(take(at, 8)?.try_into().ok()?)),
            0x03 => read(b, at)?,
            0x08 => Value::Is(take(at, 1)?[0] != 0),
            0x10 => Value::Number(i32::from_le_bytes(take(at, 4)?.try_into().ok()?) as f64),
            0x12 => Value::Number(i64::from_le_bytes(take(at, 8)?.try_into().ok()?) as f64),
            _ => return None,
        };
        all.push((name, v));
    }
    (*at - start == size as usize).then_some(Value::Document(all))
}

/// The file's bytes into the achievements. `false`: they cannot be read, nothing changed.
pub fn from_bytes(g: &Game, bytes: &[u8]) -> bool {
    let mut plain = if bytes.len() % 16 == 0 { trs_world::aes::decrypt_cbc(bytes, KEY, KEY) } else { return false };
    let pad = plain.last().copied().unwrap_or(0) as usize;
    if !(1..=16).contains(&pad) || plain.len() < pad || plain[plain.len() - pad..].iter().any(|b| *b as usize != pad) {
        return false;
    }
    plain.truncate(plain.len() - pad);
    let Some(Value::Document(all)) = read(&plain, &mut 0) else { return false };
    let known = g.achievements.get().achievements.get();
    for (name, stored) in all {
        let Value::Document(stored) = stored else { return false };
        let name = Str::new(&name);
        if !known.contains_key(&name) {
            continue;
        }
        let a = known.get(&name);
        for (_, conditions) in stored.into_iter().filter(|(n, _)| n == "Conditions") {
            let Value::Document(conditions) = conditions else { continue };
            for (name, state) in conditions {
                let name = Str::new(&name);
                let (true, Value::Document(state)) = (a.conditions.get().contains_key(&name), state) else { continue };
                let c = a.conditions.get().get(&name);
                for (n, v) in state {
                    match (n.as_str(), v, c.kind.get()) {
                        ("Completed", Value::Is(v), _) => c.is_completed.set(v),
                        ("Value", Value::Number(v), KIND_CUSTOM_INT_CONDITION) => c.custom_int_condition_value.set(v as i32),
                        ("Value", Value::Number(v), KIND_CUSTOM_FLOAT_CONDITION) => c.custom_float_condition_value.set(v as f32),
                        _ => {}
                    }
                }
                if c.is_completed.get() {
                    a.completed_count.set(a.completed_count.get() + 1);
                }
            }
        }
    }
    true
}

/// `AchievementManager.Load`: without a file everything stays as it is; one that cannot be read is removed, as vanilla does.
pub fn load_file(g: &Game) {
    let from = file(g);
    let Ok(bytes) = std::fs::read(&from) else { return };
    if !from_bytes(g, &bytes) && trs_saveguard::check_write(&from).is_ok() {
        let _ = std::fs::remove_file(&from);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_title_has_the_achievements_before_a_world_runs() {
        let run = || crate::tell::stored_achievements("/nonexistent/saves");
        let all = std::thread::Builder::new().stack_size(1 << 28).spawn(run).unwrap().join().unwrap();
        assert!(all.len() > 100, "{}", all.len());
        assert_eq!((all[0].name.as_str(), all[0].done), ("TIMBER", false));
        assert!(all.iter().any(|a| a.name == "BULLDOZER" && a.bar == Some((false, 0, 10000))));
    }
}
