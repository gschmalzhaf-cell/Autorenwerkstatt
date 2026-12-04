//! Kontinuitätsprüfungen auf Basis von Figurenprofilen, Glossar und Timeline,
//! automatische Erkennung (Figuren/Glossar/Timeline) und Struktur-Berater.

pub mod auto_extract;
pub mod structure_advisor;

pub use auto_extract::{
    apply_detected_characters, apply_detected_glossary, apply_detected_timeline,
    detect_characters, detect_glossary, detect_timeline, detect_world_all, AutoWorldReport,
    DetectedCharacter, DetectedGlossaryTerm, DetectedTimelineEvent,
};
pub use structure_advisor::{suggest_structure_improvements, StructureSuggestion};

use autorenwerkstatt_core::{SceneCard, SceneRef, Work};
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
    findings.extend(check_pov_switches(work));
    findings.extend(check_timeline_consistency(work));
    findings.extend(check_alias_collisions(work));
    findings.extend(check_glossary(work));
    findings.extend(check_timeline_refs(work));
    findings.extend(check_first_appearance(work));
    findings
}

/// Unbeabsichtigter Perspektivwechsel: zwei aufeinanderfolgende Szenen
/// desselben Kapitels mit unterschiedlicher POV.
pub fn check_pov_switches(work: &Work) -> Vec<Finding> {
    let mut out = Vec::new();
    for part in &work.parts {
        for chapter in &part.chapters {
            let mut prev: Option<(&autorenwerkstatt_core::Scene, Option<&String>)> = None;
            for scene in &chapter.scenes {
                if let Some((prev_scene, prev_pov)) = prev {
                    if prev_pov != scene.pov.as_ref() && prev_pov.is_some() && scene.pov.is_some() {
                        out.push(Finding {
                            severity: Severity::Info,
                            message: format!(
                                "Perspektivwechsel von „{}“ zu Szene „{}“ im selben Kapitel",
                                prev_scene.title, scene.title
                            ),
                            scene_ref: Some(SceneRef {
                                chapter_id: chapter.id.clone(),
                                scene_id: scene.id.clone(),
                            }),
                        });
                    }
                }
                prev = Some((scene, scene.pov.as_ref()));
            }
        }
    }
    out
}

const DAY_PARTS: [(&str, u8); 5] = [
    ("morgen", 0),
    ("vormittag", 1),
    ("mittag", 2),
    ("nachmittag", 3),
    ("abend", 4),
];

fn parse_day(marker: &str) -> Option<u32> {
    let lower = marker.to_lowercase();
    let mut rest = lower.as_str();
    for word in ["tag", "kapitel", "szene"] {
        if let Some(r) = rest.strip_prefix(word) {
            rest = r.trim_start();
            break;
        }
    }
    rest.split(|c: char| !c.is_ascii_digit())
        .find_map(|p| p.parse::<u32>().ok())
}

fn parse_day_part(marker: &str) -> Option<u8> {
    let lower = marker.to_lowercase();
    DAY_PARTS
        .iter()
        .find(|(name, _)| lower.contains(name))
        .map(|(_, rank)| *rank)
}

/// Timeline-Konsistenz in Dokumentreihenfolge: ein „Tag N“ darf nicht
/// kleiner sein als der größte bisher gesehene Tag; innerhalb eines Tags
/// müssen Tageszeiten aufsteigend sein.
pub fn check_timeline_consistency(work: &Work) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut max_day: Option<(u32, String)> = None;
    let mut last_day: Option<u32> = None;
    let mut last_part: Option<u8> = None;
    for (chapter, scene) in work.iter_scenes() {
        let Some(marker) = &scene.time_marker else {
            continue;
        };
        let day = parse_day(marker);
        let part = parse_day_part(marker);
        if let Some(d) = day {
            if let Some((max, max_marker)) = &max_day {
                if d < *max {
                    out.push(Finding {
                        severity: Severity::Warning,
                        message: format!(
                            "Szene „{}“ ist mit „{marker}“ markiert, liegt aber nach „{max_marker}“ (Tag {max})",
                            scene.title
                        ),
                        scene_ref: Some(SceneRef {
                            chapter_id: chapter.id.clone(),
                            scene_id: scene.id.clone(),
                        }),
                    });
                } else if d > *max {
                    max_day = Some((d, marker.clone()));
                    last_part = None;
                }
            } else {
                max_day = Some((d, marker.clone()));
            }
            if last_day == Some(d) {
                if let (Some(p), Some(lp)) = (part, last_part) {
                    if p < lp {
                        out.push(Finding {
                            severity: Severity::Warning,
                            message: format!(
                                "Tageszeit in „{}“ („{marker}“) liegt vor der vorherigen Szene an Tag {d}",
                                scene.title
                            ),
                            scene_ref: Some(SceneRef {
                                chapter_id: chapter.id.clone(),
                                scene_id: scene.id.clone(),
                            }),
                        });
                    }
                }
                last_part = part.or(last_part);
            } else {
                last_day = Some(d);
                last_part = part;
            }
        }
    }
    out
}

