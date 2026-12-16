//! Decoder-independent state machine. Device buttons, pointer gestures and
//! headless playback all use these commands and the same millisecond clock.
use crate::book::{Book, Choice, Decision, Flags, Scene, ShelfEntry, Voice};
use gizlet_device_input::Button;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;

pub const SPEEDS: [f32; 4] = [0.75, 1., 1.25, 1.5];
pub const PAGE: usize = 5;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Checkpoint {
    pub scene: String,
    pub flags: Flags,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bookmark {
    pub scene: String,
    pub at_ms: u32,
    pub waiting: bool,
    pub finished: bool,
    pub flags: Flags,
    pub trail: Vec<Checkpoint>,
}

impl Bookmark {
    fn start(book: &Book) -> Self {
        Self {
            scene: book.scenes[0].id.clone(),
            ..Self::default()
        }
    }

    fn recover(&mut self, book: &Book, lang: &str, interactive: bool) {
        let Some(&index) = book.index.get(&self.scene) else {
            *self = Self::start(book);
            return;
        };
        if !interactive && index >= book.main_len {
            *self = Self::start(book);
            return;
        }
        self.trail.retain(|cp| {
            book.index
                .get(&cp.scene)
                .is_some_and(|&i| book.choice(i).is_some())
        });
        self.finished &= book.ending(index).is_some() || index + 1 == book.main_len;
        self.waiting &= interactive
            && book
                .choice(index)
                .is_some_and(|choice| !choice.available(&self.flags).is_empty());
        let duration = book.scenes[index].voice[lang].duration();
        self.at_ms = if self.finished || self.waiting {
            duration
        } else {
            self.at_ms.min(duration - 1)
        };
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Progress {
    pub version: u32,
    pub book_id: String,
    pub language: String,
    pub speed: usize,
    pub muted: bool,
    pub continuous: bool,
    pub interactive: bool,
    pub story: Bookmark,
    pub adventure: Bookmark,
    pub completed: Flags,
}

impl Progress {
    fn initial(book: &Book, locale: &str) -> Self {
        Self {
            version: book.version,
            book_id: book.id.clone(),
            language: book.language(locale),
            speed: 1,
            muted: false,
            continuous: true,
            interactive: false,
            story: Bookmark::start(book),
            adventure: Bookmark::start(book),
            completed: Flags::new(),
        }
    }

    pub fn save(&self, directory: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(directory)?;
        let path = directory.join(format!("{}.json", self.book_id));
        let temp = path.with_extension("json.new");
        std::fs::write(&temp, serde_json::to_vec(self)?)?;
        std::fs::rename(temp, path)
    }

    pub fn load(book: &Book, locale: &str, directory: &Path) -> Self {
        let path = directory.join(format!("{}.json", book.id));
        let Some(mut state) = std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice::<Self>(&b).ok())
            .filter(|s| s.book_id == book.id && s.version == book.version)
        else {
            return Self::initial(book, locale);
        };
        state.language = book.language(&state.language);
        if state.speed >= SPEEDS.len() {
            state.speed = 1;
        }
        state.interactive &= !book.routes.choices.is_empty();
        state.story.recover(book, &state.language, false);
        state.adventure.recover(book, &state.language, true);
        state
            .completed
            .retain(|key| book.routes.endings.iter().any(|e| e.id == *key));
        state
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Cover,
    Reading,
    Menu,
    Chapters,
    Gallery,
    Guide,
    Books,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Resume,
    Mode,
    Chapters,
    Books,
    Gallery,
    Language,
    Speed,
    Mute,
    Flow,
    Restart,
    Guide,
    Exit,
}

#[derive(Clone, Copy)]
pub struct Change {
    pub from: usize,
    pub frame: u32,
    pub elapsed: f32,
    pub duration: f32,
    pub shadow: bool,
}

pub struct Player<'a> {
    pub book: &'a Book,
    pub progress: Progress,
    pub shelf: Vec<ShelfEntry>,
    pub change_book: Option<std::path::PathBuf>,
    pub screen: Screen,
    pub paused: bool,
    pub cursor: usize,
    pub chosen_passage: u32,
    pub transition: Option<Change>,
    pub quit: bool,
    /// Incremented for discontinuous moves; normal adjacent slices share a decoder.
    pub revision: u64,
    pub replay: Option<Bookmark>,
    return_screen: Screen,
    menu_row: usize,
    fraction: f32,
}

impl<'a> Player<'a> {
    pub fn new(book: &'a Book, progress: Progress) -> Self {
        let chosen_passage = book.scenes[0].passage;
        Self {
            book,
            progress,
            shelf: vec![],
            change_book: None,
            screen: Screen::Cover,
            paused: false,
            cursor: 0,
            chosen_passage,
            transition: None,
            quit: false,
            revision: 0,
            replay: None,
            return_screen: Screen::Cover,
            menu_row: 0,
            fraction: 0.,
        }
    }
    pub fn fresh(book: &'a Book, lang: &str) -> Self {
        Self::new(book, Progress::initial(book, lang))
    }
    pub fn pos(&self) -> &Bookmark {
        self.replay
            .as_ref()
            .unwrap_or(if self.progress.interactive {
                &self.progress.adventure
            } else {
                &self.progress.story
            })
    }
    fn pos_mut(&mut self) -> &mut Bookmark {
        self.replay
            .as_mut()
            .unwrap_or(if self.progress.interactive {
                &mut self.progress.adventure
            } else {
                &mut self.progress.story
            })
    }
    pub fn pos_for_profile(&mut self, time: u32) {
        self.pos_mut().at_ms = time;
    }
    pub fn index(&self) -> usize {
        self.book.index[&self.pos().scene]
    }
    pub fn scene(&self) -> &'a Scene {
        &self.book.scenes[self.index()]
    }
    pub fn lang(&self) -> &str {
        &self.progress.language
    }
    pub fn voice(&self) -> &'a Voice {
        &self.scene().voice[self.lang()]
    }
    pub fn rate(&self) -> f32 {
        SPEEDS[self.progress.speed]
    }
    pub fn reading(&self) -> bool {
        self.screen == Screen::Reading
            && !self.pos().finished
            && !self.pos().waiting
            && !self.paused
    }
    pub fn speaking(&self) -> bool {
        self.reading() && self.transition.is_none()
    }
    pub fn interacting(&self) -> bool {
        self.progress.interactive && self.replay.is_none()
    }
    pub fn choice(&self) -> Option<&'a Choice> {
        if self.interacting() {
            self.book.choice(self.index())
        } else {
            None
        }
    }
    pub fn options(&self) -> Vec<&'a Decision> {
        self.choice()
            .map(|c| c.available(&self.pos().flags))
            .unwrap_or_default()
    }
    pub fn menu_items(&self) -> Vec<Action> {
        use Action::*;
        let mut items = vec![Resume];
        if !self.book.routes.choices.is_empty() {
            items.push(Mode)
        }
        items.push(Chapters);
        if self.shelf.len() > 1 {
            items.push(Books)
        }
        if !self.book.routes.endings.is_empty() {
            items.push(Gallery)
        }
        if self.book.languages.len() > 1 {
            items.push(Language)
        }
        items.extend([Speed, Mute, Flow, Restart, Guide, Exit]);
        items
    }
    fn interrupt(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.fraction = 0.;
        self.transition = None;
    }
    pub fn set_language(&mut self, lang: &str) {
        let lang = self.book.language(lang);
        if lang == self.progress.language {
            return;
        }
        let old = &self.progress.language;
        let adjust = |m: &mut Bookmark| {
            let scene = &self.book.scenes[self.book.index[&m.scene]];
            let from = scene.voice[old].duration() as u64;
            let to = scene.voice[&lang].duration() as u64;
            m.at_ms = (u64::from(m.at_ms) * to / from).min(to) as u32;
        };
        adjust(&mut self.progress.story);
        adjust(&mut self.progress.adventure);
        if let Some(m) = &mut self.replay {
            adjust(m)
        }
        self.progress.language = lang;
        self.interrupt();
    }
    fn cycle_language(&mut self, by: isize) {
        let langs = &self.book.languages;
        let current = langs.iter().position(|s| s == self.lang()).unwrap_or(0);
        self.set_language(&langs[shift(current, by, langs.len())]);
    }
    fn set_mode(&mut self) {
        if self.book.routes.choices.is_empty() {
            return;
        }
        self.interrupt();
        self.replay = None;
        self.progress.interactive = !self.progress.interactive;
        self.paused = self.screen == Screen::Menu && self.return_screen == Screen::Reading;
    }
    pub fn restart(&mut self) {
        self.interrupt();
        self.replay = None;
        *self.pos_mut() = Bookmark::start(self.book);
        self.resume();
    }
    fn resume(&mut self) {
        self.screen = Screen::Reading;
        self.cursor = 0;
        self.paused = false;
    }
    pub fn menu(&mut self) {
        self.return_screen = self.screen;
        self.screen = Screen::Menu;
        self.cursor = 0;
        self.menu_row = 0;
    }
    fn gallery(&mut self) {
        self.screen = Screen::Gallery;
        self.cursor = self
            .book
            .ending(self.index())
            .and_then(|end| self.book.routes.endings.iter().position(|e| e.id == end.id))
            .unwrap_or(0);
    }
    fn chapters(&mut self) {
        self.screen = Screen::Chapters;
        self.cursor = self.scene().chapter.min(self.book.chapters.len() - 1);
        self.chosen_passage = if self.scene().chapter == self.cursor {
            self.scene().passage
        } else {
            self.book.scenes[self.book.chapters[self.cursor].start].passage
        };
    }
    fn close_submenu(&mut self) {
        self.screen = Screen::Menu;
        self.cursor = self.menu_row;
    }
    fn menu_action(&mut self, delta: isize, accept: bool) {
        let action = self.menu_items()[self.cursor];
        self.menu_row = self.cursor;
        match action {
            Action::Resume if accept => self.resume(),
            Action::Mode => self.set_mode(),
            Action::Chapters if accept => self.chapters(),
            Action::Gallery if accept => self.gallery(),
            Action::Books if accept => {
                self.screen = Screen::Books;
                self.cursor = self
                    .shelf
                    .iter()
                    .position(|b| b.title == self.book.title)
                    .unwrap_or(0);
            }
            Action::Language => self.cycle_language(delta),
            Action::Speed => self.progress.speed = shift(self.progress.speed, delta, SPEEDS.len()),
            Action::Mute => self.progress.muted = !self.progress.muted,
            Action::Flow => self.progress.continuous = !self.progress.continuous,
            Action::Restart if accept => self.restart(),
            Action::Guide if accept => {
                self.screen = Screen::Guide;
                self.cursor = 0;
            }
            Action::Exit if accept => self.quit = true,
            _ => {}
        }
    }
    fn visit(&mut self, index: usize, animate: bool) {
        let old = self.index();
        let frame = self.pos().at_ms;
        let scene = &self.book.scenes[index];
        let t = &scene.transition;
        self.transition = if animate && t.ms > 0 && matches!(t.kind.as_str(), "shadow" | "fade") {
            Some(Change {
                from: old,
                frame,
                elapsed: 0.,
                duration: t.ms as f32,
                shadow: t.kind == "shadow",
            })
        } else {
            None
        };
        let pos = self.pos_mut();
        pos.scene.clone_from(&scene.id);
        pos.at_ms = 0;
        pos.waiting = false;
        pos.finished = false;
        self.fraction = 0.;
        self.cursor = 0;
    }
    fn complete(&mut self) {
        if self.replay.is_none() {
            if let Some(e) = self.book.ending(self.index()) {
                self.progress.completed.insert(e.id.clone());
            }
        }
        self.pos_mut().finished = true;
        self.cursor = 0;
    }
    fn next_scene(&mut self) {
        let i = self.index();
        if i + 1 == self.book.main_len || self.book.ending(i).is_some() {
            self.complete();
            return;
        }
        let pause =
            !self.progress.continuous && self.scene().chapter != self.book.scenes[i + 1].chapter;
        self.visit(i + 1, !pause);
        self.paused = pause;
    }
    fn needs_input(&self, i: usize) -> bool {
        let Some(c) = self.book.choice(i) else {
            return false;
        };
        let list = c.available(&self.pos().flags);
        list.len() > 1
            || list
                .first()
                .is_some_and(|opt| !(opt.to.is_empty() && opt.end.is_empty() && opt.set.is_empty()))
    }
    fn line_end(&mut self) {
        self.pos_mut().at_ms = self.voice().duration();
        if self.interacting() && self.needs_input(self.index()) {
            self.pos_mut().waiting = true;
            self.cursor = 0;
        } else {
            self.next_scene()
        }
    }
    pub fn choose(&mut self, idx: usize) {
        if !self.pos().waiting {
            return;
        }
        let Some(&decision) = self.options().get(idx) else {
            return;
        };
        self.interrupt();
        let pos = self.pos_mut();
        pos.trail.push(Checkpoint {
            scene: pos.scene.clone(),
            flags: pos.flags.clone(),
        });
        pos.flags.extend(decision.set.iter().cloned());
        pos.waiting = false;
        self.paused = false;
        if !decision.end.is_empty() {
            let ending = self
                .book
                .routes
                .endings
                .iter()
                .find(|e| e.id == decision.end)
                .unwrap();
            self.visit(ending.start, true);
        } else if !decision.to.is_empty() {
            self.visit(self.book.index[&decision.to], true);
        } else {
            self.next_scene()
        }
    }
    fn undo(&mut self) {
        self.replay = None;
        let Some(cp) = self.pos_mut().trail.pop() else {
            return;
        };
        self.interrupt();
        self.visit(self.book.index[&cp.scene], false);
        self.pos_mut().flags = cp.flags;
        self.pos_mut().at_ms = self.voice().duration();
        self.pos_mut().waiting = true;
        self.resume();
    }
    /// A seek cannot jump over an unanswered prompt or keep items from the
    /// future. A replay from the gallery stays within that ending.
    pub fn seek(&mut self, mut target: usize, time: u32) {
        self.interrupt();
        let from = self.index();
        if self.replay.is_some() {
            let range = self.book.chapter_range(from);
            target = target.clamp(range.start, range.end - 1);
        } else if self.interacting() {
            if target < from {
                while self
                    .pos()
                    .trail
                    .last()
                    .is_some_and(|cp| self.book.index[&cp.scene] >= target)
                {
                    let cp = self.pos_mut().trail.pop().unwrap();
                    self.pos_mut().flags = cp.flags;
                }
            } else if let Some(gate) =
                (from..target.min(self.book.main_len)).find(|&i| self.needs_input(i))
            {
                self.visit(gate, false);
                self.pos_mut().at_ms = self.voice().duration();
                self.pos_mut().waiting = true;
                return;
            }
        }
        self.visit(target, false);
        self.pos_mut().at_ms = time.min(self.voice().duration() - 1);
    }
    fn step(&mut self, dir: isize, passage: bool) {
        let i = self.index();
        let range = if self.replay.is_some() || i >= self.book.main_len {
            self.book.chapter_range(i)
        } else {
            0..self.book.main_len
        };
        let scene = self.scene();
        let mut dest = i;
        if passage {
            let group = |s: &Scene| (s.chapter, s.passage);
            if dir > 0 {
                while dest + 1 < range.end && group(&self.book.scenes[dest + 1]) == group(scene) {
                    dest += 1;
                }
                if dest + 1 < range.end {
                    dest += 1;
                }
            } else {
                while dest > range.start && group(&self.book.scenes[dest - 1]) == group(scene) {
                    dest -= 1;
                }
                if dest > range.start {
                    dest -= 1;
                    while dest > range.start
                        && group(&self.book.scenes[dest - 1]) == group(&self.book.scenes[dest])
                    {
                        dest -= 1;
                    }
                }
            }
        } else {
            dest = i
                .saturating_add_signed(dir)
                .clamp(range.start, range.end - 1)
        }
        if dest == i && dir > 0 {
            self.interrupt();
            self.line_end()
        } else {
            self.seek(dest, 0)
        }
    }
    pub fn advance(&mut self, delta_ms: f32, decoded: Option<u32>) {
        if !self.reading() {
            return;
        }
        let step = delta_ms * self.rate();
        if let Some(t) = self.transition.as_mut() {
            t.elapsed += step;
            if t.elapsed >= t.duration {
                self.transition = None;
            }
            return;
        }
        let t = if let Some(decoded) = decoded {
            decoded
        } else {
            let dt = step + self.fraction;
            self.fraction = dt.fract();
            self.pos().at_ms.saturating_add(dt as u32)
        };
        if t >= self.voice().duration() {
            self.line_end()
        } else {
            self.pos_mut().at_ms = t
        }
    }
    pub fn clue(&self, ending: &str) -> Option<usize> {
        let b = self.book;
        if ending == b.routes.default_end {
            return Some(b.chapters.len() - 1);
        }
        let (scene, option) = b.routes.choices.iter().find_map(|choice| {
            choice
                .options
                .iter()
                .find(|o| o.end == ending)
                .map(|o| (&choice.after, o))
        })?;
        let prior = option
            .requires
            .iter()
            .find(|flag| !self.progress.adventure.flags.contains(*flag));
        let clue = prior
            .and_then(|flag| {
                b.routes
                    .choices
                    .iter()
                    .find(|ch| ch.options.iter().any(|o| o.set.contains(flag)))
            })
            .map_or(scene, |c| &c.after);
        Some(b.scenes[b.index[clue]].chapter)
    }
    pub fn open_gallery(&mut self, idx: usize) {
        let Some(end) = self.book.routes.endings.get(idx) else {
            return;
        };
        if !self.progress.completed.contains(&end.id) {
            return;
        }
        self.interrupt();
        self.replay = Some(Bookmark::start(self.book));
        self.visit(end.start, false);
        self.resume();
    }
    pub fn press(&mut self, b: Button) {
        use Button::*;
        let dir = if matches!(b, Left | Up | L1) { -1 } else { 1 };
        if b == X {
            self.cycle_language(1);
            return;
        }
        if b == Y {
            self.progress.muted = !self.progress.muted;
            return;
        }
        if matches!(self.screen, Screen::Cover | Screen::Reading) && b == Start {
            self.menu();
            self.chapters();
            return;
        }
        match self.screen {
            Screen::Cover => match b {
                A => self.resume(),
                B => self.menu(),
                Left | Right | Up | Down => self.set_mode(),
                Select => self.undo(),
                _ => {}
            },
            Screen::Reading => match b {
                B if self.replay.is_some() => {
                    self.interrupt();
                    self.replay = None;
                    self.menu();
                    self.gallery()
                }
                B => self.menu(),
                Select => self.undo(),
                A if self.pos().waiting => self.choose(self.cursor),
                A if self.pos().finished => {
                    if self.replay.is_some() {
                        self.replay = None;
                        self.menu();
                        self.gallery()
                    } else {
                        self.restart()
                    }
                }
                A => self.paused = !self.paused,
                Up | Down | Left | Right if self.pos().waiting => {
                    self.cursor = shift(self.cursor, dir, self.options().len())
                }
                Up | Down => self.progress.speed = shift(self.progress.speed, -dir, SPEEDS.len()),
                Left | Right => self.step(dir, false),
                L1 | R1 if !self.pos().waiting => self.step(dir, true),
                _ => {}
            },
            Screen::Menu => match b {
                B => {
                    self.screen = self.return_screen;
                    self.cursor = 0
                }
                A => self.menu_action(1, true),
                Up | Down => self.cursor = shift(self.cursor, dir, self.menu_items().len()),
                L1 | R1 => self.cursor = turn_page(self.cursor, dir, self.menu_items().len()),
                Left | Right => self.menu_action(dir, false),
                _ => {}
            },
            Screen::Guide => match b {
                A | B => self.close_submenu(),
                Left | Right | Up | Down | L1 | R1 => {
                    self.cursor = turn_page(self.cursor, dir, crate::labels::GUIDE.len())
                }
                _ => {}
            },
            Screen::Gallery => match b {
                B => self.close_submenu(),
                A => self.open_gallery(self.cursor),
                Left | Right | Up | Down => {
                    self.cursor = shift(self.cursor, dir, self.book.routes.endings.len())
                }
                L1 | R1 => {
                    self.cursor = turn_page(self.cursor, dir, self.book.routes.endings.len())
                }
                _ => {}
            },
            Screen::Books => match b {
                B => self.close_submenu(),
                A => self.change_book = Some(self.shelf[self.cursor].root.clone()),
                Left | Right | Up | Down => self.cursor = shift(self.cursor, dir, self.shelf.len()),
                L1 | R1 => self.cursor = turn_page(self.cursor, dir, self.shelf.len()),
                _ => {}
            },
            Screen::Chapters => match b {
                B => self.close_submenu(),
                A => {
                    let range = &self.book.chapters[self.cursor];
                    let index = (range.start..range.end)
                        .find(|i| self.book.scenes[*i].passage == self.chosen_passage)
                        .unwrap_or(range.start);
                    self.replay = None;
                    self.seek(index, 0);
                    self.resume()
                }
                Up | Down | L1 | R1 => {
                    let len = self.book.chapters.len();
                    self.cursor = if matches!(b, L1 | R1) {
                        turn_page(self.cursor, dir, len)
                    } else {
                        shift(self.cursor, dir, len)
                    };
                    self.chosen_passage =
                        self.book.scenes[self.book.chapters[self.cursor].start].passage;
                }
                Left | Right => {
                    let c = &self.book.chapters[self.cursor];
                    let passages = self.book.scenes[c.start..c.end]
                        .iter()
                        .map(|s| s.passage)
                        .collect::<BTreeSet<_>>();
                    let at = passages
                        .iter()
                        .position(|&v| v == self.chosen_passage)
                        .unwrap_or(0);
                    self.chosen_passage =
                        *passages.iter().nth(shift(at, dir, passages.len())).unwrap()
                }
                _ => {}
            },
        }
    }
}

