//! `LanguageManager`, `LocalizedText` and `Language` (vanilla's `Terraria/Localization/LanguageManager.cs`,
//! `LocalizedText.cs`, `Language.cs`), with `GameCulture` for the culture names.
//!
//! The table keeps vanilla's insertion order (its `Dictionary` iterates in insertion order when nothing is removed), because
//! `FindAll`, `SelectRandom` and `RandomFromCategory` depend on it. A missing key read through `GetText` is inserted with the
//! key as its value, as vanilla does. Globals (`Lang.GetGlobalSubstitution`) are a map the caller keeps up to date: vanilla's
//! globals are closures over the world and the players, which this crate does not own.

use std::collections::HashMap;

use crate::format::{format_arg, string_format, Arg, FormatError};
use crate::json::{self, Json};
use crate::variable::{Lookup, VariableText};

/// The culture names and their legacy ids (`GameCulture`). The default is English.
pub const CULTURES: [(&str, i32); 12] = [
    ("en-US", 1),
    ("de-DE", 2),
    ("it-IT", 3),
    ("fr-FR", 4),
    ("es-ES", 5),
    ("ru-RU", 6),
    ("zh-Hans", 7),
    ("pt-BR", 8),
    ("pl-PL", 9),
    ("ja-JP", 10),
    ("ko-KR", 11),
    ("zh-Hant", 12),
];

pub const DEFAULT_CULTURE: &str = "en-US";

/// `GameCulture.FromName`: the culture of that name, or the default.
pub fn culture_from_name(name: &str) -> &'static str {
    CULTURES.iter().find(|(n, _)| *n == name).map(|(n, _)| *n).unwrap_or(DEFAULT_CULTURE)
}

/// `GameCulture.FromLegacyId`: ids below 1 are 1; unknown ids are the default.
pub fn culture_from_legacy_id(id: i32) -> &'static str {
    let id = id.max(1);
    CULTURES.iter().find(|(_, l)| *l == id).map(|(n, _)| *n).unwrap_or(DEFAULT_CULTURE)
}

/// A localised text (`LocalizedText`): its key and its value. The value is a `VariableText` when it has a pattern.
#[derive(Debug, Clone)]
pub struct LocalizedText {
    key: String,
    text: String,
    variable: Option<VariableText>,
}

/// The lookup of the globals map, for [`LocalizedText::value`] and the format calls.
pub struct GlobalsLookup<'a>(pub &'a HashMap<String, Arg>);

impl Lookup for GlobalsLookup<'_> {
    fn lookup(&self, name: &str) -> Option<Arg> {
        self.0.get(name).cloned()
    }
}

/// The object lookup of `FormatWith(obj)`: a property of the object, then the global substitution of the same name.
pub struct ObjectLookup<'a> {
    pub props: &'a dyn Fn(&str) -> Option<Arg>,
    pub globals: &'a HashMap<String, Arg>,
}

impl Lookup for ObjectLookup<'_> {
    fn lookup(&self, name: &str) -> Option<Arg> {
        (self.props)(name).or_else(|| self.globals.get(name).cloned())
    }
}

impl LocalizedText {
    /// `LocalizedText.Empty`.
    pub fn empty() -> LocalizedText {
        LocalizedText { key: String::new(), text: String::new(), variable: None }
    }

    fn new(key: &str, text: &str) -> LocalizedText {
        let mut t = LocalizedText { key: key.to_string(), text: String::new(), variable: None };
        t.set_value(text);
        t
    }

    /// `SetValue`: the text, with its `VariableText` if it has a pattern.
    fn set_value(&mut self, text: &str) {
        self.text = text.to_string();
        self.variable = VariableText::try_create(text);
    }

    pub fn key(&self) -> &str {
        &self.key
    }

    /// `HasValue` (LocalizedText.cs 33: `EnglishValue != Key`): false for a key the tables do not have (`GetText` inserts a missing
    /// key with the key as its text). The table text stands in for the English value (the same in English; a key missing from the
    /// English table and present in another culture is not told apart).
    pub fn has_value(&self) -> bool {
        self.text != self.key
    }

    /// Whether the value has a `VariableText` pattern (vanilla's `_value is VariableText`).
    pub fn is_variable(&self) -> bool {
        self.variable.is_some()
    }

    /// `UnformattedValue`: the text as the table holds it (after the copy commands).
    pub fn unformatted(&self) -> &str {
        &self.text
    }

