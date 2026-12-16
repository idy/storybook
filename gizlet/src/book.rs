//! Shared portable book format. Keep all disk identifiers in the story;
//! a reader position never depends on the chapter's index in a particular build.
use serde::de::DeserializeOwned;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

pub type Localized = BTreeMap<String, String>;
pub type Flags = BTreeSet<String>;

pub fn tr<'a>(text: &'a Localized, language: &str) -> &'a str {
    text.get(language)
        .or_else(|| text.get("en"))
        .or_else(|| text.values().next())
        .map(String::as_str)
        .unwrap_or("")
}

#[derive(Deserialize, Debug)]
pub struct Book {
    pub version: u32,
    pub id: String,
    pub title: Localized,
    pub author: Localized,
    pub languages: Vec<String>,
    pub cover: String,
    pub poster: String,
    pub chapters: Vec<Chapter>,
    pub art: String,
    #[serde(default)]
    pub speakers: BTreeMap<String, Localized>,
    #[serde(default)]
    pub sounds: BTreeMap<String, String>,
    #[serde(rename = "routes")]
    routes_file: Option<String>,
    #[serde(skip)]
    pub routes: Routes,
    #[serde(skip)]
    pub scenes: Vec<Scene>,
    #[serde(skip)]
    pub main_len: usize,
    #[serde(skip)]
    pub index: BTreeMap<String, usize>,
}

#[derive(Deserialize, Debug)]
pub struct Chapter {
    pub id: String,
    pub file: String,
    pub title: Localized,
    #[serde(default)]
    pub place: Localized,
    #[serde(default)]
    pub bg: String,
    #[serde(skip)]
    pub start: usize,
    #[serde(skip)]
    pub end: usize,
}

#[derive(Deserialize)]
struct ChapterFile {
    id: String,
    scenes: Vec<Scene>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Scene {
    pub id: String,
    pub passage: u32,
    pub bg: String,
    #[serde(default)]
    pub cast: Vec<Role>,
    #[serde(default)]
    pub focus: String,
    #[serde(default)]
    pub speaker: String,
    #[serde(default)]
    pub effect: String,
    #[serde(default)]
    pub prop: String,
    #[serde(default)]
    pub transition: Transition,
    #[serde(default)]
    pub sfx: Vec<Sfx>,
    pub text: Localized,
    pub voice: BTreeMap<String, Voice>,
    #[serde(skip)]
    pub chapter: usize,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Role {
    pub id: String,
    pub side: String,
    #[serde(default)]
    pub action: String,
    #[serde(default)]
    pub mood: String,
    #[serde(default)]
    pub at_ms: u32,
    #[serde(default)]
    pub duration_ms: u32,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Transition {
    #[serde(rename = "type")]
    pub kind: String,
    pub ms: u32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Sfx {
    pub id: String,
    pub at_ms: u32,
    pub volume: f32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Voice {
    pub file: String,
    pub start_ms: u32,
    pub end_ms: u32,
    /// [first code point, exclusive end, relative onset, relative end].
    #[serde(default)]
    pub words: Vec<[u32; 4]>,
}

impl Voice {
    pub fn duration(&self) -> u32 {
        self.end_ms - self.start_ms
    }
    pub fn highlight(&self, t: u32) -> Option<std::ops::Range<usize>> {
        let mark = self.words.get(self.words.partition_point(|w| w[3] <= t))?;
        (mark[2] <= t).then_some(mark[0] as usize..mark[1] as usize)
    }
}

#[derive(Deserialize, Debug, Default)]
pub struct Routes {
    #[serde(default)]
    pub default_end: String,
    #[serde(default)]
    pub endings: Vec<Ending>,
    #[serde(default)]
    pub choices: Vec<Choice>,
}

#[derive(Deserialize, Debug)]
pub struct Ending {
    pub id: String,
    pub title: Localized,
    pub bg: String,
    #[serde(default)]
    pub file: String,
    #[serde(skip)]
    pub start: usize,
    #[serde(skip)]
    pub last: usize,
}

#[derive(Deserialize, Debug)]
pub struct Choice {
    pub after: String,
    pub prompt: Localized,
    #[serde(default)]
    pub prop: String,
    pub options: Vec<Decision>,
}

#[derive(Deserialize, Debug)]
pub struct Decision {
    pub label: Localized,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default)]
    pub set: Vec<String>,
    #[serde(default)]
    pub to: String,
    #[serde(default)]
    pub end: String,
}

impl Choice {
    pub fn available<'a>(&'a self, flags: &Flags) -> Vec<&'a Decision> {
        self.options
            .iter()
            .filter(|opt| opt.requires.iter().all(|flag| flags.contains(flag)))
            .collect()
    }
}

pub fn asset(root: &Path, name: &str) -> Result<PathBuf, String> {
    let name = Path::new(name);
    if name.as_os_str().is_empty()
        || name
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err(format!("Expected book-relative file: {}", name.display()));
    }
    Ok(root.join(name))
}

