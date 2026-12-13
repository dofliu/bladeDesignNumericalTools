//! Minimal reader for OpenFAST-style key/value input files.
//!
//! OpenFAST primary input files contain lines of the form
//! `<value>  <Key>  - <description>`. This reader collects the first two
//! whitespace-separated tokens of every line whose second token looks like an
//! identifier. It is enough to read scalars such as `TMax` or `DT`; tables and
//! lists are handled by dedicated parsers (to be added with the deck importer).

use std::collections::BTreeMap;

/// Key/value pairs (keys case-insensitive, stored lower-case). Values keep any
/// surrounding quotes removed.
#[derive(Debug, Clone, Default)]
pub struct KeyValues(BTreeMap<String, String>);

impl KeyValues {
    pub fn parse(text: &str) -> Self {
        let mut map = BTreeMap::new();
        for line in text.lines() {
            let mut it = line.split_whitespace();
            let (Some(v), Some(k)) = (it.next(), it.next()) else {
                continue;
            };
            let ident = k.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                && k.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '(' || c == ')');
            if ident {
                map.entry(k.to_ascii_lowercase())
                    .or_insert_with(|| v.trim_matches('"').to_string());
            }
        }
        KeyValues(map)
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.0.get(&key.to_ascii_lowercase()).map(String::as_str)
    }

    /// Parse a value as `f64`; `None` if missing or not numeric (e.g. "default").
    pub fn f64(&self, key: &str) -> Option<f64> {
        self.get(key)?.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_scalars_and_defaults() {
        let kv = KeyValues::parse(
            "------- OpenFAST INPUT FILE -------\n\
             False         Echo            - Echo input data\n\
             60   TMax            - Total run time (s)\n\
             0.00625   DT              - Recommended module time step (s)\n\
             \"default\"     DT_Out          - Time step for tabular output (s)\n",
        );
        assert_eq!(kv.f64("tmax"), Some(60.0));
        assert_eq!(kv.f64("DT"), Some(0.00625));
        assert_eq!(kv.get("DT_Out"), Some("default"));
        assert_eq!(kv.f64("DT_Out"), None);
        assert_eq!(kv.get("Echo"), Some("False"));
    }
}