fn shift(index: usize, by: isize, len: usize) -> usize {
    (index as isize + by).rem_euclid(len.max(1) as isize) as usize
}

// Advance by page, keeping the row when possible. A short last page must
// still be reachable from the bottom of the preceding page.
fn turn_page(index: usize, dir: isize, len: usize) -> usize {
    let page = shift(index / PAGE, dir, len.div_ceil(PAGE));
    (page * PAGE + index % PAGE).min(len.saturating_sub(1))
}

#[cfg(test)]
mod pagination {
    use super::*;
    use Button::*;

    #[test]
    fn last_page_keeps_a_valid_selection() {
        assert_eq!(turn_page(9, 1, 12), 11);
        assert_eq!(turn_page(11, 1, 12), 1);
        assert_eq!(turn_page(0, -1, 12), 10);
        assert_eq!(turn_page(1, 1, 2), 1);
    }

    #[test]
    fn paged_guide_returns_to_its_menu_row() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/verne");
        let book = Book::load(&root).unwrap();
        let mut reader = Player::fresh(&book, "zh");
        reader.shelf = crate::book::shelf(&root);
        reader.press(B);
        reader.press(R1);
        reader.press(R1);
        let row = reader.cursor;
        assert_eq!(reader.menu_items()[row], Action::Guide);
        reader.press(A);
        assert_eq!((reader.screen, reader.cursor), (Screen::Guide, 0));
        reader.press(Right);
        assert_eq!(reader.cursor, PAGE);
        reader.press(B);
        assert_eq!((reader.screen, reader.cursor), (Screen::Menu, row));
        reader.press(B);
        reader.press(Start);
        reader.press(R1);
        assert_eq!(reader.cursor, PAGE);
        reader.press(Right);
        let passage = reader.chosen_passage;
        reader.press(A);
        assert_eq!(
            (reader.scene().chapter, reader.scene().passage),
            (PAGE, passage)
        );
    }
}
