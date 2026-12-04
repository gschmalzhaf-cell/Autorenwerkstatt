//! Automatische (lokale, KI-freie) Erkennung von Figuren, Glossar-Begriffen
//! und Timeline-Ereignissen aus dem gesamten Werk.
//! Bestehende manuelle Einträge werden niemals überschrieben.

use autorenwerkstatt_core::{Character, GlossaryEntry, SceneRef, TimelineEvent, Work};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedCharacter {
    pub name: String,
    pub mentions: usize,
    pub first_appearance: SceneRef,
    pub scenes: Vec<SceneRef>,
    pub sample_context: String,
    pub already_exists: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedGlossaryTerm {
    pub term: String,
    pub suggested_definition: String,
    pub count: usize,
    pub occurrences: Vec<SceneRef>,
    pub already_exists: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedTimelineEvent {
    pub title: String,
    pub time_marker: String,
    pub description: String,
    pub scene_ref: SceneRef,
    pub already_exists: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoWorldReport {
    pub characters: Vec<DetectedCharacter>,
    pub glossary: Vec<DetectedGlossaryTerm>,
    pub timeline: Vec<DetectedTimelineEvent>,
}

const SPEECH_VERBS: &[&str] = &[
    "sagte", "fragte", "antwortete", "rief", "flüsterte", "murmelte", "erwiderte",
    "schrie", "meinte", "erklärte", "dachte", "blickte", "lächelte", "nickte",
    "seufzte", "lachte", "entgegnete", "brummte", "hauchte", "zischte", "knurrte",
    "stammelte", "schlug", "ging", "stand", "saß", "sah", "nahm", "griff", "hielt",
    "trat", "drehte", "wandte", "hob", "senkte", "schüttelte", "öffnete", "schloss",
];

const TITLES: &[&str] = &[
    "Herr", "Frau", "Fräulein", "Dr.", "Prof.", "Doktor", "Professor",
    "Kommissar", "Kommissarin", "Inspektor", "Hauptmann", "General", "Leutnant",
    "Meister", "Meisterin", "König", "Königin", "Prinz", "Prinzessin",
    "Graf", "Gräfin", "Baron", "Baronin", "Herzog", "Ritter", "Pater", "Bruder", "Schwester",
    "Onkel", "Tante", "Kapitän", "Richter", "Bürgermeister",
];

const STOPWORDS: &[&str] = &[
    "der", "die", "das", "den", "dem", "des", "ein", "eine", "einen", "einem", "einer", "eines",
    "ich", "du", "er", "sie", "es", "wir", "ihr", "man", "sich", "mich", "dich", "uns", "euch",
    "mein", "dein", "sein", "unser", "euer", "dieser", "diese", "dieses", "jener", "jede", "jeder",
    "und", "oder", "aber", "doch", "denn", "weil", "dass", "obwohl", "wenn", "als", "wie", "wo",
    "was", "wer", "warum", "wann", "nicht", "kein", "keine", "keinen", "noch", "schon", "nur",
    "auch", "hier", "dort", "dann", "jetzt", "heute", "gestern", "morgen", "immer", "nie", "oft",
    "sehr", "mehr", "viel", "alle", "alles", "etwas", "nichts", "ganz", "gut", "neu", "alt",
    "nach", "vor", "mit", "bei", "von", "aus", "auf", "über", "unter", "durch", "für", "gegen",
    "ohne", "um", "bis", "seit", "während", "wegen", "trotz", "zwischen", "neben", "hinter",
    "tag", "tage", "nacht", "nächte", "morgen", "abend", "mittag", "vormittag", "nachmittag",
    "stunde", "stunden", "minute", "minuten", "sekunde", "woche", "monat", "jahr", "jahre", "zeit",
    "montag", "dienstag", "mittwoch", "donnerstag", "freitag", "samstag", "sonntag",
    "januar", "februar", "märz", "april", "mai", "juni", "juli", "august", "september",
    "oktober", "november", "dezember", "frühling", "sommer", "herbst", "winter",
    "mann", "frau", "kind", "leute", "menschen", "person", "stimme", "hand", "hände", "auge",
    "augen", "kopf", "gesicht", "herz", "blick", "wort", "worte", "satz", "frage", "antwort",
    "tür", "fenster", "raum", "zimmer", "haus", "straße", "stadt", "dorf", "weg", "platz",
    "tisch", "stuhl", "bett", "boden", "wand", "decke", "licht", "schatten", "luft", "wasser",
    "feuer", "wind", "regen", "schnee", "sonne", "mond", "himmel", "erde", "wald", "berg", "meer",
    "buch", "brief", "papier", "geld", "auto", "zug", "schiff", "glas", "tasse", "kaffee",
    "kapitel", "szene", "akt", "teil", "ende", "anfang", "seite", "bild", "musik", "ton",
    "gott", "herr", "leben", "tod", "angst", "hoffnung", "liebe", "wut", "freude", "schmerz",
    "ruhe", "stille", "lärm", "arbeit", "schule", "welt", "land", "staat", "krieg", "frieden",
    "wahrheit", "lüge", "geheimnis", "plan", "idee", "grund", "sache", "ding", "dinge", "art",
    "weise", "fall", "ziel", "weg", "ort", "stelle", "moment", "augenblick", "mal", "stück",
    "ja", "nein", "hallo", "danke", "bitte", "los", "weg", "halt", "stopp", "ach", "oh", "nun",
    "also", "eben", "wohl", "vielleicht", "natürlich", "eigentlich", "plötzlich", "langsam",
    "schnell", "leise", "laut", "tief", "hoch", "weit", "nah", "kurz", "lang", "groß", "klein",
];

fn is_stopword(w: &str) -> bool {
    let lower = w.to_lowercase();
    STOPWORDS.contains(&lower.as_str())
}

fn is_capitalized_name(token: &str) -> bool {
    let mut chars = token.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_uppercase() {
        return false;
    }
    let rest: String = chars.collect();
    !rest.is_empty()
        && rest.chars().count() >= 2
        && rest.chars().all(|c| c.is_lowercase() || c == '-')
        && !is_stopword(token)
}

fn clean_token(raw: &str) -> &str {
    raw.trim_matches(|c: char| !c.is_alphabetic() && c != '-' && c != '.')
}

/// Erkennt Figuren automatisch über Sprecherzeilen (Bühne), Redebegleitsätze,
/// Anreden/Titel und wiederkehrende Eigennamen.
pub fn detect_characters(work: &Work) -> Vec<DetectedCharacter> {
    let existing_names: HashSet<String> = work
        .characters
        .iter()
        .flat_map(|c| {
            std::iter::once(c.name.to_lowercase())
                .chain(c.aliases.iter().map(|a| a.to_lowercase()))
        })
        .collect();

    struct Acc {
        display: String,
        score: usize,
        mentions: usize,
        first: SceneRef,
        scenes: Vec<SceneRef>,
        sample: String,
    }

    let mut map: HashMap<String, Acc> = HashMap::new();

    let mut register = |name: &str, weight: usize, sref: &SceneRef, context: &str| {
        let trimmed = name.trim();
        if trimmed.len() < 3 || is_stopword(trimmed) {
            return;
        }
        let key = trimmed.to_lowercase();
        let entry = map.entry(key).or_insert_with(|| Acc {
            display: trimmed.to_string(),
            score: 0,
            mentions: 0,
            first: sref.clone(),
            scenes: Vec::new(),
            sample: context.chars().take(120).collect(),
        });
        entry.score += weight;
        entry.mentions += 1;
        if !entry.scenes.contains(sref) {
            entry.scenes.push(sref.clone());
        }
    };

    for (chapter, scene) in work.iter_scenes() {
        let sref = SceneRef {
            chapter_id: chapter.id.clone(),
            scene_id: scene.id.clone(),
        };

        // 1. Bühnen-Sprecherzeilen: "CLARA:" oder "Clara:" am Zeilenanfang
        for line in scene.text.lines() {
            let trimmed = line.trim();
            if let Some(speaker) = trimmed.strip_suffix(':') {
                let sp = speaker.trim();
                if !sp.is_empty()
                    && sp.len() <= 28
                    && sp.split_whitespace().count() <= 2
                    && sp.chars().all(|c| c.is_alphabetic() || c.is_whitespace() || c == '-')
                    && !is_stopword(sp)
                {
                    let norm = normalize_caps_name(sp);
                    register(&norm, 5, &sref, trimmed);
                }
            }
        }

        // 2. Satzweise Analyse: Titel + Name, Redebegleitverb + Name / Name + Verb, Mid-Sentence Eigennamen
        for sentence in split_sentences_simple(&scene.text) {
            let words: Vec<&str> = sentence.split_whitespace().collect();
            for i in 0..words.len() {
                let raw = words[i];
                let tok = clean_token(raw);
                if tok.is_empty() {
                    continue;
                }

                // Titel + Nachname (z. B. "Kommissar Weber", "Dr. Falk")
                if TITLES.contains(&tok) {
                    if let Some(next_raw) = words.get(i + 1) {
                        let next = clean_token(next_raw).trim_end_matches('.');
                        if is_capitalized_name(next) {
                            let full = format!("{tok} {next}");
                            register(&full, 5, &sref, sentence);
                            continue;
                        }
                    }
                }

                let pure = tok.trim_end_matches('.');
                if !is_capitalized_name(pure) {
                    continue;
                }

                let prev_lower = i
                    .checked_sub(1)
                    .and_then(|p| words.get(p))
                    .map(|w| clean_token(w).to_lowercase())
                    .unwrap_or_default();
                let next_lower = words
                    .get(i + 1)
                    .map(|w| clean_token(w).to_lowercase())
                    .unwrap_or_default();

                // Redebegleitverb direkt davor oder danach (sehr starkes Figuren-Signal)
                if SPEECH_VERBS.contains(&prev_lower.as_str())
                    || SPEECH_VERBS.contains(&next_lower.as_str())
                {
                    register(pure, 4, &sref, sentence);
                } else if i > 0 && !words[i - 1].ends_with(['.', '!', '?', ':', '„', '"']) {
                    // Mitten im Satz großgeschrieben (schwächeres Signal, nur bei Wiederholung)
                    if !prev_lower.is_empty()
                        && !["der", "die", "das", "den", "dem", "des", "ein", "eine", "einen", "einem", "einer"]
                            .contains(&prev_lower.as_str())
                    {
                        register(pure, 1, &sref, sentence);
                    }
                }
            }
        }
    }

    let mut out: Vec<DetectedCharacter> = map
        .into_values()
        .filter(|acc| acc.score >= 4 || acc.mentions >= 3)
        .map(|acc| DetectedCharacter {
            already_exists: existing_names.contains(&acc.display.to_lowercase()),
            name: acc.display,
            mentions: acc.mentions,
            first_appearance: acc.first,
            scenes: acc.scenes,
            sample_context: acc.sample,
        })
        .collect();
    out.sort_by(|a, b| b.mentions.cmp(&a.mentions).then(a.name.cmp(&b.name)));
    out
}

fn normalize_caps_name(s: &str) -> String {
    if s.chars().all(|c| !c.is_lowercase()) {
        s.split_whitespace()
            .map(|part| {
                let mut ch = part.chars();
                match ch.next() {
                    Some(first) => format!("{}{}", first.to_uppercase(), ch.as_str().to_lowercase()),
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    } else {
        s.to_string()
    }
}

/// Übernimmt erkannte Figuren ins Werk, ohne manuelle Profile zu überschreiben.
/// Ergänzt außerdem fehlende `present_characters`-Einträge in den erkannten Szenen.
pub fn apply_detected_characters(work: &mut Work, detected: &[DetectedCharacter]) -> (usize, usize) {
    let mut added = 0usize;
    let mut updated_scenes = 0usize;
    for d in detected {
        let lower = d.name.to_lowercase();
        let char_id = if let Some(existing) = work
            .characters
            .iter_mut()
            .find(|c| c.name.to_lowercase() == lower || c.aliases.iter().any(|a| a.to_lowercase() == lower))
        {
            if existing.first_appearance.is_none() {
                existing.first_appearance = Some(d.first_appearance.clone());
            }
            existing.id.clone()
        } else {
            let mut c = Character::new(&d.name);
            c.first_appearance = Some(d.first_appearance.clone());
            let id = c.id.clone();
            work.characters.push(c);
            added += 1;
            id
        };
        for sref in &d.scenes {
            if let Some(sc) = work.find_scene_mut(&sref.scene_id) {
                if !sc.present_characters.contains(&char_id) {
                    sc.present_characters.push(char_id.clone());
                    updated_scenes += 1;
                }
            }
        }
    }
    (added, updated_scenes)
}

/// Erkennt automatisch Fach-, Welt- und Sonderbegriffe für das Glossar.
pub fn detect_glossary(work: &Work) -> Vec<DetectedGlossaryTerm> {
    let char_names: HashSet<String> = work
        .characters
        .iter()
        .flat_map(|c| {
            std::iter::once(c.name.to_lowercase())
                .chain(c.aliases.iter().map(|a| a.to_lowercase()))
        })
        .chain(detect_characters(work).into_iter().map(|d| d.name.to_lowercase()))
        .collect();

    let existing_terms: HashSet<String> = work
        .glossary
        .iter()
        .map(|g| g.term.to_lowercase())
        .collect();

    struct Acc {
        term: String,
        count: usize,
        occurrences: Vec<SceneRef>,
        definition: String,
        explicit: bool,
    }

    let mut map: HashMap<String, Acc> = HashMap::new();

    for (chapter, scene) in work.iter_scenes() {
        let sref = SceneRef {
            chapter_id: chapter.id.clone(),
            scene_id: scene.id.clone(),
        };

        for sentence in split_sentences_simple(&scene.text) {
            // 1. Kursiv hervorgehobene Begriffe (*Begriff*)
            let mut rest = sentence;
            while let Some(s) = rest.find('*') {
                let after = &rest[s + 1..];
                if after.starts_with('*') {
                    rest = &after[1..];
                    continue;
                }
                let Some(e) = after.find('*') else {
                    break;
                };
                let candidate = after[..e].trim();
                rest = &after[e + 1..];
                if candidate.len() >= 4
                    && candidate.split_whitespace().count() <= 3
                    && !is_stopword(candidate)
                    && !char_names.contains(&candidate.to_lowercase())
                {
                    let key = candidate.to_lowercase();
                    let entry = map.entry(key).or_insert_with(|| Acc {
                        term: candidate.to_string(),
                        count: 0,
                        occurrences: Vec::new(),
                        definition: sentence.trim().chars().take(160).collect(),
                        explicit: true,
                    });
                    entry.count += 1;
                    entry.explicit = true;
                    if !entry.occurrences.contains(&sref) {
                        entry.occurrences.push(sref.clone());
                    }
                }
            }

            // 2. Lange zusammengesetzte / markante großgeschriebene Begriffe (z. B. "Ätherkompass", "Nebelwache")
            for word in sentence.split_whitespace() {
                let tok = clean_token(word).trim_end_matches('.');
                if tok.chars().count() >= 9
                    && tok.chars().next().map(|c| c.is_uppercase()).unwrap_or(false)
                    && tok.chars().skip(1).all(|c| c.is_lowercase() || c == '-')
                    && !is_stopword(tok)
                    && !char_names.contains(&tok.to_lowercase())
                {
                    let key = tok.to_lowercase();
                    let entry = map.entry(key).or_insert_with(|| Acc {
                        term: tok.to_string(),
                        count: 0,
                        occurrences: Vec::new(),
                        definition: sentence.trim().chars().take(160).collect(),
                        explicit: false,
                    });
                    entry.count += 1;
                    if !entry.occurrences.contains(&sref) {
                        entry.occurrences.push(sref.clone());
                    }
                }
            }
        }
    }

    let mut out: Vec<DetectedGlossaryTerm> = map
        .into_values()
        .filter(|acc| acc.explicit || acc.count >= 2)
        .map(|acc| DetectedGlossaryTerm {
            already_exists: existing_terms.contains(&acc.term.to_lowercase()),
            term: acc.term,
            suggested_definition: acc.definition,
            count: acc.count,
            occurrences: acc.occurrences,
        })
        .collect();
    out.sort_by(|a, b| b.count.cmp(&a.count).then(a.term.cmp(&b.term)));
    out.truncate(60);
    out
}

/// Übernimmt erkannte Glossarbegriffe ins Werk, ohne manuelle Definitionen zu überschreiben.
pub fn apply_detected_glossary(work: &mut Work, detected: &[DetectedGlossaryTerm]) -> usize {
    let mut added = 0usize;
    for d in detected {
        let key = d.term.to_lowercase();
        if let Some(existing) = work
            .glossary
            .iter_mut()
            .find(|g| g.term.to_lowercase() == key)
        {
            for occ in &d.occurrences {
                if !existing.occurrences.contains(occ) {
                    existing.occurrences.push(occ.clone());
                }
            }
        } else {
            work.glossary.push(GlossaryEntry {
                term: d.term.clone(),
                definition: d.suggested_definition.clone(),
                occurrences: d.occurrences.clone(),
            });
            added += 1;
        }
    }
    added
}

const TIME_PHRASES: &[&str] = &[
    "am nächsten morgen", "am nächsten tag", "am folgenden tag", "am folgenden abend",
    "am selben abend", "am abend", "am morgen", "am mittag", "am nachmittag", "in der nacht",
    "im morgengrauen", "bei sonnenaufgang", "bei sonnenuntergang", "gegen mitternacht",
    "einen tag später", "zwei tage später", "drei tage später", "eine woche später",
    "stunden später", "tage später", "wochen später", "monate später", "jahre später",
    "am montag", "am dienstag", "am mittwoch", "am donnerstag", "am freitag", "am samstag", "am sonntag",
];

fn extract_time_marker_from_text(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    // 1. Explizites "Tag N"
    if let Some(pos) = lower.find("tag ") {
        let rest = &text[pos..];
        let num: String = rest
            .chars()
            .skip(4)
            .take_while(|c| c.is_ascii_digit())
            .collect();
        if !num.is_empty() {
            return Some(format!("Tag {num}"));
        }
    }
    // 2. Bekannte deutsche Zeitphrasen
    for phrase in TIME_PHRASES {
        if let Some(pos) = lower.find(phrase) {
            let end = pos + phrase.len();
            if text.is_char_boundary(pos) && text.is_char_boundary(end) {
                return Some(text[pos..end].trim().to_string());
            }
        }
    }
    // 3. Jahreszahl (1700..2199)
    for tok in text.split_whitespace() {
        let clean = tok.trim_matches(|c: char| !c.is_ascii_digit());
        if clean.len() == 4 {
            if let Ok(year) = clean.parse::<u32>() {
                if (1700..=2199).contains(&year) {
                    return Some(format!("Jahr {year}"));
                }
            }
        }
    }
    None
}

/// Erstellt automatisch Timeline-Vorschläge aus Szenen-Zeitmarkern und erkannten Zeitangaben im Text.
pub fn detect_timeline(work: &Work) -> Vec<DetectedTimelineEvent> {
    let existing_scene_ids: HashSet<String> = work
        .timeline
        .iter()
        .flat_map(|e| e.scene_refs.iter().map(|r| r.scene_id.clone()))
        .collect();

    let mut out = Vec::new();
    for (chapter, scene) in work.iter_scenes() {
        let marker = scene
            .time_marker
            .clone()
            .filter(|m| !m.trim().is_empty())
            .or_else(|| extract_time_marker_from_text(&scene.text));

        let Some(time_marker) = marker else {
            continue;
        };

        let description = if !scene.summary.trim().is_empty() {
            scene.summary.clone()
        } else {
            split_sentences_simple(&scene.text)
                .into_iter()
                .next()
                .unwrap_or("")
                .chars()
                .take(160)
                .collect()
        };

        let title = if scene.title.trim().is_empty() {
            format!("Kapitel {}", chapter.number)
        } else {
            scene.title.clone()
        };

        out.push(DetectedTimelineEvent {
            already_exists: existing_scene_ids.contains(&scene.id),
            title,
            time_marker,
            description,
            scene_ref: SceneRef {
                chapter_id: chapter.id.clone(),
                scene_id: scene.id.clone(),
            },
        });
    }
    out
}

/// Übernimmt erkannte Timeline-Ereignisse ins Werk (ohne manuelle Einträge zu überschreiben)
/// und ergänzt fehlende `scene.time_marker`.
pub fn apply_detected_timeline(work: &mut Work, detected: &[DetectedTimelineEvent]) -> usize {
    let mut added = 0usize;
    for d in detected {
        let exists = work.timeline.iter().any(|e| {
            e.scene_refs.iter().any(|r| r.scene_id == d.scene_ref.scene_id)
                || (e.title.to_lowercase() == d.title.to_lowercase()
                    && e.time_marker.to_lowercase() == d.time_marker.to_lowercase())
        });
        if !exists {
            let mut ev = TimelineEvent::new(&d.title, &d.time_marker);
            ev.description = if d.description.is_empty() {
                None
            } else {
                Some(d.description.clone())
            };
            ev.scene_refs.push(d.scene_ref.clone());
            work.timeline.push(ev);
            added += 1;
        }
        if let Some(sc) = work.find_scene_mut(&d.scene_ref.scene_id) {
            if sc.time_marker.as_deref().unwrap_or("").trim().is_empty() {
                sc.time_marker = Some(d.time_marker.clone());
            }
        }
    }
    added
}

/// Führt alle drei automatischen Erkennungen (Figuren, Glossar, Timeline) gebündelt aus.
pub fn detect_world_all(work: &Work) -> AutoWorldReport {
    AutoWorldReport {
        characters: detect_characters(work),
        glossary: detect_glossary(work),
        timeline: detect_timeline(work),
    }
}

fn split_sentences_simple(text: &str) -> Vec<&str> {
    text.split(['.', '!', '?', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use autorenwerkstatt_core::{Chapter, Part, Scene, WorkKind};

    fn sample_work() -> Work {
        let mut w = Work::new(WorkKind::Novel, "Nebelstadt");
        let mut s1 = Scene::new("Am Hafen");
        s1.text = "Am nächsten Morgen betrat Kommissar Weber den Pier. \
                   „Hast du den *Ätherkompass* gesehen?“, fragte Clara leise. \
                   Der Ätherkompass leuchtete schwach. Clara nickte und sah zu Kommissar Weber."
            .into();
        let mut s2 = Scene::new("Im Archiv");
        s2.text = "Drei Tage später fand Clara eine weitere Spur zum Ätherkompass.".into();
        let mut ch = Chapter::new("Ankunft", 1);
        ch.scenes.push(s1);
        ch.scenes.push(s2);
        let mut p = Part::new("Teil 1", 1);
        p.chapters.push(ch);
        w.parts.push(p);
        w
    }

    #[test]
    fn detects_characters_glossary_and_timeline_without_ai() {
        let mut w = sample_work();
        let report = detect_world_all(&w);
        assert!(report.characters.iter().any(|c| c.name == "Clara"));
        assert!(report.characters.iter().any(|c| c.name == "Kommissar Weber"));
        assert!(report.glossary.iter().any(|g| g.term == "Ätherkompass"));
        assert_eq!(report.timeline.len(), 2);
        assert!(report.timeline[0].time_marker.to_lowercase().contains("morgen"));

        let (c_added, _) = apply_detected_characters(&mut w, &report.characters);
        let g_added = apply_detected_glossary(&mut w, &report.glossary);
        let t_added = apply_detected_timeline(&mut w, &report.timeline);
        assert!(c_added >= 2);
        assert!(g_added >= 1);
        assert_eq!(t_added, 2);
        // Zweiter Durchlauf darf nichts doppelt anlegen:
        assert_eq!(apply_detected_timeline(&mut w, &report.timeline), 0);
    }
}