    /// `Value`: the formatted text when its conditions and variables are found, else the text as it is.
    pub fn value(&self, globals: &HashMap<String, Arg>) -> Result<String, FormatError> {
        if let Some(v) = &self.variable {
            if let Some(s) = v.try_format(&GlobalsLookup(globals))? {
                return Ok(s);
            }
        }
        Ok(self.text.clone())
    }

    /// `GetValueIfConditionsMet`: `None` when a condition is not met or a name is missing (`formatted` is null then).
    pub fn value_if_met(&self, globals: &HashMap<String, Arg>) -> Result<Option<String>, FormatError> {
        match &self.variable {
            Some(v) => v.try_format(&GlobalsLookup(globals)),
            None => Ok(Some(self.text.clone())),
        }
    }

    /// `FormatWith(obj)` with the object lookup: the formatted text, or `Value` when a name is missing.
    pub fn format_with(&self, lookup: &dyn Lookup, globals: &HashMap<String, Arg>) -> Result<String, FormatError> {
        match self.try_format_with(lookup)? {
            Some(s) => Ok(s),
            None => self.value(globals),
        }
    }

    /// `TryFormatWith`: `Some` when formatted (a plain text is always formatted as itself, as vanilla returns true for it).
    pub fn try_format_with(&self, lookup: &dyn Lookup) -> Result<Option<String>, FormatError> {
        match &self.variable {
            Some(v) => v.try_format(lookup),
            None => Ok(Some(self.text.clone())),
        }
    }

    /// `ConditionsMetWith`: true for a plain text.
    pub fn conditions_met_with(&self, lookup: &dyn Lookup) -> bool {
        match &self.variable {
            Some(v) => v.conditions_met(lookup),
            None => true,
        }
    }

