//! The texts boxes show, by ID, in the language termmd uses (FORMS.md
//! "Language"): termmd's own (`dist/lang/*.toml`, built in), the user's
//! files (`lang/<language>.toml` beside termmd.toml), and those programs
//! send (`form ; text`). Every button and option names an ID; one without a
//! text is an error, never shown as its ID.

use std::collections::{HashMap, HashSet};

use super::valid_name;
use crate::toml::{self, Value};

/// The languages termmd has texts for, built in. English has every ID.
const SHIPPED: &[(&str, &str)] = &[("en", include_str!("../../../dist/lang/en.toml"))];

/// The language every other falls back to.
pub const FALLBACK: &str = "en";

/// The most texts programs may send (all languages together).
const MAX_SENT: usize = 1024;
/// The longest a text may be, in bytes.
pub const MAX_TEXT: usize = 256;

/// The texts, looked up in order: the user's for the language, termmd's
/// for it, programs' for it; then the same for the language without its
/// region (`de` for `de-AT`), then for English.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texts {
    lang: String,
    /// The languages looked in, in order: `de-AT`, `de`, `en`.
    chain: Vec<String>,
    /// The IDs in termmd's English file: termmd's own.
    standard: HashSet<String>,
    /// termmd's then the user's, by language (the user's replacing).
    files: HashMap<String, HashMap<String, String>>,
    /// Programs', by (language, ID).
    sent: HashMap<(String, String), String>,
}

impl Default for Texts {
    fn default() -> Texts {
        Texts::new(FALLBACK)
    }
}

impl Texts {
    /// termmd's own texts, for `lang` (`de`, `pt-BR`...).
    pub fn new(lang: &str) -> Texts {
        let mut chain = vec![lang.to_owned()];
        if let Some((base, _)) = lang.split_once('-') {
            chain.push(base.to_owned());
        }
        chain.push(FALLBACK.to_owned());
        chain.dedup();
        let mut t = Texts {
            lang: lang.to_owned(),
            chain,
            standard: HashSet::new(),
            files: HashMap::new(),
            sent: HashMap::new(),
        };
        for (l, src) in SHIPPED {
            let problems = t.add_file(l, src);
            debug_assert!(problems.is_empty(), "dist/lang/{l}.toml: {problems:?}");
        }
        t.standard = t.files.get(FALLBACK).map(|f| f.keys().cloned().collect()).unwrap_or_default();
        t
    }

    pub fn lang(&self) -> &str {
        &self.lang
    }

    /// The languages looked in, in order, whose files are worth reading.
    pub fn chain(&self) -> &[String] {
        &self.chain
    }

    /// A language file's texts (TOML, `ID = "text"`), over those already
    /// read for `lang`; what's wrong in it, one line each.
    pub fn add_file(&mut self, lang: &str, src: &str) -> Vec<String> {
        let table = match toml::parse(src) {
            Ok(t) => t,
            Err(e) => return vec![e.to_string()],
        };
        let mut problems = Vec::new();
        let texts = self.files.entry(lang.to_owned()).or_default();
        for e in table.iter() {
            match &e.value {
                Value::String(_) if !valid_name(&e.key) => {
                    problems.push(format!("line {}: `{}` isn't an ID (letters, digits, - and _)", e.line, e.key))
                }
                Value::String(s) if s.len() > MAX_TEXT => {
                    problems.push(format!("line {}: `{}` is too long", e.line, e.key))
                }
                Value::String(s) => {
                    texts.insert(e.key.clone(), s.clone());
                }
                v => problems.push(format!("line {}: `{}` should be a string, not {}", e.line, e.key, v.a_type())),
            }
        }
        problems
    }

    /// Whether `id` is one of termmd's own, which programs can't change.
    pub fn is_standard(&self, id: &str) -> bool {
        self.standard.contains(id)
    }

    /// A program's text for `id` in `lang`. Kept only for the languages
    /// looked in; others are passed over.
    pub fn send(&mut self, lang: &str, id: &str, text: &str) -> Result<(), String> {
        if !valid_name(id) {
            return Err(format!("{id:?} isn't an ID"));
        }
        if self.is_standard(id) {
            return Err(format!("{id} is termmd's own"));
        }
        if text.len() > MAX_TEXT {
            return Err(format!("{id}: too long"));
        }
        if !self.chain.iter().any(|l| l == lang) {
            return Ok(());
        }
        let key = (lang.to_owned(), id.to_owned());
        if !self.sent.contains_key(&key) && self.sent.len() >= MAX_SENT {
            return Err(format!("{id}: too many texts"));
        }
        self.sent.insert(key, text.to_owned());
        Ok(())
    }

