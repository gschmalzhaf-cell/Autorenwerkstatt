//! Projektweite Volltextsuche & Ersetzen (Literal oder Regex, Groß-/Kleinschreibung)
//! über alle Szenen, Figuren und Glossareinträge.

use autorenwerkstatt_core::Work;
use regex::RegexBuilder;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchQuery {
    pub query: String,
    #[serde(default)]
    pub case_sensitive: bool,
    #[serde(default)]
    pub use_regex: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchHit {
    /// "scene" | "character" | "glossary"
    pub kind: String,
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub line_no: usize,
    pub offset: usize,
    pub len: usize,
    pub snippet: String,
}

fn build_regex(q: &SearchQuery) -> std::result::Result<regex::Regex, String> {
    if q.query.is_empty() {
        return Err("Suchbegriff darf nicht leer sein".into());
    }
    let pattern = if q.use_regex {
        q.query.clone()
    } else {
        regex::escape(&q.query)
    };
    RegexBuilder::new(&pattern)
        .case_insensitive(!q.case_sensitive)
        .build()
        .map_err(|e| format!("Ungültiger regulärer Ausdruck: {e}"))
}

fn make_snippet(text: &str, start: usize, end: usize) -> (usize, String) {
    let line_no = text[..start].bytes().filter(|&b| b == b'\n').count() + 1;
    let line_start = text[..start].rfind('\n').map(|p| p + 1).unwrap_or(0);
    let line_end = text[end..]
        .find('\n')
        .map(|p| end + p)
        .unwrap_or(text.len());
    let line = text[line_start..line_end].trim();
    let snippet: String = line.chars().take(140).collect();
    (line_no, snippet)
}

pub fn search_work(work: &Work, q: &SearchQuery) -> std::result::Result<Vec<SearchHit>, String> {
    let re = build_regex(q)?;
    let mut hits = Vec::new();

    for (chapter, scene) in work.iter_scenes() {
        for m in re.find_iter(&scene.text) {
            let (line_no, snippet) = make_snippet(&scene.text, m.start(), m.end());
            hits.push(SearchHit {
                kind: "scene".into(),
                id: scene.id.clone(),
                title: scene.title.clone(),
                subtitle: format!("Kap. {}: {}", chapter.number, chapter.title),
                line_no,
                offset: m.start(),
                len: m.end() - m.start(),
                snippet,
            });
            if hits.len() >= 500 {
                return Ok(hits);
            }
        }
    }

    for c in &work.characters {
        let blob = format!(
            "{} | {} | {} | {}",
            c.name,
            c.aliases.join(", "),
            c.traits.join(", "),
            c.arc.as_deref().unwrap_or("")
        );
        if let Some(m) = re.find(&blob) {
            hits.push(SearchHit {
                kind: "character".into(),
                id: c.id.clone(),
                title: c.name.clone(),
                subtitle: "Figur".into(),
                line_no: 1,
                offset: m.start(),
                len: m.end() - m.start(),
                snippet: blob.chars().take(140).collect(),
            });
        }
    }

    for g in &work.glossary {
        let blob = format!("{}: {}", g.term, g.definition);
        if let Some(m) = re.find(&blob) {
            hits.push(SearchHit {
                kind: "glossary".into(),
                id: g.term.clone(),
                title: g.term.clone(),
                subtitle: "Glossar".into(),
                line_no: 1,
                offset: m.start(),
                len: m.end() - m.start(),
                snippet: blob.chars().take(140).collect(),
            });
        }
    }

    Ok(hits)
}

/// Ersetzt alle Treffer in den Szenen des Werks (optional auf eine Szene begrenzt).
/// Liefert `(Anzahl Ersetzungen, betroffene Szenen-IDs)`.
pub fn replace_in_work(
    work: &mut Work,
    q: &SearchQuery,
    replacement: &str,
    scene_id_filter: Option<&str>,
) -> std::result::Result<(usize, Vec<String>), String> {
    let re = build_regex(q)?;
    let mut total = 0usize;
    let mut modified_ids = Vec::new();
    for part in &mut work.parts {
        for ch in &mut part.chapters {
            for sc in &mut ch.scenes {
                if let Some(filter) = scene_id_filter {
                    if sc.id != filter {
                        continue;
                    }
                }
                let count = re.find_iter(&sc.text).count();
                if count > 0 {
                    sc.text = if q.use_regex {
                        re.replace_all(&sc.text, replacement).into_owned()
                    } else {
                        re.replace_all(&sc.text, regex::NoExpand(replacement))
                            .into_owned()
                    };
                    total += count;
                    modified_ids.push(sc.id.clone());
                }
            }
        }
    }
    Ok((total, modified_ids))
}

#[cfg(test)]
mod tests {
    use super::*;
    use autorenwerkstatt_core::{Chapter, Character, GlossaryEntry, Part, Scene, WorkKind};

    fn sample_work() -> Work {
        let mut w = Work::new(WorkKind::Novel, "Suche");
        let mut s = Scene::new("Szene 1");
        s.text = "Clara ging durch den Nebel. Der nebel war dicht.".into();
        let mut c = Chapter::new("K1", 1);
        c.scenes.push(s);
        let mut p = Part::new("T1", 1);
        p.chapters.push(c);
        w.parts.push(p);
        w.characters.push(Character::new("Clara"));
        w.glossary.push(GlossaryEntry {
            term: "Nebel".into(),
            definition: "Dichter Dunst".into(),
            occurrences: vec![],
        });
        w
    }

    #[test]
    fn search_across_scenes_chars_glossary() {
        let w = sample_work();
        let hits = search_work(
            &w,
            &SearchQuery {
                query: "nebel".into(),
                case_sensitive: false,
                use_regex: false,
            },
        )
        .unwrap();
        assert_eq!(hits.iter().filter(|h| h.kind == "scene").count(), 2);
        assert_eq!(hits.iter().filter(|h| h.kind == "glossary").count(), 1);
    }

    #[test]
    fn replace_in_scenes_regex_and_literal() {
        let mut w = sample_work();
        let (count, ids) = replace_in_work(
            &mut w,
            &SearchQuery {
                query: "nebel".into(),
                case_sensitive: false,
                use_regex: false,
            },
            "Rauch",
            None,
        )
        .unwrap();
        assert_eq!(count, 2);
        assert_eq!(ids.len(), 1);
        assert!(w.parts[0].chapters[0].scenes[0].text.contains("Rauch"));
    }
}
