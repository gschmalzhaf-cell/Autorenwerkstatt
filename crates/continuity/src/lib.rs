//! Kontinuitätsprüfungen auf Basis von Figurenprofilen, Glossar und Timeline.

use autorenwerkstatt_core::{SceneRef, Work};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub severity: Severity,
    pub message: String,
    pub scene_ref: Option<SceneRef>,
}

/// Alle Kontinuitätsprüfungen über das gesamte Werk.
pub fn check_all(work: &Work) -> Vec<Finding> {
    let mut findings = Vec::new();
    findings.extend(check_pov(work));
    findings.extend(check_alias_collisions(work));
    findings.extend(check_glossary(work));
    findings.extend(check_timeline_refs(work));
    findings.extend(check_first_appearance(work));
    findings
}

/// POV-Figur muss unter den anwesenden Figuren der Szene sein.
pub fn check_pov(work: &Work) -> Vec<Finding> {
    let mut out = Vec::new();
    for (chapter, scene) in work.iter_scenes() {
        if let Some(pov) = &scene.pov {
            if !scene.present_characters.contains(pov) {
                let name = work
                    .find_character(pov)
                    .map(|c| c.name.clone())
                    .unwrap_or_else(|| pov.clone());
                out.push(Finding {
                    severity: Severity::Warning,
                    message: format!(
                        "POV-Figur „{name}“ ist in Szene „{}“ nicht als anwesend markiert",
                        scene.title
                    ),
                    scene_ref: Some(SceneRef {
                        chapter_id: chapter.id.clone(),
                        scene_id: scene.id.clone(),
                    }),
                });
            }
        }
    }
    out
}

/// Gleicher Name/Alias bei zwei verschiedenen Figuren ist ein Widerspruch.
pub fn check_alias_collisions(work: &Work) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut seen: Vec<(String, String)> = Vec::new();
    for c in &work.characters {
        let mut names = vec![c.name.to_lowercase()];
        names.extend(c.aliases.iter().map(|a| a.to_lowercase()));
        for n in names {
            if let Some((owner, _)) = seen.iter().find(|(_, existing)| existing == &n) {
                if *owner != c.name {
                    out.push(Finding {
                        severity: Severity::Error,
                        message: format!(
                            "Name/Alias „{n}“ wird von „{}“ und „{}“ verwendet",
                            owner, c.name
                        ),
                        scene_ref: None,
                    });
                }
            } else {
                seen.push((c.name.clone(), n));
            }
        }
    }
    out
}

/// Glossar: Vorkommen, die auf nicht mehr existierende Szenen zeigen, und
/// Begriffe, die im Text gar nicht vorkommen.
pub fn check_glossary(work: &Work) -> Vec<Finding> {
    let mut out = Vec::new();
    for entry in &work.glossary {
        for occ in &entry.occurrences {
            if work.resolve_ref(occ).is_none() {
                out.push(Finding {
                    severity: Severity::Warning,
                    message: format!(
                        "Glossarbegriff „{}“ verweist auf eine nicht mehr existierende Szene",
                        entry.term
                    ),
                    scene_ref: Some(occ.clone()),
                });
            }
        }
        if find_term_occurrences(work, &entry.term).is_empty() {
            out.push(Finding {
                severity: Severity::Info,
                message: format!(
                    "Glossarbegriff „{}“ kommt im aktuellen Text nicht vor",
                    entry.term
                ),
                scene_ref: None,
            });
        }
    }
    out
}

/// Timeline-Einträge dürfen nur auf existierende Szenen verweisen.
pub fn check_timeline_refs(work: &Work) -> Vec<Finding> {
    let mut out = Vec::new();
    for event in &work.timeline {
        for r in &event.scene_refs {
            if work.resolve_ref(r).is_none() {
                out.push(Finding {
                    severity: Severity::Warning,
                    message: format!(
                        "Timeline-Ereignis „{}“ verweist auf eine nicht mehr existierende Szene",
                        event.title
                    ),
                    scene_ref: Some(r.clone()),
                });
            }
        }
    }
    out
}

/// first_appearance muss auf eine Szene zeigen, in der die Figur anwesend ist.
pub fn check_first_appearance(work: &Work) -> Vec<Finding> {
    let mut out = Vec::new();
    for c in &work.characters {
        if let Some(r) = &c.first_appearance {
            match work.resolve_ref(r) {
                None => out.push(Finding {
                    severity: Severity::Warning,
                    message: format!(
                        "Erstes Auftreten von „{}“ zeigt auf eine nicht mehr existierende Szene",
                        c.name
                    ),
                    scene_ref: Some(r.clone()),
                }),
                Some((chapter, scene)) => {
                    if !scene.present_characters.contains(&c.id) {
                        out.push(Finding {
                            severity: Severity::Warning,
                            message: format!(
                                "„{}“ ist als erstes Auftreten in „{}“ markiert, dort aber nicht anwesend",
                                c.name, scene.title
                            ),
                            scene_ref: Some(SceneRef {
                                chapter_id: chapter.id.clone(),
                                scene_id: scene.id.clone(),
                            }),
                        });
                    }
                }
            }
        }
    }
    out
}

