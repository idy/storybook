use crate::{
    book::asset,
    player::{Player, Screen},
};
use gizlet_device_input::{Button, Input, BUTTONS};
use serde::Deserialize;
use std::{
    env,
    path::{Path, PathBuf},
};

pub struct Controls {
    device: Input,
    held: [f32; BUTTONS],
    down: [bool; BUTTONS],
}
impl Default for Controls {
    fn default() -> Self {
        Self {
            device: Input::default(),
            held: [0.; BUTTONS],
            down: [false; BUTTONS],
        }
    }
}

impl Controls {
    pub fn poll(&mut self, now: f64, dt: f32) -> Option<Button> {
        let frame = self.device.read(now);
        let mut current = frame.mapped.buttons;
        let (x, y) = frame.mapped.sticks[0];
        for (b, test) in [
            (Button::Up, y < -0.5),
            (Button::Down, y > 0.5),
            (Button::Left, x < -0.5),
            (Button::Right, x > 0.5),
        ] {
            current[b as usize] |= test;
        }
        let mut key = None;
        for b in Button::ALL {
            let i = b as usize;
            let repeat = matches!(b, Button::Up | Button::Down | Button::Left | Button::Right);
            let mut fire = frame.presses[i] || (current[i] && !self.down[i]);
            if !current[i] || fire {
                self.held[i] = 0.38
            } else if repeat {
                self.held[i] -= dt;
                if self.held[i] <= 0. {
                    fire = true;
                    self.held[i] = 0.105;
                }
            }
            if fire && key.is_none() {
                key = Some(b)
            }
        }
        self.down = current;
        key
    }
}

pub fn locations() -> Result<(PathBuf, PathBuf), String> {
    let app = env::var_os("GIZLET_APP_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let mut args = env::args_os().skip(1);
    let path = if let Some(flag) = args.next() {
        if flag != "--book" {
            return Err("Usage: storybook [--book PATH]".into());
        }
        let next = PathBuf::from(args.next().ok_or("--book requires a path")?);
        if next.file_name() == Some("book.json".as_ref()) {
            next.parent().unwrap_or(Path::new(".")).to_owned()
        } else {
            next
        }
    } else {
        let data = app.join("data");
        let id = std::fs::read_to_string(data.join("default.txt"))
            .map_err(|e| format!("data/default.txt: {e}"))?;
        let last = if [
            "STORYBOOK_REPLAY",
            "STORYBOOK_CAPTURE",
            "STORYBOOK_PROFILE_FRAMES",
        ]
        .iter()
        .all(|k| env::var_os(k).is_none())
        {
            let save = env::var_os("GIZLET_SAVE_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("save"));
            std::fs::read_to_string(save.join("last-book.txt"))
                .ok()
                .and_then(|id| asset(&data, id.trim()).ok())
        } else {
            None
        };
        last.filter(|p| p.join("book.json").is_file())
            .unwrap_or(asset(&data, id.trim())?)
    };
    Ok((app, path))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Event {
    button: Option<String>,
    #[serde(default)]
    ms: u32,
}

/// A replay advances the same state machine as the mixer, in small steps
/// so that all gate, transition and end conditions still apply.
pub fn replay(p: &mut Player, path: &Path) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let events: Vec<Event> = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    for event in events {
        if let Some(key) = event.button {
            let b = Button::ALL
                .into_iter()
                .find(|b| b.name() == key)
                .ok_or_else(|| format!("Unknown button {key}"))?;
            p.press(b)
        }
        let mut left = event.ms;
        while left > 0 && p.reading() {
            let dt = left.min(10);
            left -= dt;
            p.advance(dt as f32, None)
        }
    }
    println!(
        "{}",
        serde_json::json!({"book":p.book.id,"screen":format!("{:?}",p.screen),"playing":p.reading(),"position":p.pos(),"completed":p.progress.completed,"language":p.lang(),"interactive":p.progress.interactive,"speed":p.rate()})
    );
    Ok(())
}

pub fn capture_scene(p: &mut Player, name: &str, at: u32) -> Result<(), String> {
    let book = p.book;
    match name {
        "cover" => {}
        "menu" => p.menu(),
        "books" => {
            p.menu();
            p.screen = Screen::Books
        }
        "guide" => {
            p.menu();
            p.screen = Screen::Guide;
        }
        "chapters" => {
            p.press(Button::Start);
            p.cursor = book.chapters.len() / 2;
            p.chosen_passage = book.scenes[book.chapters[p.cursor].start].passage;
        }
        "gallery" => {
            for ending in book.routes.endings.iter().take(3) {
                p.progress.completed.insert(ending.id.clone());
            }
            p.screen = Screen::Gallery;
        }
        "choices" => {
            p.progress.interactive = true;
            let index = (0..book.main_len)
                .find(|&i| {
                    book.choice(i)
                        .is_some_and(|c| c.available(&p.pos().flags).len() > 1)
                })
                .ok_or("Book contains no choices")?;
            p.seek(index, 0);
            p.press(Button::A);
            p.advance(0., Some(p.voice().duration()));
        }
        "ending" => {
            p.press(Button::A);
            p.seek(book.main_len - 1, 0);
            p.advance(0., Some(p.voice().duration()));
        }
        id => {
            let index = *book
                .index
                .get(id)
                .ok_or_else(|| format!("Unknown scene {id}"))?;
            p.press(Button::A);
            if at == 0 && book.scenes[index].transition.ms > 0 && index > 0 {
                p.seek(index - 1, 0);
                p.advance(0., Some(p.voice().duration()));
                if let Some(t) = p.transition.as_mut() {
                    t.elapsed = 0.45 * t.duration;
                }
            } else {
                p.seek(index, at);
            }
        }
    }
    Ok(())
}
