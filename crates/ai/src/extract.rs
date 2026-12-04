//! Extraktions-Pipeline (Phase 3): Figuren- und Glossar-Entwürfe per
//! JSON-Schema aus Szenentext extrahieren und als Vorschläge anwenden.
//! Nie ohne Bestätigung: apply_* liefert ein Änderungsprotokoll.

use super::{complete_json_as, LlmProvider, Prompt, Result, Router, Task};
use autorenwerkstatt_core::{Character, GlossaryEntry, Relation, SceneRef, Work};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RelationDraft {
    pub name: String,
    pub kind: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterDraft {
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    #[serde(default)]
    pub traits: Vec<String>,
    #[serde(default)]
    pub relations: Vec<RelationDraft>,
    pub arc: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlossaryDraft {
    pub term: String,
    pub definition: String,
}

#[derive(Debug, Deserialize)]
struct CharacterExtraction {
    characters: Vec<CharacterDraft>,
}

#[derive(Debug, Deserialize)]
struct GlossaryExtraction {
    entries: Vec<GlossaryDraft>,
}

pub fn character_schema() -> serde_json::Value {
    serde_json::json!({
        "type": "object",
        "properties": {
            "characters": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "name": { "type": "string" },
                        "aliases": { "type": "array", "items": { "type": "string" } },
                        "traits": { "type": "array", "items": { "type": "string" } },
                        "relations": {
                            "type": "array",
                            "items": {
                                "type": "object",
                                "properties": {
                                    "name": { "type": "string" },
                                    "kind": { "type": "string" },
                                    "note": { "type": ["string", "null"] }
                                },
                                "required": ["name", "kind"]
                            }
                        },
                        "arc": { "type": ["string", "null"] }
                    },
                    "required": ["name"]
                }
            }
        },
        "required": ["characters"]
    })
}

pub fn glossary_schema() -> serde_json::Value {
    serde_json::json!({
        "type": "object",
        "properties": {
            "entries": {
                "type": "array",
                "items": {
                    "type": "object",
                    "properties": {
                        "term": { "type": "string" },
                        "definition": { "type": "string" }
                    },
                    "required": ["term", "definition"]
                }
            }
        },
        "required": ["entries"]
    })
}

pub fn character_prompt(scene_text: &str, existing_names: &[String]) -> Prompt {
    let existing = if existing_names.is_empty() {
        "(keine)".to_string()
    } else {
        existing_names.join(", ")
    };
    Prompt::new(format!(
        "Extrahiere alle Figuren aus folgendem Szenentext. \
         Bereits bekannte Figuren: {existing}. \
         Liefere pro Figur Name, Aliase, Eigenschaften (traits), Beziehungen zu anderen Figuren \
         und optional einen Handlungsbogen (arc). Antworte nur mit JSON.\n\n{scene_text}"
    ))
    .with_system(
        "Du bist ein Assistent für Autorinnen und Autoren. \
         Extrahiere nur Figuren, die im Text tatsächlich vorkommen.",
    )
}

pub fn glossary_prompt(scene_text: &str, existing_terms: &[String]) -> Prompt {
    let existing = if existing_terms.is_empty() {
        "(keine)".to_string()
    } else {
        existing_terms.join(", ")
    };
    Prompt::new(format!(
        "Extrahiere Eigennamen und Fachbegriffe aus folgendem Szenentext mit kurzer Erklärung. \
         Bereits bekannte Begriffe: {existing}. Antworte nur mit JSON.\n\n{scene_text}"
    ))
    .with_system(
        "Du bist ein Lektorats-Assistent. Nimm nur Begriffe auf, die im Text vorkommen \
         und für das Verständnis nötig sind.",
    )
}

pub async fn extract_characters(
    provider: &dyn LlmProvider,
    scene_text: &str,
    existing_names: &[String],
) -> Result<Vec<CharacterDraft>> {
    let prompt = character_prompt(scene_text, existing_names);
    let parsed: CharacterExtraction =
        complete_json_as(provider, Task::CharacterExtraction, &prompt, &character_schema())
            .await?;
    Ok(parsed.characters)
}

pub async fn extract_glossary(
    provider: &dyn LlmProvider,
    scene_text: &str,
    existing_terms: &[String],
) -> Result<Vec<GlossaryDraft>> {
    let prompt = glossary_prompt(scene_text, existing_terms);
    let parsed: GlossaryExtraction =
        complete_json_as(provider, Task::GlossaryExtraction, &prompt, &glossary_schema()).await?;
    Ok(parsed.entries)
}