pub fn read<T: DeserializeOwned>(root: &Path, name: &str) -> Result<T, String> {
    let path = asset(root, name)?;
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

pub struct ShelfEntry {
    pub title: Localized,
    pub root: PathBuf,
}

pub fn shelf(root: &Path) -> Vec<ShelfEntry> {
    let mut books = Vec::new();
    if let Some(dir) = root.parent().and_then(|p| std::fs::read_dir(p).ok()) {
        for entry in dir.flatten() {
            let path = entry.path();
            if path.join("book.json").is_file() {
                if let Ok(summary) = read::<Book>(&path, "book.json") {
                    books.push(ShelfEntry {
                        title: summary.title,
                        root: path,
                    });
                }
            }
        }
    }
    books.sort_by(|a, b| a.root.cmp(&b.root));
    books
}

impl Book {
    pub fn load(root: &Path) -> Result<Self, String> {
        let mut b: Self = read(root, "book.json")?;
        if b.version != 1
            || b.id.is_empty()
            || !b
                .id
                .chars()
                .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
        {
            return Err(format!("Unsupported book {} v{}", b.id, b.version));
        }
        if b.chapters.is_empty() || b.languages.is_empty() {
            return Err("Book has no chapters or languages".to_string());
        }
        for (i, ch) in b.chapters.iter_mut().enumerate() {
            let mut chapter: ChapterFile = read(root, &ch.file)?;
            if chapter.id != ch.id || chapter.scenes.is_empty() {
                return Err(format!("Wrong id or empty chapter: {}", ch.file));
            }
            ch.start = b.scenes.len();
            for scene in &mut chapter.scenes {
                scene.chapter = i;
            }
            b.scenes.append(&mut chapter.scenes);
            ch.end = b.scenes.len();
        }
        b.main_len = b.scenes.len();
        if let Some(path) = b.routes_file.as_deref().filter(|p| !p.is_empty()) {
            b.routes = read(root, path)?;
        }
        let mut ids = BTreeSet::new();
        for (i, ending) in b.routes.endings.iter_mut().enumerate() {
            if !ids.insert(ending.id.clone()) {
                return Err(format!("Duplicate ending {}", ending.id));
            }
            if ending.file.is_empty() {
                if ending.id != b.routes.default_end {
                    return Err(format!("Missing file: {}", ending.id));
                }
                ending.start = b.chapters.last().unwrap().start;
                ending.last = b.main_len - 1;
            } else {
                let mut file: ChapterFile = read(root, &ending.file)?;
                if file.scenes.is_empty() {
                    return Err(format!("Empty ending: {}", ending.id));
                }
                for scene in &mut file.scenes {
                    scene.chapter = b.chapters.len() + i;
                }
                ending.start = b.scenes.len();
                b.scenes.append(&mut file.scenes);
                ending.last = b.scenes.len() - 1;
            }
        }
        if !ids.is_empty() && !ids.contains(&b.routes.default_end) {
            return Err("Missing default ending".to_string());
        }
        for (i, s) in b.scenes.iter().enumerate() {
            if s.id.is_empty() || b.index.insert(s.id.clone(), i).is_some() {
                return Err(format!("Missing/duplicate scene id {}", s.id));
            }
            for lang in &b.languages {
                let voice = s
                    .voice
                    .get(lang)
                    .ok_or_else(|| format!("{}: missing {lang} voice", s.id))?;
                asset(root, &voice.file)?;
                let len = tr(&s.text, lang).chars().count() as u32;
                let mut end = [0; 2];
                if voice.end_ms <= voice.start_ms || len == 0 {
                    return Err(format!("Empty voice or caption: {} {lang}", s.id));
                }
                for &[a, z, t, u] in &voice.words {
                    if a < end[0]
                        || a >= z
                        || z > len
                        || t < end[1]
                        || t >= u
                        || u > voice.duration()
                    {
                        return Err(format!(
                            "Invalid word timing: {} {lang} {:?}",
                            s.id,
                            [a, z, t, u]
                        ));
                    }
                    end = [z, u];
                }
            }
            for fx in &s.sfx {
                if !b.sounds.contains_key(&fx.id) {
                    return Err(format!("{}: unknown sound {}", s.id, fx.id));
                }
            }
        }
        let mut after = BTreeSet::new();
        for c in &b.routes.choices {
            let Some(&src) = b.index.get(&c.after) else {
                return Err(format!("Missing choice scene {}", c.after));
            };
            if src >= b.main_len
                || !after.insert(&c.after)
                || !c.options.iter().any(|o| o.requires.is_empty())
            {
                return Err(format!("Unreachable choice or no fallback: {}", c.after));
            }
            for opt in &c.options {
                if (!opt.end.is_empty() && !ids.contains(&opt.end))
                    || (!opt.to.is_empty()
                        && !b
                            .index
                            .get(&opt.to)
                            .is_some_and(|&i| i < b.main_len && i > src))
                {
                    return Err(format!("Invalid destination for choice {}", c.after));
                }
            }
        }
        Ok(b)
    }

    pub fn language(&self, locale: &str) -> String {
        let code = locale.split(['-', '_']).next().unwrap_or_default();
        self.languages
            .iter()
            .find(|s| s.eq_ignore_ascii_case(code))
            .or_else(|| self.languages.iter().find(|s| s.as_str() == "en"))
            .unwrap_or(&self.languages[0])
            .clone()
    }

    pub fn choice(&self, index: usize) -> Option<&Choice> {
        self.routes
            .choices
            .iter()
            .find(|c| c.after == self.scenes[index].id)
    }

    pub fn ending(&self, index: usize) -> Option<&Ending> {
        self.routes.endings.iter().find(|e| e.last == index)
    }

    pub fn chapter_range(&self, index: usize) -> std::ops::Range<usize> {
        let ch = self.scenes[index].chapter;
        if let Some(main) = self.chapters.get(ch) {
            main.start..main.end
        } else {
            let ep = &self.routes.endings[ch - self.chapters.len()];
            ep.start..ep.last + 1
        }
    }
}
