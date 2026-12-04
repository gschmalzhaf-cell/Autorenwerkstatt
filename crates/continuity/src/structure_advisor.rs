//! Automatische Strukturverbesserungs-Vorschläge:
//! prüft Drei-Akt-Balance, Kapitel- & Szenen-Pacing, Dialog-Anteil,
//! Figuren-Präsenzlücken, Wortziel-Abweichungen und strukturelle Vollständigkeit.

use crate::Severity;
use autorenwerkstatt_core::{SceneRef, Status, Work, WorkKind};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StructureSuggestion {
    /// "balance" | "pacing" | "dialogue" | "arcs" | "completeness"
    pub category: String,
    pub severity: Severity,
    pub title: String,
    pub detail: String,
    pub recommendation: String,
    pub scene_ref: Option<SceneRef>,
}

/// Analysiert das gesamte Werk und liefert konkrete Strukturverbesserungen.
pub fn suggest_structure_improvements(work: &Work) -> Vec<StructureSuggestion> {
    let mut out = Vec::new();
    check_empty_containers(work, &mut out);
    check_three_act_balance(work, &mut out);
    check_chapter_pacing(work, &mut out);
    check_scene_pacing_and_dialogue(work, &mut out);
    check_character_arcs_and_gaps(work, &mut out);
    check_metadata_completeness(work, &mut out);
    out
}

fn check_empty_containers(work: &Work, out: &mut Vec<StructureSuggestion>) {
    if work.parts.is_empty() {
        out.push(StructureSuggestion {
            category: "completeness".into(),
            severity: Severity::Warning,
            title: "Werk hat noch keine Teile/Akte".into(),
            detail: "Es wurden noch keine Struktur-Ebenen angelegt.".into(),
            recommendation: "Lege mindestens einen Teil bzw. Akt mit Kapiteln und Szenen an.".into(),
            scene_ref: None,
        });
        return;
    }
    for part in &work.parts {
        if part.chapters.is_empty() {
            out.push(StructureSuggestion {
                category: "completeness".into(),
                severity: Severity::Warning,
                title: format!("Leerer Teil: „{}“", part.title),
                detail: "Dieser Teil enthält noch keine Kapitel.".into(),
                recommendation: "Kapitel hinzufügen oder den ungenutzten Teil entfernen.".into(),
                scene_ref: None,
            });
        }
        for ch in &part.chapters {
            if ch.scenes.is_empty() {
                out.push(StructureSuggestion {
                    category: "completeness".into(),
                    severity: Severity::Warning,
                    title: format!("Leeres Kapitel {}: „{}“", ch.number, ch.title),
                    detail: "Dieses Kapitel enthält noch keine Szenen.".into(),
                    recommendation: "Mindestens eine Szene anlegen oder das Kapitel entfernen.".into(),
                    scene_ref: None,
                });
            }
        }
    }
}

fn check_three_act_balance(work: &Work, out: &mut Vec<StructureSuggestion>) {
    let chapters: Vec<_> = work.parts.iter().flat_map(|p| p.chapters.iter()).collect();
    if chapters.len() < 3 {
        return;
    }
    let total_words: u64 = chapters.iter().map(|c| c.word_count()).sum();
    if total_words < 500 {
        return;
    }
    let third = chapters.len() / 3;
    let act1: u64 = chapters[..third].iter().map(|c| c.word_count()).sum();
    let act2: u64 = chapters[third..2 * third].iter().map(|c| c.word_count()).sum();
    let act3: u64 = chapters[2 * third..].iter().map(|c| c.word_count()).sum();

    let p1 = act1 as f64 / total_words as f64 * 100.0;
    let p2 = act2 as f64 / total_words as f64 * 100.0;
    let p3 = act3 as f64 / total_words as f64 * 100.0;

    if p1 > 38.0 {
        out.push(StructureSuggestion {
            category: "balance".into(),
            severity: Severity::Warning,
            title: format!("Akt 1 ist sehr umfangreich ({p1:.0}% der Wortzahl)"),
            detail: format!("Akt-Verteilung aktuell: Akt 1 = {p1:.0}%, Akt 2 = {p2:.0}%, Akt 3 = {p3:.0}% (Richtwert ~25/50/25%)."),
            recommendation: "Prüfe, ob die Exposition gestrafft oder der auslösende Moment früher platziert werden kann.".into(),
            scene_ref: None,
        });
    }
    if p3 < 12.0 {
        out.push(StructureSuggestion {
            category: "balance".into(),
            severity: Severity::Warning,
            title: format!("Akt 3 wirkt sehr kurz ({p3:.0}% der Wortzahl)"),
            detail: format!("Akt-Verteilung aktuell: Akt 1 = {p1:.0}%, Akt 2 = {p2:.0}%, Akt 3 = {p3:.0}%."),
            recommendation: "Gib dem Höhepunkt und der Auflösung mehr Raum, damit das Ende nicht überhastet wirkt.".into(),
            scene_ref: None,
        });
    }
    if p2 < 30.0 && total_words >= 1500 {
        out.push(StructureSuggestion {
            category: "balance".into(),
            severity: Severity::Info,
            title: format!("Mittelteil (Akt 2) ist relativ kurz ({p2:.0}%)"),
            detail: format!("Akt-Verteilung: Akt 1 = {p1:.0}%, Akt 2 = {p2:.0}%, Akt 3 = {p3:.0}%."),
            recommendation: "Erwäge zusätzliche Komplikationen, Nebenhandlungen oder einen klareren Midpoint im Mittelteil.".into(),
            scene_ref: None,
        });
    }
}