fn find_character_fuzzy(work: &Work, name: &str) -> Option<usize> {
    let needle = name.to_lowercase();
    work.characters.iter().position(|c| {
        c.name.to_lowercase() == needle
            || c.aliases.iter().any(|a| a.to_lowercase() == needle)
    })
}

/// Wendet Figur-Entwürfe an. Liefert ein Protokoll der Änderungen.
pub fn apply_character_drafts(
    work: &mut Work,
    drafts: &[CharacterDraft],
    scene_ref: Option<SceneRef>,
) -> Vec<String> {
    let mut log = Vec::new();
    for draft in drafts {
        match find_character_fuzzy(work, &draft.name) {
            Some(idx) => {
                let c = &mut work.characters[idx];
                for alias in &draft.aliases {
                    if !c.aliases.iter().any(|a| a.eq_ignore_ascii_case(alias)) {
                        c.aliases.push(alias.clone());
                        log.push(format!("Alias „{alias}“ ergänzt bei „{}“", c.name));
                    }
                }
                for t in &draft.traits {
                    if !c.traits.iter().any(|x| x.eq_ignore_ascii_case(t)) {
                        c.traits.push(t.clone());
                        log.push(format!("Merkmal „{t}“ ergänzt bei „{}“", c.name));
                    }
                }
                if c.arc.is_none() {
                    c.arc = draft.arc.clone();
                }
                if c.first_appearance.is_none() {
                    c.first_appearance = scene_ref.clone();
                }
                log.push(format!("Figur „{}“ aktualisiert", c.name));
            }
            None => {
                let mut c = Character::new(&draft.name);
                c.aliases = draft.aliases.clone();
                c.traits = draft.traits.clone();
                c.arc = draft.arc.clone();
                c.first_appearance = scene_ref.clone();
                log.push(format!("Figur „{}“ neu angelegt", c.name));
                work.characters.push(c);
            }
        }
        // Relationen auflösen (Zielfigur anlegen, falls unbekannt).
        let Some(src_idx) = find_character_fuzzy(work, &draft.name) else {
            continue;
        };
        for rel in &draft.relations {
            let target_idx = match find_character_fuzzy(work, &rel.name) {
                Some(i) => i,
                None => {
                    let mut t = Character::new(&rel.name);
                    t.first_appearance = scene_ref.clone();
                    work.characters.push(t);
                    log.push(format!("Figur „{}“ (Relationsziel) neu angelegt", rel.name));
                    work.characters.len() - 1
                }
            };
            let src_id = work.characters[src_idx].id.clone();
            let target_id = work.characters[target_idx].id.clone();
            if src_id == target_id {
                continue;
            }
            let c = &mut work.characters[src_idx];
            if !c
                .relations
                .iter()
                .any(|r| r.target_id == target_id && r.kind == rel.kind)
            {
                c.relations.push(Relation {
                    target_id,
                    kind: rel.kind.clone(),
                    note: rel.note.clone(),
                });
                log.push(format!("Relation „{}“ → „{}“ ergänzt", draft.name, rel.name));
            }
        }
    }
    work.touch();
    log
}

/// Wendet Glossar-Entwürfe an; vorhandene Begriffe werden aktualisiert.
/// Liefert die Zahl der neu angelegten Einträge.
pub fn apply_glossary_drafts(
    work: &mut Work,
    drafts: &[GlossaryDraft],
    scene_ref: Option<SceneRef>,
) -> usize {
    let mut added = 0;
    for draft in drafts {
        let needle = draft.term.to_lowercase();
        match work
            .glossary
            .iter_mut()
            .find(|e| e.term.to_lowercase() == needle)
        {
            Some(entry) => {
                if entry.definition.is_empty() {
                    entry.definition = draft.definition.clone();
                }
                if let Some(r) = &scene_ref {
                    if !entry.occurrences.contains(r) {
                        entry.occurrences.push(r.clone());
                    }
                }
            }
            None => {
                work.glossary.push(GlossaryEntry {
                    term: draft.term.clone(),
                    definition: draft.definition.clone(),
                    occurrences: scene_ref.clone().into_iter().collect(),
                });
                added += 1;
            }
        }
    }
    work.touch();
    added
}

pub async fn extract_characters_via_router(
    router: &Router,
    scene_text: &str,
    existing_names: &[String],
) -> Result<Vec<CharacterDraft>> {
    let prompt = character_prompt(scene_text, existing_names);
    let parsed: CharacterExtraction = router
        .complete_json_as(
            Task::CharacterExtraction,
            &prompt,
            &character_schema(),
        )
        .await?;
    Ok(parsed.characters)
}