    /// Programs' texts forgotten (a reset).
    pub fn clear_sent(&mut self) {
        self.sent.clear();
    }

    /// Programs' texts taken over from `old` (the files read again).
    pub fn keep_sent(&mut self, old: Texts) {
        self.sent = old.sent;
    }

    /// The text for `id`, if there is one.
    pub fn get(&self, id: &str) -> Option<&str> {
        let in_lang = |l: &str| {
            let file = self.files.get(l).and_then(|t| t.get(id));
            file.or_else(|| self.sent.get(&(l.to_owned(), id.to_owned()))).map(String::as_str)
        };
        self.chain.iter().find_map(|l| in_lang(l))
    }
}

/// A button's text: `&` marks the letter that presses it, `&&` is a `&`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub text: String,
    /// The letter, lower case, and where it is in `text` (a byte offset).
    pub key: Option<(char, usize)>,
}

impl Label {
    pub fn parse(s: &str) -> Label {
        let mut text = String::with_capacity(s.len());
        let mut key = None;
        let mut chars = s.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '&' {
                match chars.next() {
                    Some('&') => text.push('&'),
                    Some(k) => {
                        if key.is_none() {
                            key = Some((k.to_lowercase().next().unwrap_or(k), text.len()));
                        }
                        text.push(k);
                    }
                    None => {}
                }
            } else {
                text.push(c);
            }
        }
        Label { text, key }
    }
}

/// `de_DE.UTF-8` as a language: `de`; `pt_BR` is `pt-BR`; `C`, `POSIX` and
/// nothing are English.
pub fn from_locale(locale: &str) -> String {
    let name = locale.split(['.', '@']).next().unwrap_or("");
    match name {
        "" | "C" | "POSIX" => FALLBACK.into(),
        n => n.replace('_', "-"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_mark_their_letter() {
        assert_eq!(Label::parse("&Yes"), Label { text: "Yes".into(), key: Some(('y', 0)) });
        assert_eq!(Label::parse("Save && &Quit"), Label { text: "Save & Quit".into(), key: Some(('q', 7)) });
        assert_eq!(Label::parse("Übernehmen").key, None);
        assert_eq!(Label::parse("&Übernehmen").key, Some(('ü', 0)));
    }

    #[test]
    fn texts_are_looked_up_in_the_language_then_english() {
        let mut t = Texts::new("de");
        assert_eq!(t.get("YNC_YES"), Some("&Yes"), "English when German has none");
        assert!(t.add_file("de", "YNC_YES = \"&Ja\"\n\"bad id\" = \"x\"\nN = 3").len() == 2);
        assert_eq!(t.get("YNC_YES"), Some("&Ja"));
        assert_eq!(t.get("COL_RED"), None);
        t.send("en", "COL_RED", "Red").unwrap();
        assert_eq!(t.get("COL_RED"), Some("Red"));
        t.send("de", "COL_RED", "Rot").unwrap();
        assert_eq!(t.get("COL_RED"), Some("Rot"));
        t.send("fr", "COL_RED", "Rouge").unwrap();
        assert_eq!(t.get("COL_RED"), Some("Rot"), "French isn't kept");
        assert!(t.send("de", "YNC_YES", "Klar").is_err(), "termmd's own");
        assert!(t.send("de", "a b", "x").is_err());
        let mut again = Texts::new("de");
        again.keep_sent(t.clone());
        assert_eq!(again.get("COL_RED"), Some("Rot"));
        t.clear_sent();
        assert_eq!(t.get("COL_RED"), None);
    }

    #[test]
    fn a_users_file_comes_before_termmds() {
        let mut t = Texts::new("en");
        t.add_file("en", "YNC_CANCEL = \"&Never mind\"");
        assert_eq!(t.get("YNC_CANCEL"), Some("&Never mind"));
        assert_eq!(t.get("YNC_NO"), Some("&No"));
    }

    #[test]
    fn a_region_falls_back_to_its_language() {
        let mut t = Texts::new("de-AT");
        assert_eq!(t.chain(), ["de-AT", "de", "en"]);
        t.add_file("de", "YNC_YES = \"&Ja\"\nYNC_NO = \"&Nein\"");
        t.add_file("de-AT", "YNC_YES = \"&Jo\"");
        assert_eq!((t.get("YNC_YES"), t.get("YNC_NO"), t.get("OKC_OK")), (Some("&Jo"), Some("&Nein"), Some("&OK")));
    }

    #[test]
    fn locales_name_languages() {
        assert_eq!(from_locale("de_DE.UTF-8"), "de-DE");
        assert_eq!(from_locale("en_AU.UTF-8@euro"), "en-AU");
        assert_eq!(from_locale("C.UTF-8"), "en");
        assert_eq!(from_locale(""), "en");
    }
}