fn check_chapter_pacing(work: &Work, out: &mut Vec<StructureSuggestion>) {
    let chapters: Vec<_> = work.parts.iter().flat_map(|p| p.chapters.iter()).collect();
    let non_empty: Vec<_> = chapters.iter().filter(|c| c.word_count() > 0).collect();
    if non_empty.is_empty() {
        return;
    }
    let avg = non_empty.iter().map(|c| c.word_count()).sum::<u64>() as f64 / non_empty.len() as f64;

    for ch in &chapters {
        let wc = ch.word_count();
        let first_ref = ch.scenes.first().map(|s| SceneRef {
            chapter_id: ch.id.clone(),
            scene_id: s.id.clone(),
        });

        if non_empty.len() >= 3 && avg >= 400.0 && wc as f64 > avg * 2.2 {
            out.push(StructureSuggestion {
                category: "pacing".into(),
                severity: Severity::Warning,
                title: format!("Kapitel {} („{}“) ist überdurchschnittlich lang ({wc} W.)", ch.number, ch.title),
                detail: format!("Der Kapitel-Durchschnitt liegt bei {:.0} Wörtern (Faktor {:.1}×).", avg, wc as f64 / avg),
                recommendation: "Teile das Kapitel an einem natürlichen Szenenwechsel in zwei Kapitel für gleichmäßigeres Pacing.".into(),
                scene_ref: first_ref.clone(),
            });
        } else if non_empty.len() >= 3 && avg >= 600.0 && wc > 0 && wc < 200 {
            out.push(StructureSuggestion {
                category: "pacing".into(),
                severity: Severity::Info,
                title: format!("Kapitel {} („{}“) ist sehr kurz ({wc} W.)", ch.number, ch.title),
                detail: format!("Der Kapitel-Durchschnitt liegt bei {:.0} Wörtern.", avg),
                recommendation: "Prüfe, ob das Kapitel ausgebaut oder mit dem vorherigen/nächsten Kapitel zusammengelegt werden sollte.".into(),
                scene_ref: first_ref.clone(),
            });
        }

        if let Some(target) = ch.word_target {
            if target > 0 {
                if wc > (target * 13 / 10) {
                    out.push(StructureSuggestion {
                        category: "pacing".into(),
                        severity: Severity::Info,
                        title: format!("Kapitel {} überschreitet Wortziel ({wc} / {target} W.)", ch.number),
                        detail: format!("Kapitel „{}“ liegt deutlich über dem gesetzten Wortziel.", ch.title),
                        recommendation: "Straffen oder Wortziel/Kapitelaufteilung anpassen.".into(),
                        scene_ref: first_ref.clone(),
                    });
                } else if ch.status == Status::Done && wc < target / 2 {
                    out.push(StructureSuggestion {
                        category: "pacing".into(),
                        severity: Severity::Info,
                        title: format!("Fertiges Kapitel {} unter 50% des Wortziels ({wc} / {target} W.)", ch.number),
                        detail: format!("Kapitel „{}“ ist als „Fertig“ markiert, hat aber erst {wc} Wörter.", ch.title),
                        recommendation: "Wortziel korrigieren oder prüfen, ob noch Szenen fehlen.".into(),
                        scene_ref: first_ref,
                    });
                }
            }
        }
    }
}