pub async fn extract_glossary_via_router(
    router: &Router,
    scene_text: &str,
    existing_terms: &[String],
) -> Result<Vec<GlossaryDraft>> {
    let prompt = glossary_prompt(scene_text, existing_terms);
    let parsed: GlossaryExtraction = router
        .complete_json_as(Task::GlossaryExtraction, &prompt, &glossary_schema())
        .await?;
    Ok(parsed.entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routing::mock::MockProvider;
    use crate::routing::{Router, RoutingConfig};
    use std::sync::Arc;

    const CHARACTER_JSON: &str = r#"{"characters":[
        {"name":"Ada","aliases":["Ada Lovelace"],"traits":["blaue Augen","analytisch"],
         "relations":[{"name":"Bob","kind":"Kollege","note":null}],"arc":"vom Zweifel zur Klarheit"},
        {"name":"Bob","traits":["rote Haare"],"relations":[],"arc":null}
    ]}"#;

    const GLOSSARY_JSON: &str =
        r#"{"entries":[{"term":"Aetherion","definition":"magisches Artefakt"}]}"#;

    fn router_with(response: &str) -> Router {
        Router::new(
            vec![Arc::new(MockProvider {
                name: "mock".into(),
                response: response.into(),
                fail: false,
            })],
            RoutingConfig::default(),
        )
    }

    #[tokio::test]
    async fn extracts_characters_via_router() {
        let router = router_with(CHARACTER_JSON);
        let drafts = extract_characters_via_router(&router, "Ada traf Bob.", &[])
            .await
            .unwrap();
        assert_eq!(drafts.len(), 2);
        assert_eq!(drafts[0].relations[0].kind, "Kollege");
    }

    #[tokio::test]
    async fn extracts_glossary_via_router() {
        let router = router_with(GLOSSARY_JSON);
        let drafts = extract_glossary_via_router(&router, "Das Aetherion glänzte.", &[])
            .await
            .unwrap();
        assert_eq!(drafts[0].term, "Aetherion");
    }

    #[test]
    fn apply_creates_and_merges() {
        let mut work = Work::new(autorenwerkstatt_core::WorkKind::Novel, "T");
        let scene_ref = SceneRef {
            chapter_id: "c1".into(),
            scene_id: "s1".into(),
        };
        let drafts = vec![
            CharacterDraft {
                name: "Ada".into(),
                aliases: vec![],
                traits: vec!["blaue Augen".into()],
                relations: vec![RelationDraft {
                    name: "Bob".into(),
                    kind: "Kollege".into(),
                    note: None,
                }],
                arc: None,
            },
            CharacterDraft {
                name: "ada".into(), // fuzzy-Merge auf vorhandenen Eintrag
                aliases: vec![" Gräfin".into()],
                traits: vec!["Blaue Augen".into()], // Duplikat (case-insensitive)
                relations: vec![],
                arc: Some("Bogen".into()),
            },
        ];
        let log = apply_character_drafts(&mut work, &drafts, Some(scene_ref.clone()));
        assert_eq!(work.characters.len(), 2); // Ada + Bob (Relationsziel)
        let ada = work
            .characters
            .iter()
            .find(|c| c.name == "Ada")
            .unwrap();
        assert_eq!(ada.traits, vec!["blaue Augen"]);
        assert_eq!(ada.aliases, vec![" Gräfin"]);
        assert_eq!(ada.arc.as_deref(), Some("Bogen"));
        assert_eq!(ada.first_appearance, Some(scene_ref.clone()));
        assert_eq!(ada.relations.len(), 1);
        assert!(log.iter().any(|l| l.contains("neu angelegt")));
    }

    #[test]
    fn apply_glossary_adds_and_updates() {
        let mut work = Work::new(autorenwerkstatt_core::WorkKind::Novel, "T");
        let scene_ref = SceneRef {
            chapter_id: "c1".into(),
            scene_id: "s1".into(),
        };
        let added = apply_glossary_drafts(
            &mut work,
            &[GlossaryDraft {
                term: "Aetherion".into(),
                definition: "Artefakt".into(),
            }],
            Some(scene_ref.clone()),
        );
        assert_eq!(added, 1);
        assert_eq!(work.glossary[0].occurrences, vec![scene_ref.clone()]);
        // Erneuter Durchlauf: kein Duplikat, occurrence nicht doppelt.
        let added2 = apply_glossary_drafts(
            &mut work,
            &[GlossaryDraft {
                term: "aetherion".into(),
                definition: "andere Erklärung".into(),
            }],
            Some(scene_ref.clone()),
        );
        assert_eq!(added2, 0);
        assert_eq!(work.glossary.len(), 1);
        assert_eq!(work.glossary[0].definition, "Artefakt");
        assert_eq!(work.glossary[0].occurrences.len(), 1);
    }
}
