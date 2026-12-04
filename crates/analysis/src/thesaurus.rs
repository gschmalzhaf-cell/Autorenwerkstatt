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
            let parts: Vec<&str> = line
                .split(';')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect();
            if parts.len() < 2 {
                continue;
            }
            if parts.len() == 2 && parts[1].contains(',') {
                // Einfaches Format: term;syn1,syn2,...
                let term = parts[0];
                let list: Vec<String> = parts[1]
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
                map.entry(term.to_lowercase())
                    .or_default()
                    .extend(list.iter().cloned());
                for s in &list {
                    map.entry(s.to_lowercase())
                        .or_default()
                        .push(term.to_string());
                }
            } else {
                // Standard-OpenThesaurus-Format: wort1;wort2;wort3;... (vollständige Synonymgruppe)
                let cleaned: Vec<String> = parts
                    .iter()
                    .map(|p| {
                        // Optionale Anmerkungen wie "(ugs.)" für den Lookup-Key abstreifen,
                        // im Ergebnis aber lesbar halten.
                        p.trim().to_string()
                    })
                    .collect();
                for (i, w) in cleaned.iter().enumerate() {
                    let key = w
                        .split('(')
                        .next()
                        .unwrap_or(w)
                        .trim()
                        .to_lowercase();
                    if key.is_empty() {
                        continue;
                    }
                    let entry = map.entry(key).or_default();
                    for (j, other) in cleaned.iter().enumerate() {
                        if i != j {
                            entry.push(other.clone());
                        }
                    }
                }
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

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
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