fn dialogue_ratio(text: &str) -> f64 {
    if text.is_empty() {
        return 0.0;
    }
    let mut in_quote = false;
    let mut q_chars = 0usize;
    let mut total = 0usize;
    for c in text.chars() {
        if !c.is_whitespace() {
            total += 1;
        }
        if matches!(c, '„' | '«') {
            in_quote = true;
        } else if matches!(c, '“' | '»') {
            in_quote = false;
        } else if c == '"' {
            in_quote = !in_quote;
        } else if in_quote && !c.is_whitespace() {
            q_chars += 1;
        }
    }
    if total == 0 {
        0.0
    } else {
        q_chars as f64 / total as f64
    }
}

fn check_scene_pacing_and_dialogue(work: &Work, out: &mut Vec<StructureSuggestion>) {
    for (ch, sc) in work.iter_scenes() {
        let wc = sc.word_count();
        let sref = Some(SceneRef {
            chapter_id: ch.id.clone(),
            scene_id: sc.id.clone(),
        });
        if wc > 2500 {
            out.push(StructureSuggestion {
                category: "pacing".into(),
                severity: Severity::Warning,
                title: format!("Sehr lange Szene: „{}“ ({wc} Wörter)", sc.title),
                detail: format!("In Kapitel {} – Szenen über 2.500 Wörter können das Tempo bremsen.", ch.number),
                recommendation: "Suche nach einem Orts-, Zeit- oder Wendepunktwechsel und teile die Szene auf.".into(),
                scene_ref: sref.clone(),
            });
        } else if wc > 0 && wc < 80 && sc.status == Status::Done {
            out.push(StructureSuggestion {
                category: "pacing".into(),
                severity: Severity::Info,
                title: format!("Sehr knappe fertige Szene: „{}“ ({wc} Wörter)", sc.title),
                detail: format!("In Kapitel {} als „Fertig“ markiert, aber unter 80 Wörtern.", ch.number),
                recommendation: "Prüfe, ob die Szene szenisch ausgebaut oder in eine Nachbarszene integriert werden kann.".into(),
                scene_ref: sref.clone(),
            });
        }

        if work.kind == WorkKind::Novel && wc >= 600 {
            let ratio = dialogue_ratio(&sc.text);
            if ratio < 0.04 {
                out.push(StructureSuggestion {
                    category: "dialogue".into(),
                    severity: Severity::Info,
                    title: format!("Wenig Dialog in „{}“ ({:.0}% Rede)", sc.title, ratio * 100.0),
                    detail: format!("Bei {wc} Wörtern besteht die Szene fast nur aus Fließtext/Beschreibung."),
                    recommendation: "Prüfe, ob aktive Interaktion oder Dialog die Szene lebendiger macht.".into(),
                    scene_ref: sref.clone(),
                });
            } else if ratio > 0.85 {
                out.push(StructureSuggestion {
                    category: "dialogue".into(),
                    severity: Severity::Info,
                    title: format!("Sehr hoher Dialog-Anteil in „{}“ ({:.0}%)", sc.title, ratio * 100.0),
                    detail: "Fast ausschließlich wörtliche Rede ohne viel Handlung oder Atmosphäre.".into(),
                    recommendation: "Ergänze Körpersprache, Sinneseindrücke oder kleine Aktionen („Action Beats“).".into(),
                    scene_ref: sref,
                });
            }
        }
    }
}

