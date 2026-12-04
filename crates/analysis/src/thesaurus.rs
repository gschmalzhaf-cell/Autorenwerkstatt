//! Thesaurus auf Basis von OpenThesaurus-Daten (reines Rust-Parsing).
//! Format der `dat`-Datei: eine Zeile pro Eintrag, `term;syn1,syn2,...`.

use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Default)]
pub struct Thesaurus {
    /// kleingeschriebener Begriff -> Synonyme (Originalschreibweise)
    map: HashMap<String, Vec<String>>,
}

impl Thesaurus {
    pub fn from_str(content: &str) -> Self {
        let mut map: HashMap<String, Vec<String>> = HashMap::new();
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((term, syns)) = line.split_once(';') else {
                continue;
            };
            let term = term.trim();
            if term.is_empty() {
                continue;
            }
            let list: Vec<String> = syns
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();
            // Gegenrichtung mit aufnehmen, damit Lookup in beide Richtungen geht.
            map.entry(term.to_lowercase()).or_default().extend(list.iter().cloned());
            for s in &list {
                map.entry(s.to_lowercase())
                    .or_default()
                    .push(term.to_string());
            }
        }
        Thesaurus { map }
    }

    pub fn from_file(path: &Path) -> std::io::Result<Self> {
        Ok(Self::from_str(&std::fs::read_to_string(path)?))
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Synonyme zu einem Begriff (case-insensitive), ohne Duplikate,
    /// optional gefiltert: `register` „lower“ entfernt großgeschriebene
    /// (Eigennamen), „upper“ behält nur großgeschriebene.
    pub fn lookup(&self, term: &str, register: Option<&str>) -> Vec<String> {
        let mut syns = self
            .map
            .get(&term.to_lowercase())
            .cloned()
            .unwrap_or_default();
        match register {
            Some("lower") => syns.retain(|s| !s.chars().next().unwrap().is_uppercase()),
            Some("upper") => syns.retain(|s| s.chars().next().unwrap().is_uppercase()),
            _ => {}
        }
        syns.sort();
        syns.dedup();
        syns
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: &str = "# OpenThesaurus-Auszug\nglücklich;zufrieden,fröhlich\nzufrieden;glücklich,erfüllt\nHaus;Gebäude\n";

    #[test]
    fn lookup_both_directions() {
        let th = Thesaurus::from_str(DATA);
        assert_eq!(th.lookup("glücklich", None), vec!["fröhlich", "zufrieden"]);
        assert_eq!(th.lookup("ZUFRIEDEN", None), vec!["erfüllt", "glücklich"]);
    }

    #[test]
    fn register_filter() {
        let th = Thesaurus::from_str(DATA);
        // „lower“ behält nur kleingeschriebene Synonyme, „upper“ nur Eigennamen.
        assert_eq!(th.lookup("haus", Some("lower")), Vec::<String>::new());
        assert_eq!(th.lookup("haus", Some("upper")), vec!["Gebäude"]);
    }

    #[test]
    fn unknown_term() {
        let th = Thesaurus::from_str(DATA);
        assert!(th.lookup("unbekannt", None).is_empty());
    }
}