/// Kompakte Zusammenfassung des Werks als Kontext für Folgebände
/// (Serien-Kontext-Export): Figuren, Glossar, Timeline, Stil-Soll.
pub fn series_context_export(work: &Work) -> String {
    let mut out = String::new();
    out.push_str(&format!("# Serienkontext: {}\n\n", work.title));
    out.push_str(&format!("Werk-Typ: {:?}, {} Szenen, {} Wörter\n\n",
        work.kind, work.scene_count(), work.word_count()));
    out.push_str("## Figuren\n");
    for c in &work.characters {
        out.push_str(&format!("- {} (Aliase: {})\n", c.name,
            if c.aliases.is_empty() { "-".into() } else { c.aliases.join(", ") }));
        if !c.traits.is_empty() {
            out.push_str(&format!("  Merkmale: {}\n", c.traits.join("; ")));
        }
        if let Some(arc) = &c.arc {
            out.push_str(&format!("  Bogen: {arc}\n"));
        }
        for r in &c.relations {
            let name = work.find_character(&r.target_id).map(|t| t.name.as_str()).unwrap_or("?");
            out.push_str(&format!("  Relation: {} ({})\n", name, r.kind));
        }
    }
    out.push_str("\n## Glossar\n");
    for g in &work.glossary {
        out.push_str(&format!("- {}: {}\n", g.term, g.definition));
    }
    out.push_str("\n## Timeline\n");
    for e in &work.timeline {
        out.push_str(&format!("- [{}] {}\n", e.time_marker, e.title));
    }
    out
}

/// Zählt Vorkommen eines Begriffs (case-insensitive, Wortgrenzen) je Szene.
pub fn find_term_occurrences(work: &Work, term: &str) -> Vec<SceneRef> {
    let needle = term.to_lowercase();
    let mut out = Vec::new();
    for (chapter, scene) in work.iter_scenes() {
        let lower = scene.text.to_lowercase();
        if contains_word(&lower, &needle) {
            out.push(SceneRef {
                chapter_id: chapter.id.clone(),
                scene_id: scene.id.clone(),
            });
        }
    }
    out
}

fn contains_word(haystack: &str, needle: &str) -> bool {
    let mut from = 0;
    while let Some(pos) = haystack[from..].find(needle).map(|p| p + from) {
        let before_ok = pos == 0 || !haystack[..pos].chars().last().unwrap().is_alphanumeric();
        let end = pos + needle.len();
        let after_ok =
            end >= haystack.len() || !haystack[end..].chars().next().unwrap().is_alphanumeric();
        if before_ok && after_ok {
            return true;
        }
        from = end;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use autorenwerkstatt_core::{Chapter, Character, Part, Scene};

    fn work_with_pov_gap() -> Work {
        let mut w = Work::new(autorenwerkstatt_core::WorkKind::Novel, "T");
        let mut ch = Character::new("Ada");
        ch.id = "ada".into();
        w.characters.push(ch);
        let mut scene = Scene::new("Szene 1");
        scene.pov = Some("ada".into()); // nicht anwesend
        scene.text = "Aetherion glänzte.".into();
        let mut chapter = Chapter::new("K1", 1);
        chapter.scenes.push(scene);
        let mut part = Part::new("P1", 1);
        part.chapters.push(chapter);
        w.parts.push(part);
        w.glossary.push(autorenwerkstatt_core::GlossaryEntry {
            term: "Aetherion".into(),
            definition: "Artefakt".into(),
            occurrences: vec![],
        });
        w
    }

    #[test]
    fn pov_gap_detected() {
        let w = work_with_pov_gap();
        let findings = check_pov(&w);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].severity, Severity::Warning);
    }

    #[test]
    fn glossary_occurrences_found() {
        let w = work_with_pov_gap();
        let occ = find_term_occurrences(&w, "aetherion");
        assert_eq!(occ.len(), 1);
        let findings = check_glossary(&w);
        assert!(findings.is_empty()); // Begriff kommt vor, occurrences leer = ok
    }

    #[test]
    fn series_context_contains_core_sections() {
        let mut w = work_with_pov_gap();
        w.characters[0].traits = vec!["blaue Augen".into()];
        w.timeline.push(autorenwerkstatt_core::TimelineEvent::new(
            "Sturm",
            "Tag 3, Abend",
        ));
        let ctx = series_context_export(&w);
        assert!(ctx.contains("# Serienkontext: T"));
        assert!(ctx.contains("## Figuren"));
        assert!(ctx.contains("Ada"));
        assert!(ctx.contains("blaue Augen"));
        assert!(ctx.contains("## Glossar"));
        assert!(ctx.contains("## Timeline"));
        assert!(ctx.contains("[Tag 3, Abend] Sturm"));
    }

    #[test]
    fn alias_collision() {
        let mut w = work_with_pov_gap();
        let mut other = Character::new("Bob");
        other.aliases = vec!["Ada".into()];
        w.characters.push(other);
        let findings = check_alias_collisions(&w);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].severity, Severity::Error);
    }
}