fn check_character_arcs_and_gaps(work: &Work, out: &mut Vec<StructureSuggestion>) {
    let scenes: Vec<_> = work.iter_scenes().collect();
    if scenes.len() < 4 || work.characters.is_empty() {
        return;
    }
    for c in &work.characters {
        let mut indices = Vec::new();
        for (idx, (_, sc)) in scenes.iter().enumerate() {
            if sc.present_characters.contains(&c.id) || sc.pov.as_deref() == Some(&c.id) {
                indices.push(idx);
            }
        }
        if indices.is_empty() {
            out.push(StructureSuggestion {
                category: "arcs".into(),
                severity: Severity::Info,
                title: format!("Figur „{}“ tritt in keiner Szene auf", c.name),
                detail: "Die Figur ist im Figurenprofil angelegt, aber keiner Szene zugeordnet.".into(),
                recommendation: "Szenen-Anwesenheit zuordnen (oder per Auto-Erkennung aktualisieren) bzw. Figur streichen.".into(),
                scene_ref: None,
            });
            continue;
        }
        if indices.len() >= 2 {
            for win in indices.windows(2) {
                let gap = win[1] - win[0] - 1;
                if gap >= 5 {
                    let (ch, sc) = scenes[win[1]];
                    out.push(StructureSuggestion {
                        category: "arcs".into(),
                        severity: Severity::Info,
                        title: format!("Lange Pause bei Figur „{}“ ({gap} Szenen abwesend)", c.name),
                        detail: format!("Zwischen Szene {} und „{}“ kommt die Figur nicht vor.", win[0] + 1, sc.title),
                        recommendation: "Prüfe, ob ein kurzer Zwischenauftritt oder eine Erwähnung den Erzählstrang wachhält.".into(),
                        scene_ref: Some(SceneRef {
                            chapter_id: ch.id.clone(),
                            scene_id: sc.id.clone(),
                        }),
                    });
                    break;
                }
            }
        }
    }
}

fn check_metadata_completeness(work: &Work, out: &mut Vec<StructureSuggestion>) {
    let mut missing_summary = 0usize;
    let mut missing_pov = 0usize;
    for (_, sc) in work.iter_scenes() {
        if sc.word_count() >= 50 {
            if sc.summary.trim().is_empty() {
                missing_summary += 1;
            }
            if sc.pov.is_none() && work.kind == WorkKind::Novel && !work.characters.is_empty() {
                missing_pov += 1;
            }
        }
    }
    if missing_summary >= 3 {
        out.push(StructureSuggestion {
            category: "completeness".into(),
            severity: Severity::Info,
            title: format!("{missing_summary} Szenen ohne Zusammenfassung"),
            detail: "Ohne Kurzbeschreibung bleibt das Corkboard unübersichtlich.".into(),
            recommendation: "Trage in der Szenen-Meta-Leiste eine Ein-Satz-Zusammenfassung nach (oder lass sie per KI-Prompt erstellen).".into(),
            scene_ref: None,
        });
    }
    if missing_pov >= 2 {
        out.push(StructureSuggestion {
            category: "completeness".into(),
            severity: Severity::Info,
            title: format!("{missing_pov} Szenen ohne Perspektive (POV)"),
            detail: "Ohne POV-Zuordnung kann der Perspektiven-Tracker keine ungewollten Wechsel erkennen.".into(),
            recommendation: "Weise den Szenen in der Meta-Leiste ihre POV-Figur zu.".into(),
            scene_ref: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use autorenwerkstatt_core::{Chapter, Part, Scene};

    #[test]
    fn detects_act_imbalance_and_long_scene() {
        let mut w = Work::new(WorkKind::Novel, "Strukturtest");
        let mut p = Part::new("Teil 1", 1);

        let mut c1 = Chapter::new("Lang", 1);
        let mut s1 = Scene::new("Riesenszene");
        s1.text = "Wort ".repeat(2600);
        c1.scenes.push(s1);

        let mut c2 = Chapter::new("Mitte", 2);
        let mut s2 = Scene::new("Normal");
        s2.text = "Wort ".repeat(400);
        c2.scenes.push(s2);

        let mut c3 = Chapter::new("Ende", 3);
        let mut s3 = Scene::new("Kurz");
        s3.text = "Wort ".repeat(100);
        c3.scenes.push(s3);

        p.chapters.push(c1);
        p.chapters.push(c2);
        p.chapters.push(c3);
        w.parts.push(p);

        let suggestions = suggest_structure_improvements(&w);
        assert!(suggestions.iter().any(|s| s.category == "balance"));
        assert!(suggestions.iter().any(|s| s.title.contains("Sehr lange Szene")));
        assert!(suggestions.iter().any(|s| s.category == "dialogue"));
    }
}