    /// `Format(args)`: `string.Format(Value, args)`.
    pub fn format(&self, args: &[Arg], globals: &HashMap<String, Arg>) -> Result<String, FormatError> {
        string_format(&self.value(globals)?, args)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TableError(pub String);

/// The English table and the rest of `LanguageManager`'s state.
#[derive(Debug, Default)]
pub struct LanguageManager {
    entries: Vec<LocalizedText>,
    index: HashMap<String, usize>,
    categories: Vec<(String, Vec<String>)>,
    category_index: HashMap<String, usize>,
    variations: HashMap<String, HashMap<String, String>>,
    /// The globals (`Lang.RegisterGlobalSubstitution`): the caller sets them from the world and the players.
    pub globals: HashMap<String, Arg>,
    active: Option<String>,
}

impl LanguageManager {
    /// The manager as vanilla constructs it: only the empty key is present.
    ///
    /// Vanilla's `Lang` static initialiser runs when the game object is constructed, before any table is loaded, and it
    /// calls `Language.GetText("CombineFormat.Prefix")`. The key is therefore the second entry of the table, and it joins no
    /// category when the files define it (the probe shows the same order: `tables_json.tsv` line 2).
    pub fn new() -> LanguageManager {
        let mut m = LanguageManager::default();
        m.insert(LocalizedText::empty());
        m.get_text("CombineFormat.Prefix");
        m
    }

    fn insert(&mut self, t: LocalizedText) -> usize {
        let i = self.entries.len();
        self.index.insert(t.key.clone(), i);
        self.entries.push(t);
        i
    }

    /// A text that is no part of vanilla's tables (a mod's).
    pub fn set_text(&mut self, key: &str, value: &str) {
        if !self.update_text_value(key, value) {
            self.insert(LocalizedText::new(key, value));
        }
    }

    /// The table in insertion order (vanilla's `_localizedTexts`).
    pub fn entries(&self) -> &[LocalizedText] {
        &self.entries
    }

    /// The categories in order, each with its keys (vanilla's `_categoryGroupedKeys`).
    pub fn categories(&self) -> &[(String, Vec<String>)] {
        &self.categories
    }

    /// The active culture name (`ActiveCulture`), `None` before the first load.
    pub fn active_culture(&self) -> Option<&str> {
        self.active.as_deref()
    }

    /// `SetLanguage` for the English culture: loads the files in the given order (vanilla's manifest order), then runs the
    /// copy commands. A file that fails to load stops the loading of the files after it (vanilla's `break`), and the failure is
    /// returned in the list, with the files before it still applied.
    pub fn load_english(&mut self, files: &[(&str, &str)]) -> Result<Vec<String>, TableError> {
        self.active = Some(DEFAULT_CULTURE.to_string());
        let mut failures = Vec::new();
        for (name, text) in files {
            if text.len() < 2 {
                failures.push(format!("{name}: empty"));
                break;
            }
            if let Err(e) = self.load_json(text, true) {
                failures.push(format!("{name}: {}", e.0));
                break;
            }
        }
        self.process_copy_commands()?;
        Ok(failures)
    }

    /// `LoadLanguageFromFileTextJson`: a document of categories of string values. Nothing changes when the document is bad.
    pub fn load_json(&mut self, text: &str, can_create_categories: bool) -> Result<(), TableError> {
        let doc = json::parse(text).map_err(|e| TableError(e.0))?;
        let cats = match doc {
            Json::Obj(c) => c,
            _ => return Err(TableError("object expected".into())),
        };
        let mut pairs: Vec<(String, String, String)> = Vec::new();
        for (cat, members) in &cats {
            let members = match members {
                Json::Obj(m) => m,
                _ => return Err(TableError("category object expected".into())),
            };
            for (k, v) in members {
                match v {
                    Json::Str(s) => pairs.push((cat.clone(), k.clone(), s.clone())),
                    _ => return Err(TableError("string value expected".into())),
                }
            }
        }
        for (cat, k, v) in pairs {
            let key = format!("{cat}.{k}");
            if !self.update_text_value(&key, &v) && can_create_categories {
                let t = LocalizedText::new(&key, &v);
                self.insert(t);
                let ci = match self.category_index.get(&cat) {
                    Some(c) => *c,
                    None => {
                        self.categories.push((cat.clone(), Vec::new()));
                        let c = self.categories.len() - 1;
                        self.category_index.insert(cat.clone(), c);
                        c
                    }
                };
                self.categories[ci].1.push(k);
            }
        }
        Ok(())
    }

    /// `UpdateTextValue`: a `key$variant` goes to the variations; an existing key is overwritten in place.
    fn update_text_value(&mut self, key: &str, value: &str) -> bool {
        if key.contains('$') {
            let parts: Vec<&str> = key.split('$').collect();
            self.variations.entry(parts[0].to_string()).or_default().insert(parts[1].to_string(), value.to_string());
            return true;
        }
        match self.index.get(key) {
            Some(i) => {
                self.entries[*i].set_value(value);
                true
            }
            None => false,
        }
    }

    /// `ProcessCopyCommandsInTexts`: every `{$Category.Key}` is replaced by the value of that key (or by the bare name when
    /// the key does not exist), repeated up to 100 times per text.
    fn process_copy_commands(&mut self) -> Result<(), TableError> {
        for i in 0..self.entries.len() {
            let mut converged = false;
            for _ in 0..100 {
                let unf = self.entries[i].text.clone();
                let text = self.replace_copies(&unf);
                if text == unf {
                    converged = true;
                    break;
                }
                self.entries[i].set_value(&text);
            }
            if !converged {
                return Err(TableError(format!("replacement loop in {}", self.entries[i].key)));
            }
        }
        Ok(())
    }

    fn replace_copies(&self, s: &str) -> String {
        let b: Vec<char> = s.chars().collect();
        let mut out = String::new();
        let mut k = 0;
        while k < b.len() {
            if b[k] == '{' && b.get(k + 1) == Some(&'$') {
                let mut j = k + 2;
                let w1 = j;
                while j < b.len() && is_word(b[j]) {
                    j += 1;
                }
                if j > w1 && b.get(j) == Some(&'.') {
                    j += 1;
                    let w2 = j;
                    while j < b.len() && is_word(b[j]) {
                        j += 1;
                    }
                    if j > w2 && b.get(j) == Some(&'}') {
                        let name: String = b[w1..j].iter().collect();
                        match self.index.get(&name) {
                            Some(i) => out.push_str(self.entries[*i].unformatted()),
                            None => out.push_str(&name),
                        }
                        k = j + 1;
                        continue;
                    }
                }
            }
            out.push(b[k]);
            k += 1;
        }
        out
    }

    /// `GetText`: the entry of the key; a missing key is inserted with the key as its value.
    pub fn get_text(&mut self, key: &str) -> &LocalizedText {
        let i = match self.index.get(key) {
            Some(i) => *i,
            None => self.insert(LocalizedText::new(key, key)),
        };
        &self.entries[i]
    }

    /// `GetText` without the insertion: `None` for a missing key.
    pub fn find(&self, key: &str) -> Option<&LocalizedText> {
        self.index.get(key).map(|i| &self.entries[*i])
    }

    pub fn exists(&self, key: &str) -> bool {
        self.index.contains_key(key)
    }

    /// `GetTextValue(key)`: the value, or the key when missing.
    pub fn get_text_value(&self, key: &str) -> Result<String, FormatError> {
        match self.find(key) {
            Some(t) => t.value(&self.globals),
            None => Ok(key.to_string()),
        }
    }

    /// `GetTextValue(key, args...)`: `string.Format(Value, args)`, or the key when missing.
    pub fn get_text_value_args(&self, key: &str, args: &[Arg]) -> Result<String, FormatError> {
        match self.find(key) {
            Some(t) => t.format(args, &self.globals),
            None => Ok(key.to_string()),
        }
    }

    /// `GetTextValueWith(key, obj)`: `GetText(key).FormatWith(obj)`. Inserts a missing key, as vanilla's `GetText` does.
    pub fn get_text_value_with(&mut self, key: &str, props: &dyn Fn(&str) -> Option<Arg>) -> Result<String, FormatError> {
        self.get_text(key);
        let globals = std::mem::take(&mut self.globals);
        let lookup = ObjectLookup { props, globals: &globals };
        let r = self.find(key).expect("inserted").format_with(&lookup, &globals);
        self.globals = globals;
        r
    }

    /// `Language.GetCategorySize`.
    pub fn category_size(&self, name: &str) -> usize {
        self.category_index.get(name).map(|c| self.categories[*c].1.len()).unwrap_or(0)
    }

    /// `TryGetVariation`.
    pub fn try_get_variation(&self, key: &str, variant: &str) -> Option<&str> {
        self.variations.get(key).and_then(|v| v.get(variant)).map(|s| s.as_str())
    }

    /// `FindAll(filter)` in table order, as the keys.
    pub fn find_all(&self, filter: &dyn Fn(&str, &LocalizedText) -> bool) -> Vec<String> {
        self.entries.iter().filter(|t| filter(&t.key, t)).map(|t| t.key.clone()).collect()
    }

    /// `SelectRandom(filter, random)`: `next(n)` is the random draw in `0..n` (vanilla's `Main.rand.Next(n)`). An empty result
    /// is the empty text.
    pub fn select_random(&self, filter: &dyn Fn(&str, &LocalizedText) -> bool, next: &mut dyn FnMut(i32) -> i32) -> LocalizedText {
        let count = self.entries.iter().filter(|t| filter(&t.key, t)).count() as i32;
        let target = next(count);
        let mut num = count;
        for t in &self.entries {
            if filter(&t.key, t) {
                num -= 1;
                if num == target {
                    return t.clone();
                }
            }
        }
        LocalizedText::empty()
    }

    /// `RandomFromCategory(name, random)`: the key drawn from the category, or the `CATEGORY.RANDOM` text when the category
    /// does not exist (not inserted).
    pub fn random_from_category(&mut self, category: &str, next: &mut dyn FnMut(i32) -> i32) -> LocalizedText {
        let keys = match self.category_index.get(category) {
            Some(c) => self.categories[*c].1.clone(),
            None => return LocalizedText::new(&format!("{category}.RANDOM"), &format!("{category}.RANDOM")),
        };
        let pick = keys[next(keys.len() as i32) as usize].clone();
        self.get_text(&format!("{category}.{pick}")).clone()
    }

    /// `IndexedFromCategory(name, index)`: the key at `index % count`.
    pub fn indexed_from_category(&mut self, category: &str, index: i32) -> LocalizedText {
        let keys = match self.category_index.get(category) {
            Some(c) => self.categories[*c].1.clone(),
            None => return LocalizedText::new(&format!("{category}.INDEXED"), &format!("{category}.INDEXED")),
        };
        let pick = keys[(index as usize) % keys.len()].clone();
        self.get_text(&format!("{category}.{pick}")).clone()
    }
}

fn is_word(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

/// `Language.GetTextValue` for one argument of a `NetworkText` substitution: its `ToString`.
pub fn arg_to_text(a: &Arg) -> String {
    format_arg(a, None).unwrap_or_default()
}
