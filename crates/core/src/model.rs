use serde::{Deserialize, Serialize};

pub type Id = String;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkKind {
    Novel,
    Stage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Draft,
    Revised,
    Done,
}

impl Status {
    pub fn as_str(&self) -> &'static str {
        match self {
            Status::Draft => "draft",
            Status::Revised => "revised",
            Status::Done => "done",
        }
    }
}

/// Reference to a scene inside a work, stable across renames.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SceneRef {
    pub chapter_id: Id,
    pub scene_id: Id,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Work {
    pub id: Id,
    pub kind: WorkKind,
    pub title: String,
    pub parts: Vec<Part>,
    pub characters: Vec<Character>,
    pub glossary: Vec<GlossaryEntry>,
    pub timeline: Vec<TimelineEvent>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Part {
    pub id: Id,
    pub title: String,
    pub order: u32,
    pub chapters: Vec<Chapter>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Chapter {
    pub id: Id,
    pub title: String,
    pub number: u32,
    pub word_target: Option<u64>,
    pub status: Status,
    pub scenes: Vec<Scene>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Scene {
    pub id: Id,
    pub title: String,
    pub summary: String,
    pub status: Status,
    pub pov: Option<Id>,
    pub time_marker: Option<String>,
    pub present_characters: Vec<Id>,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Character {
    pub id: Id,
    pub name: String,
    pub aliases: Vec<String>,
    pub traits: Vec<String>,
    pub relations: Vec<Relation>,
    pub first_appearance: Option<SceneRef>,
    pub arc: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Relation {
    pub target_id: Id,
    pub kind: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlossaryEntry {
    pub term: String,
    pub definition: String,
    pub occurrences: Vec<SceneRef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineEvent {
    pub id: Id,
    pub title: String,
    pub time_marker: String,
    pub description: Option<String>,
    pub scene_refs: Vec<SceneRef>,
}

impl Work {
    pub fn new(kind: WorkKind, title: impl Into<String>) -> Self {
        let now = now_iso();
        Work {
            id: uuid::Uuid::new_v4().to_string(),
            kind,
            title: title.into(),
            parts: Vec::new(),
            characters: Vec::new(),
            glossary: Vec::new(),
            timeline: Vec::new(),
            created_at: now.clone(),
            updated_at: now,
        }
    }

    pub fn touch(&mut self) {
        self.updated_at = now_iso();
    }

    pub fn iter_scenes(&self) -> impl Iterator<Item = (&Chapter, &Scene)> {
        self.parts
            .iter()
            .flat_map(|p| p.chapters.iter().flat_map(|c| c.scenes.iter().map(move |s| (c, s))))
    }

    pub fn scene_count(&self) -> usize {
        self.iter_scenes().count()
    }

    pub fn word_count(&self) -> u64 {
        self.iter_scenes().map(|(_, s)| s.word_count()).sum()
    }

    pub fn find_scene(&self, scene_id: &str) -> Option<(&Chapter, &Scene)> {
        self.iter_scenes().find(|(_, s)| s.id == scene_id)
    }

    pub fn find_scene_mut(&mut self, scene_id: &str) -> Option<&mut Scene> {
        self.parts.iter_mut().find_map(|p| {
            p.chapters
                .iter_mut()
                .find_map(|c| c.scenes.iter_mut().find(|s| s.id == scene_id))
        })
    }

    pub fn find_character(&self, id: &str) -> Option<&Character> {
        self.characters.iter().find(|c| c.id == id)
    }

    pub fn find_character_mut(&mut self, id: &str) -> Option<&mut Character> {
        self.characters.iter_mut().find(|c| c.id == id)
    }

    pub fn find_part_mut(&mut self, id: &str) -> Option<&mut Part> {
        self.parts.iter_mut().find(|p| p.id == id)
    }

    pub fn find_chapter_mut(&mut self, id: &str) -> Option<&mut Chapter> {
        self.parts
            .iter_mut()
            .find_map(|p| p.chapters.iter_mut().find(|c| c.id == id))
    }

    /// Nummeriert alle Teile (order) und Kapitel (number) fortlaufend ab 1.
    pub fn renumber(&mut self) {
        let mut ch_num = 1u32;
        for (p_idx, part) in self.parts.iter_mut().enumerate() {
            part.order = (p_idx + 1) as u32;
            for ch in &mut part.chapters {
                ch.number = ch_num;
                ch_num += 1;
            }
        }
    }

    /// Resolve a SceneRef to the scene, if it still exists.
    pub fn resolve_ref(&self, r: &SceneRef) -> Option<(&Chapter, &Scene)> {
        self.iter_scenes()
            .find(|(c, s)| c.id == r.chapter_id && s.id == r.scene_id)
    }
}

impl Part {
    pub fn new(title: impl Into<String>, order: u32) -> Self {
        Part {
            id: uuid::Uuid::new_v4().to_string(),
            title: title.into(),
            order,
            chapters: Vec::new(),
        }
    }
}

impl Chapter {
    pub fn new(title: impl Into<String>, number: u32) -> Self {
        Chapter {
            id: uuid::Uuid::new_v4().to_string(),
            title: title.into(),
            number,
            word_target: None,
            status: Status::Draft,
            scenes: Vec::new(),
        }
    }

    pub fn word_count(&self) -> u64 {
        self.scenes.iter().map(|s| s.word_count()).sum()
    }
}

impl Scene {
    pub fn new(title: impl Into<String>) -> Self {
        Scene {
            id: uuid::Uuid::new_v4().to_string(),
            title: title.into(),
            summary: String::new(),
            status: Status::Draft,
            pov: None,
            time_marker: None,
            present_characters: Vec::new(),
            text: String::new(),
        }
    }

    pub fn word_count(&self) -> u64 {
        self.text.split_whitespace().count() as u64
    }
}

impl Character {
    pub fn new(name: impl Into<String>) -> Self {
        Character {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.into(),
            aliases: Vec::new(),
            traits: Vec::new(),
            relations: Vec::new(),
            first_appearance: None,
            arc: None,
        }
    }
}

impl TimelineEvent {
    pub fn new(title: impl Into<String>, time_marker: impl Into<String>) -> Self {
        TimelineEvent {
            id: uuid::Uuid::new_v4().to_string(),
            title: title.into(),
            time_marker: time_marker.into(),
            description: None,
            scene_refs: Vec::new(),
        }
    }
}

pub fn now_iso() -> String {
    // Seconds-precision UTC timestamp without pulling in chrono/time.
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("{secs}")
}