/// Szenen-Karten fürs Corkboard.
pub fn scene_cards(work: &Work) -> Vec<SceneCard> {
    work.iter_scenes()
        .map(|(chapter, scene)| SceneCard {
            scene_id: scene.id.clone(),
            chapter_id: chapter.id.clone(),
            chapter_number: chapter.number,
            title: scene.title.clone(),
            summary: scene.summary.clone(),
            status: scene.status,
            pov_name: scene
                .pov
                .as_ref()
                .and_then(|id| work.find_character(id))
                .map(|c| c.name.clone()),
            time_marker: scene.time_marker.clone(),
            present: scene
                .present_characters
                .iter()
                .filter_map(|id| work.find_character(id).map(|c| c.name.clone()))
                .collect(),
            word_count: scene.word_count(),
        })
        .collect()
}

/// Beat-Sheet Drei-Akt: Kapitel werden in drei gleich große Akte aufgeteilt.
pub fn beat_sheet(work: &Work) -> Vec<(String, u32, Vec<String>)> {
    let chapters: Vec<&autorenwerkstatt_core::Chapter> =
        work.parts.iter().flat_map(|p| p.chapters.iter()).collect();
    let n = chapters.len();
    let third = n / 3;
    let bounds = [(0, third), (third, 2 * third), (2 * third, n)];
    let names = ["Akt 1", "Akt 2", "Akt 3"];
    bounds
        .iter()
        .zip(names)
        .map(|((from, to), name)| {
            (
                name.to_string(),
                (*to - *from) as u32,
                chapters[*from..*to]
                    .iter()
                    .map(|c| format!("Kapitel {}: {}", c.number, c.title))
                    .collect(),
            )
        })
        .collect()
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
    let mut seen: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for c in &work.characters {
        let mut names = vec![c.name.to_lowercase()];
        names.extend(c.aliases.iter().map(|a| a.to_lowercase()));
        for n in names {
            if let Some(owner) = seen.get(&n) {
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
                seen.insert(n, c.name.clone());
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

    fn work_with_timeline() -> Work {
        let mut w = Work::new(autorenwerkstatt_core::WorkKind::Novel, "T");
        let mut chapter = Chapter::new("K1", 1);
        let mut s1 = Scene::new(" früh");
        s1.time_marker = Some("Tag 2, Morgen".into());
        let mut s2 = Scene::new("später");
        s2.time_marker = Some("Tag 1, Abend".into()); // Tag-Rücksprung
        let mut s3 = Scene::new("danach");
        s3.time_marker = Some("Tag 2, Nacht".into()); // Nacht > Morgen an Tag 2 ok
        chapter.scenes.push(s1);
        chapter.scenes.push(s2);
        chapter.scenes.push(s3);
        let mut part = Part::new("P1", 1);
        part.chapters.push(chapter);
        w.parts.push(part);
        w
    }

    #[test]
    fn timeline_day_regression_detected() {
        let w = work_with_timeline();
        let findings = check_timeline_consistency(&w);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].message.contains("Tag 2"));
    }

    #[test]
    fn pov_switch_info() {
        let mut w = work_with_pov_gap();
        let mut ch2 = Character::new("Bob");
        ch2.id = "bob".into();
        w.characters.push(ch2);
        let mut scene2 = Scene::new("Szene 2");
        scene2.pov = Some("bob".into());
        scene2.present_characters = vec!["bob".into()];
        let chapter = &mut w.parts[0].chapters[0];
        chapter.scenes[0].pov = Some("ada".into());
        chapter.scenes[0].present_characters = vec!["ada".into()];
        chapter.scenes.push(scene2);
        let findings = check_pov_switches(&w);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].severity, Severity::Info);
    }

    #[test]
    fn cards_and_beat_sheet() {
        let w = work_with_pov_gap();
        let cards = scene_cards(&w);
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].title, "Szene 1");
        assert_eq!(cards[0].word_count, 2);
        let beats = beat_sheet(&w);
        assert_eq!(beats.len(), 3);
        assert_eq!(beats[0].0, "Akt 1");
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
