//! All typography and controls use the live screen aspect. The stage itself
//! remains 16:9; on 4:3 a dedicated reading strip fits below the illustration.
use crate::book::{tr, Role, Scene};
use crate::labels::{self, local};
use crate::player::{Action, Player, Screen, PAGE};
use crate::{stage::Stage, text::Font};
use gizlet_device_input::Button;
use raylib_sys::{self as rl, Color, Rectangle, Vector2};

const NIGHT: u32 = 0x081d23;
const TEAL: u32 = 0x103338;
const INK: u32 = 0x153a39;
const GOLD: u32 = 0xffd288;
const BRASS: u32 = 0xbd8648;
const IVORY: u32 = 0xfff3db;
const PAPER: u32 = 0xf7eed8;
const MUTED: u32 = 0xb3cbc0;
const GREY: u32 = 0x536e66;
fn rgba(c: u32, a: u8) -> Color {
    Color {
        r: (c >> 16) as u8,
        g: (c >> 8) as u8,
        b: c as u8,
        a,
    }
}
fn rgb(c: u32) -> Color {
    rgba(c, 255)
}
fn xy(x: f32, y: f32) -> Vector2 {
    Vector2 { x, y }
}
fn rect(x: f32, y: f32, width: f32, height: f32) -> Rectangle {
    Rectangle {
        x,
        y,
        width,
        height,
    }
}
fn solid(r: Rectangle, c: Color) {
    unsafe { rl::DrawRectangleRec(r, c) }
}
fn stroke(r: Rectangle, w: f32, c: Color) {
    unsafe { rl::DrawRectangleLinesEx(r, w, c) }
}
fn line(a: Vector2, b: Vector2, w: f32, c: Color) {
    unsafe { rl::DrawLineEx(a, b, w, c) }
}
fn gradient(r: Rectangle, a: Color, b: Color, horizontal: bool) {
    unsafe {
        if horizontal {
            rl::DrawRectangleGradientH(
                r.x as i32,
                r.y as i32,
                r.width.ceil() as i32,
                r.height.ceil() as i32,
                a,
                b,
            )
        } else {
            rl::DrawRectangleGradientV(
                r.x as i32,
                r.y as i32,
                r.width.ceil() as i32,
                r.height.ceil() as i32,
                a,
                b,
            )
        }
    }
}
fn diamond(x: f32, y: f32, r: f32, c: Color) {
    unsafe { rl::DrawRectanglePro(rect(x, y, r, r), xy(r / 2., r / 2.), 45., c) }
}
fn ornament(cx: f32, y: f32, w: f32, col: Color) {
    for d in [-1., 1.] {
        line(xy(cx + d * 10., y), xy(cx + d * w * 0.5, y), 1., col);
        diamond(cx + d * 11., y, 3., col);
    }
    diamond(cx, y, 7., col);
}
fn frame(r: Rectangle) {
    let col = rgba(GOLD, 197);
    stroke(
        rect(r.x + 6., r.y + 6., r.width - 12., r.height - 12.),
        0.8,
        col,
    );
    for d in [-1., 1.] {
        for e in [-1., 1.] {
            let x = if d > 0. {
                r.x + 11.
            } else {
                r.x + r.width - 11.
            };
            let y = if e > 0. {
                r.y + 11.
            } else {
                r.y + r.height - 11.
            };
            line(xy(x, y), xy(x + d * 26., y), 0.9, col);
            line(xy(x, y), xy(x, y + e * 26.), 0.9, col);
            diamond(x, y, 5., col);
        }
    }
}
fn time(ms: u32) -> String {
    format!("{}:{:02}", ms / 60000, ms / 1000 % 60)
}
fn speed(rate: f32) -> String {
    format!("{rate}×")
}

#[derive(Clone, Copy)]
enum Hit {
    Key(Button),
    Pick(usize),
    Timeline,
    Mode(bool),
}
pub struct Ui {
    pub font: Font,
    title_font: Font,
    pub stage: Stage,
    pub zoom: f32,
    pub w: f32,
    pub h: f32,
    hits: Vec<(Rectangle, Hit)>,
    bar: Rectangle,
}

impl Ui {
    pub fn new((font, title_font): (Font, Font), stage: Stage) -> Self {
        Self {
            font,
            title_font,
            stage,
            zoom: 1.,
            w: 640.,
            h: 480.,
            hits: Vec::new(),
            bar: rect(0., 0., 0., 0.),
        }
    }
    pub fn resize(&mut self) {
        let (w, h) = unsafe {
            (
                rl::GetScreenWidth().max(1) as f32,
                rl::GetScreenHeight().max(1) as f32,
            )
        };
        self.zoom = (w / 640.).min(h / 460.);
        self.w = w / self.zoom;
        self.h = h / self.zoom;
    }
    fn chapter_seek(&self, p: &mut Player, x: f32) {
        let fraction = ((x - self.bar.x) / self.bar.width).clamp(0., 1.);
        let range = p.book.chapter_range(p.index());
        let total: u32 = range
            .clone()
            .map(|i| p.book.scenes[i].voice[p.lang()].duration())
            .sum();
        let mut at = ((total - 1) as f32 * fraction) as u32;
        for i in range {
            let length = p.book.scenes[i].voice[p.lang()].duration();
            if at < length {
                p.seek(i, at);
                break;
            }
            at -= length;
        }
    }
    pub fn click(&self, p: &mut Player, point: Vector2) {
        let pt = xy(point.x / self.zoom, point.y / self.zoom);
        let hit = self
            .hits
            .iter()
            .rev()
            .find(|(r, _)| unsafe { rl::CheckCollisionPointRec(pt, *r) });
        if let Some((_, hit)) = hit {
            match hit {
                Hit::Key(k) => p.press(*k),
                Hit::Pick(i) => {
                    if p.screen == Screen::Chapters {
                        p.chosen_passage = p.book.scenes[p.book.chapters[*i].start].passage;
                    }
                    p.cursor = *i;
                    p.press(Button::A)
                }
                Hit::Timeline => self.chapter_seek(p, pt.x),
                Hit::Mode(f) => {
                    if p.progress.interactive != *f {
                        p.press(Button::Right)
                    }
                }
            }
        }
    }

    pub fn draw(&mut self, p: &Player, t: f32) {
        self.hits.clear();
        let (w, h) = (self.w, self.h);
        unsafe { rl::ClearBackground(rgb(NIGHT)) };
        let width = w.min((h - 50.) * 16. / 9.);
        let height = width * 9. / 16.;
        let top = ((h - height - 126.) * 0.5).max(0.);
        let d = rect((w - width) / 2., top, width, height);
        if p.screen == Screen::Cover {
            self.cover(p, t, d);
            return;
        }

        let mut sample = p.scene();
        let preview = match p.screen {
            Screen::Chapters => p.book.chapters.get(p.cursor).map(|c| &c.bg),
            Screen::Gallery => p
                .book
                .routes
                .endings
                .get(p.cursor)
                .filter(|e| p.progress.completed.contains(&e.id))
                .map(|e| &e.bg),
            _ => None,
        };
        if let Some(bg) = preview.filter(|bg| !bg.is_empty()) {
            let sample = Scene {
                bg: bg.clone(),
                ..Default::default()
            };
            self.paint_stage(&sample, 0, 1, 0., d);
            self.sheet(p);
            return;
        }
        let mut now = p.pos().at_ms;
        let mut shadow = 0.;
        let mut fade = 0.;
        let mut waiting;
        if let Some(change) = p.transition {
            let fraction = (change.elapsed / change.duration).clamp(0., 1.);
            let m = 1. - (fraction * 2. - 1.).abs();
            let amount = m * m * (3. - 2. * m);
            if fraction < 0.5 {
                sample = &p.book.scenes[change.from];
                now = change.frame;
            }
            if change.shadow {
                shadow = amount
            } else {
                fade = amount
            }
        } else if p.pos().waiting {
            if let Some(prompt) = p
                .choice()
                .filter(|c| !c.prop.is_empty() && p.options().len() > 1)
            {
                waiting = sample.clone();
                waiting.prop.clone_from(&prompt.prop);
                waiting.cast.truncate(1);
                if let Some(role) = waiting.cast.first_mut() {
                    role.side = "left".to_owned();
                    waiting.focus.clone_from(&role.id);
                }
                sample = &waiting;
            }
        }
        self.paint_stage(sample, now, sample.voice[p.lang()].duration(), shadow, d);
        if fade > 0. {
            solid(d, rgba(NIGHT, (255. * fade) as u8))
        }
        match p.screen {
            Screen::Reading => {
                if p.pos().finished {
                    self.end(p, d)
                } else if p.pos().waiting {
                    self.choice(p, d)
                } else {
                    self.reading(p, d)
                }
            }
            _ => self.sheet(p),
        }
    }

    fn paint_stage(&mut self, scene: &Scene, now: u32, duration: u32, shadow: f32, d: Rectangle) {
        let z = self.zoom;
        self.stage.draw(
            scene,
            now,
            duration,
            shadow,
            rect(d.x * z, d.y * z, d.width * z, d.height * z),
        );
        unsafe {
            rl::rlPushMatrix();
            rl::rlScalef(z, z, 1.);
        }
    }
    fn cover(&mut self, p: &Player, t: f32, d: Rectangle) {
        let lang = p.lang();
        let poster = Scene {
            bg: p.book.cover.clone(),
            cast: vec![Role {
                id: p.book.poster.clone(),
                side: "right".into(),
                action: "idle".into(),
                mood: "delight".into(),
                ..Default::default()
            }],
            focus: p.book.poster.clone(),
            ..Default::default()
        };
        self.paint_stage(&poster, (t * 1000.) as u32, 4000, 0., d);
        gradient(
            rect(d.x, d.y, d.width * 0.74, d.height),
            rgba(NIGHT, 246),
            rgba(NIGHT, 0),
            true,
        );
        gradient(
            rect(d.x, d.y, d.width * 0.58, d.height),
            rgba(NIGHT, 165),
            rgba(NIGHT, 0),
            true,
        );
        frame(d);
        let f = &self.font;
        let cx = d.x + d.width * 0.272;
        let bw = d.width * 0.45;
        let mid = d.y + d.height * 0.45;
        let title = tr(&p.book.title, lang);
        let by = tr(&p.book.author, lang);
        let title_font = &self.title_font;
        let title_size = if lang == "en" { 34. } else { 59. };
        let lines = title_font.caption(title, bw, title_size);
        let size = if lines.len() <= 2 {
            title_size
        } else {
            title_font.fit(title, title_size, bw * 1.8)
        };
        let lines = title_font.caption(title, bw, size);
        let half = (lines.len() as f32 - 1.) * size * 0.52;
        f.center(by, cx, mid - half - 49., f.fit(by, 17., bw), rgb(GOLD));
        for (i, line) in lines.iter().enumerate() {
            let label: String = title.chars().skip(line.start).take(line.len()).collect();
            let y = mid - half + size * 1.04 * i as f32;
            title_font.center(&label, cx + 1., y + 2., size, rgba(0x4d281a, 245));
            title_font.center(&label, cx, y, size, rgb(IVORY));
        }
        let base = mid + half + 38.;
        ornament(cx, base, bw * 0.68, rgb(GOLD));
        let bookline = if p.pos().finished {
            local(lang, "本次阅读已结束", "Reading complete", "読了").to_owned()
        } else if p.scene().chapter >= p.book.chapters.len() {
            tr(
                &p.book.routes.endings[p.scene().chapter - p.book.chapters.len()].title,
                lang,
            )
            .to_owned()
        } else {
            let i = p.scene().chapter;
            format!(
                "{}   ·   {}",
                labels::chapter(lang, i + 1),
                tr(&p.book.chapters[i].title, lang)
            )
        };
        f.center(
            &bookline,
            cx,
            base + 24.,
            f.fit(&bookline, 19., bw),
            rgb(IVORY),
        );
        let resume = p.index() != 0 || p.pos().at_ms != 0;
        let start = if resume {
            local(lang, "继续阅读", "Continue", "つづきから")
        } else {
            local(lang, "开始阅读", "Begin", "開幕")
        };
        let button = rect(cx - 69., base + 46., 138., 34.);
        solid(button, rgb(GOLD));
        stroke(
            rect(button.x - 2., button.y - 2., 142., 38.),
            1.,
            rgb(BRASS),
        );
        f.center(&format!("A   {start}"), cx, button.y + 16.5, 18., rgb(INK));
        self.hits.push((d, Hit::Key(Button::A)));
        let height = (self.h - d.height - d.y).min(120.);
        let menu = height >= 92.;
        if menu {
            let cy = d.y + d.height + height * 0.34;
            if !p.book.routes.choices.is_empty() {
                for (is_branch, sign) in [(false, -1.), (true, 1.)] {
                    let x = self.w * 0.5 + sign * 97.;
                    let on = p.progress.interactive == is_branch;
                    let box_ = rect(x - 92., cy - 18., 184., 36.);
                    if on {
                        solid(box_, rgb(0x214844));
                    }
                    stroke(box_, 1., if on { rgb(GOLD) } else { rgba(MUTED, 80) });
                    let col = if on { GOLD } else { MUTED };
                    if on {
                        diamond(x - 72., cy, 6., rgb(GOLD));
                    }
                    let tag = labels::mode(lang, is_branch);
                    f.center(tag, x, cy, f.fit(tag, 17., 139.), rgb(col));
                    self.hits.push((box_, Hit::Mode(is_branch)));
                }
                f.right("<", self.w * 0.5 - 203., cy, 20., rgb(BRASS));
                f.draw(">", self.w * 0.5 + 203., cy, 20., rgb(BRASS));
            } else {
                f.center(labels::mode(lang, false), self.w * 0.5, cy, 18., rgb(GOLD));
            }
        } else if !p.book.routes.choices.is_empty() {
            let label = format!("<   {}   >", labels::mode(lang, p.progress.interactive));
            let r = rect(d.x + d.width - 183., d.y + 16., 165., 29.);
            solid(r, rgba(INK, 223));
            stroke(r, 1., rgb(GOLD));
            f.center(&label, r.x + 82., r.y + 14., 16., rgb(GOLD));
            self.hits.push((r, Hit::Key(Button::Right)));
        }
        let y = self.h - 24.;
        self.footer(
            y,
            &[
                ("B", local(lang, "菜单", "Menu", "メニュー"), Button::B),
                (
                    "Start",
                    local(lang, "目录", "Chapters", "目次"),
                    Button::Start,
                ),
                ("X", labels::language(lang), Button::X),
                ("Y", local(lang, "声音", "Sound", "音声"), Button::Y),
            ],
        );
    }

    fn footer(&mut self, y: f32, items: &[(&str, &str, Button)]) {
        let f = &self.font;
        let label_size = 16.;
        let total = |size: f32| {
            items
                .iter()
                .map(|(k, t, _)| f.width(k, 14.) + f.width(t, size) + 34.)
                .sum::<f32>()
        };
        let size = if total(label_size) > self.w - 30. {
            13.5
        } else {
            label_size
        };
        let mut x = (self.w - total(size)) * 0.5 + 7.;
        for &(k, text, b) in items {
            let bw = f.width(k, 14.) + 11.;
            let r = rect(x, y - 10.5, bw, 21.);
            stroke(r, 1., rgba(GOLD, 175));
            f.center(k, x + bw / 2., y, 14., rgb(GOLD));
            f.draw(text, x + bw + 6., y, size, rgb(MUTED));
            let start = x;
            x += bw + f.width(text, size) + 23.;
            self.hits
                .push((rect(start - 5., y - 17., x - start - 7., 34.), Hit::Key(b)));
        }
    }

    fn reading(&mut self, p: &Player, d: Rectangle) {
        let (w, h) = (self.w, self.h);
        let f = &self.font;
        let lang = p.lang();
        let s = p.scene();
        let range = p.book.chapter_range(p.index());
        let (chapter, tag) = if s.chapter < p.book.chapters.len() {
            let ch = &p.book.chapters[s.chapter];
            (
                tr(&ch.title, lang),
                format!("{:02} / {:02}", s.chapter + 1, p.book.chapters.len()),
            )
        } else {
            let ending = &p.book.routes.endings[s.chapter - p.book.chapters.len()];
            (
                tr(&ending.title, lang),
                local(lang, "尾声", "Finale", "結末").into(),
            )
        };
        self.hits.push((d, Hit::Key(Button::A)));
        gradient(
            rect(d.x, d.y, d.width, 72.),
            rgba(NIGHT, 215),
            rgba(NIGHT, 0),
            false,
        );
        f.draw(&tag, d.x + 20., d.y + 22., 16., rgb(GOLD));
        let gap = f.width(&tag, 16.) + 33.;
        f.label(
            chapter,
            d.x + gap,
            d.y + 22.,
            17.,
            d.width - gap - 155.,
            rgb(IVORY),
        );
        let status = if p.paused {
            local(lang, "已暂停", "Paused", "一時停止")
        } else {
            labels::mode(lang, p.interacting())
        };
        f.right(status, d.x + d.width - 19., d.y + 22., 15., rgb(GOLD));
        if p.transition.is_none() {
            let caption = tr(&s.text, lang);
            let width = d.width - 42.;
            let mut size = if lang == "en" { 24. } else { 23. };
            let mut lines = f.caption(caption, width, size);
            while lines.len() > 2 && size > 15. {
                size -= 1.;
                lines = f.caption(caption, width, size);
            }
            let pitch = size * 1.16;
            let base = (h - 61.).min(d.y + d.height + 60.);
            let first = base - (lines.len() as f32 - 1.) * pitch;
            let name_y = first - size * 0.5 - 13.;
            let shade_y = name_y - 58.;
            let bottom = d.y + d.height;
            if shade_y < bottom {
                let deep = (name_y + 7.).min(bottom);
                gradient(
                    rect(d.x, shade_y, d.width, deep - shade_y),
                    rgba(NIGHT, 0),
                    rgba(NIGHT, 210),
                    false,
                );
                solid(rect(d.x, deep, d.width, bottom - deep), rgba(NIGHT, 210))
            }
            let name = p
                .book
                .speakers
                .get(&s.speaker)
                .map(|t| tr(t, lang))
                .unwrap_or(&s.speaker);
            if !name.is_empty() {
                let sz = f.fit(name, 16., width * 0.7);
                f.center(name, w * 0.5, name_y, sz, rgb(GOLD));
                let half = f.width(name, sz) * 0.5 + 10.;
                for sign in [-1., 1.] {
                    let x = w * 0.5 + sign * half;
                    diamond(x, name_y, 4.5, rgb(GOLD));
                    line(
                        xy(x, name_y),
                        xy(x + sign * 46., name_y),
                        1.,
                        rgba(GOLD, 130),
                    );
                }
            }
            let active = p.voice().highlight(p.pos().at_ms);
            for (i, l) in lines.iter().enumerate() {
                let line: String = caption.chars().skip(l.start).take(l.len()).collect();
                let y = first + pitch * i as f32;
                let x = (w - f.width(&line, size)) / 2.;
                f.draw(&line, x, y + 1.5, size, rgb(NIGHT));
                f.draw(&line, x, y, size, rgb(IVORY));
                if let Some(block) = active.as_ref() {
                    let start = l.start.max(block.start);
                    let end = l.end.min(block.end);
                    if start < end {
                        let prefix: String = line.chars().take(start - l.start).collect();
                        let word: String = line
                            .chars()
                            .skip(start - l.start)
                            .take(end - start)
                            .collect();
                        let left = x + f.width(&prefix, size);
                        let rect = rect(
                            left - 0.65,
                            y - size * 0.54,
                            f.width(&word, size) + 1.3,
                            size * 1.07,
                        );
                        solid(rect, rgb(GOLD));
                        f.draw(&word, left, y, size, rgb(NIGHT));
                    }
                }
            }
        }
        let duration = |i: usize| p.book.scenes[i].voice[lang].duration();
        let elapsed = (range.start..p.index()).map(duration).sum::<u32>() + p.pos().at_ms;
        let total = range.clone().map(duration).sum::<u32>().max(1);
        let left = d.x + 13.;
        let rw = d.width - 26.;
        let rail = h - 42.;
        solid(rect(left, rail - 1., rw, 2.), rgb(0x3b5854));
        let mut sum = 0u32;
        for i in range.clone() {
            if i != range.start && p.book.scenes[i].passage != p.book.scenes[i - 1].passage {
                diamond(left + rw * sum as f32 / total as f32, rail, 4.5, rgb(BRASS));
            }
            sum += duration(i);
        }
        let done = rw * elapsed as f32 / total as f32;
        solid(rect(left, rail - 1., done, 2.), rgb(GOLD));
        diamond(left + done, rail, 8.5, rgb(GOLD));
        self.bar = rect(left, rail - 8., rw, 16.);
        self.hits.push((self.bar, Hit::Timeline));
        let y = h - 19.;
        let mut x = left;
        for (key, name, b) in [
            (
                "A",
                if p.paused {
                    local(lang, "播放", "Play", "再生")
                } else {
                    local(lang, "暂停", "Pause", "一時停止")
                },
                Button::A,
            ),
            ("B", local(lang, "菜单", "Menu", "メニュー"), Button::B),
            (
                "Start",
                local(lang, "目录", "Chapters", "目次"),
                Button::Start,
            ),
        ] {
            let keysize = f.width(key, 14.) + 11.;
            stroke(rect(x, y - 10., keysize, 20.), 1., rgba(GOLD, 170));
            f.center(key, x + keysize * 0.5, y, 14., rgb(GOLD));
            f.draw(name, x + keysize + 5., y, 15., rgb(MUTED));
            let width = keysize + f.width(name, 15.) + 19.;
            self.hits
                .push((rect(x - 2., y - 12., width - 6., 24.), Hit::Key(b)));
            x += width;
        }
        let mut right = w - left;
        let clock = format!("{} / {}", time(elapsed), time(total));
        f.right(&clock, right, y, 15., rgb(IVORY));
        right -= f.width(&clock, 15.) + 19.;
        let speed = speed(p.rate());
        for (item, key) in [
            (speed.as_str(), Button::Up),
            (
                if p.progress.muted {
                    local(lang, "静音", "Muted", "消音")
                } else {
                    labels::language(lang)
                },
                if p.progress.muted {
                    Button::Y
                } else {
                    Button::X
                },
            ),
        ] {
            let space = f.width(item, 15.);
            f.right(item, right, y, 15., rgb(GOLD));
            self.hits.push((
                rect(right - space - 5., y - 12., space + 10., 24.),
                Hit::Key(key),
            ));
            right -= space + 18.;
        }
    }

    fn choice(&mut self, p: &Player, d: Rectangle) {
        let lang = p.lang();
        let Some(choice) = p.choice() else { return };
        let choices = p.options();
        let f = &self.font;
        let width = d.width.min(740.) - 40.;
        let x = (self.w - width) * 0.5;
        let height = if choices.len() <= 3 { 40. } else { 35. };
        let start = p.cursor / 5 * 5;
        let count = (choices.len() - start).min(5);
        let q = tr(&choice.prompt, lang);
        let qsize = f.fit(q, 21., width - 10.).max(16.);
        let rows = f.caption(q, width - 10., qsize);
        let first = self.h - 46. - height * count as f32;
        let top = first - 20. - rows.len() as f32 * qsize * 1.1;
        gradient(
            rect(0., top - 70., self.w, 73.),
            rgba(NIGHT, 0),
            rgb(NIGHT),
            false,
        );
        solid(rect(0., top, self.w, self.h - top), rgb(NIGHT));
        let banner = local(lang, "故事分岔", "Your choice", "物語の分岐");
        solid(rect(d.x + 14., d.y + 13., 132., 28.), rgba(NIGHT, 218));
        f.center(banner, d.x + 80., d.y + 27., 16., rgb(GOLD));
        for (n, l) in rows.iter().enumerate() {
            let part: String = q.chars().skip(l.start).take(l.len()).collect();
            f.center(
                &part,
                self.w / 2.,
                top + qsize * (0.68 + n as f32 * 1.1),
                qsize,
                rgb(IVORY),
            );
        }
        for (j, o) in choices.iter().enumerate().skip(start).take(count) {
            let y = first + (j - start) as f32 * height;
            let focus = j == p.cursor;
            let r = rect(x, y, width, height - 5.);
            solid(r, rgb(if focus { GOLD } else { TEAL }));
            stroke(r, 1., if focus { rgb(IVORY) } else { rgba(GOLD, 90) });
            let col = rgb(if focus { INK } else { IVORY });
            let cy = y + (height - 5.) / 2.;
            f.draw(&format!("{:02}", j + 1), x + 11., cy, 14., col);
            let txt = tr(&o.label, lang);
            let size = f.fit(txt, 18., width - 80.);
            f.draw(txt, x + 41., cy, size, col);
            if focus {
                diamond(x + width - 20., cy, 8., col);
            }
            self.hits.push((r, Hit::Pick(j)));
        }
        if choices.len() > 1 && !choice.prop.is_empty() {
            // Match the stage's solitary prop or left actor + right prop.
            let center = if p.scene().cast.is_empty() {
                0.5
            } else {
                940. / 1280.
            };
            let r = rect(
                d.x + d.width * (center - 0.165),
                d.y + d.height * 0.20,
                d.width * 0.33,
                d.height * 0.44,
            );
            let r = rect(r.x, r.y, r.width, r.height.min((top - r.y).max(0.)));
            self.hits.push((r, Hit::Pick(0)));
        }
        self.footer(
            self.h - 22.,
            &[
                ("A", local(lang, "选择", "Choose", "選ぶ"), Button::A),
                (
                    "Select",
                    local(lang, "回到分岔", "Backtrack", "分岐へ戻る"),
                    Button::Select,
                ),
                ("B", local(lang, "菜单", "Menu", "メニュー"), Button::B),
            ],
        );
    }
    fn end(&mut self, p: &Player, d: Rectangle) {
        let lang = p.lang();
        let f = &self.font;
        let title = p
            .book
            .ending(p.index())
            .map(|e| tr(&e.title, lang))
            .unwrap_or_else(|| tr(&p.book.title, lang));
        let y = self.h - 148.;
        gradient(
            rect(0., y - 92., self.w, 136.),
            rgba(NIGHT, 0),
            rgb(NIGHT),
            false,
        );
        solid(rect(0., y + 44., self.w, self.h - y - 44.), rgb(NIGHT));
        let cx = self.w / 2.;
        f.center(
            local(lang, "全书完", "THE END", "おしまい"),
            cx,
            y,
            20.,
            rgb(GOLD),
        );
        f.center(
            title,
            cx,
            y + 37.,
            f.fit(title, 36., d.width - 52.),
            rgb(IVORY),
        );
        ornament(cx, y + 75., d.width * 0.45, rgb(BRASS));
        let label = if p.replay.is_some() {
            local(lang, "结局收藏", "Endings", "結末の記録")
        } else {
            local(lang, "重新阅读", "Read again", "もう一度")
        };
        let mut hints = vec![
            ("A", label, Button::A),
            ("B", local(lang, "菜单", "Menu", "メニュー"), Button::B),
        ];
        if !p.pos().trail.is_empty() {
            hints.push((
                "Select",
                local(lang, "重选分岔", "Backtrack", "分岐へ戻る"),
                Button::Select,
            ));
        }
        self.footer(self.h - 34., &hints);
    }

    fn sheet(&mut self, p: &Player) {
        let lang = p.lang();
        let title = match p.screen {
            Screen::Menu => local(lang, "阅读菜单", "Reading menu", "読書メニュー"),
            Screen::Books => local(lang, "书架", "Bookshelf", "本棚"),
            Screen::Chapters => local(lang, "章节与选段", "Chapters & passages", "目次と場面"),
            Screen::Gallery => local(lang, "结局收藏", "Collected endings", "結末の記録"),
            _ => local(lang, "操作说明", "Controls", "操作方法"),
        };
        let w = (self.w - 62.).min(675.);
        let h = (self.h - 68.).min(436.);
        let x = (self.w - w) / 2.;
        let top = (self.h - h - 32.) / 2.;
        solid(rect(0., 0., self.w, self.h), rgba(NIGHT, 184));
        solid(rect(x + 5., top + 6., w, h), rgba(0x011416, 150));
        solid(rect(x, top, w, h), rgb(PAPER));
        stroke(rect(x + 5., top + 5., w - 10., h - 10.), 1., rgb(0xcdba96));
        let f = &self.font;
        f.draw(title, x + 24., top + 30., 25., rgb(INK));
        let meta = match p.screen {
            Screen::Books => format!("{} / {}", p.cursor + 1, p.shelf.len()),
            Screen::Chapters => format!("{} / {}", p.cursor + 1, p.book.chapters.len()),
            Screen::Gallery => format!(
                "{} / {}",
                p.progress.completed.len(),
                p.book.routes.endings.len()
            ),
            _ => tr(&p.book.title, lang).to_owned(),
        };
        let max = w - f.width(title, 25.) - 86.;
        f.right(
            &meta,
            x + w - 24.,
            top + 30.,
            f.fit(&meta, 17., max),
            rgb(0x86522c),
        );
        line(
            xy(x + 22., top + 54.),
            xy(x + w - 22., top + 54.),
            1.,
            rgb(0xc7af88),
        );
        diamond(x + 21., top + 54., 6., rgb(BRASS));
        diamond(x + w - 21., top + 54., 6., rgb(BRASS));
        let y = top + 64.;
        let left = x + 17.;
        let width = w - 34.;
        let body = h - 80.;
        match p.screen {
            Screen::Menu => {
                let list = p.menu_items();
                let dy = (body / list.len() as f32).min(39.);
                for (i, entry) in list.iter().enumerate() {
                    let row = rect(left, y + i as f32 * dy, width, dy - 1.);
                    let mid = row.y + row.height * 0.5;
                    let on = p.cursor == i;
                    let (ink, em) = highlight(row, on);
                    let value = match entry {
                        Action::Resume => {
                            if p.pos().finished {
                                local(lang, "全书完", "The End", "おしまい").to_owned()
                            } else {
                                labels::chapter(
                                    lang,
                                    p.scene().chapter.min(p.book.chapters.len() - 1) + 1,
                                )
                            }
                        }
                        Action::Mode => labels::mode(lang, p.progress.interactive).to_owned(),
                        Action::Books => format!("{}", p.shelf.len()),
                        Action::Gallery => format!(
                            "{} / {}",
                            p.progress.completed.len(),
                            p.book.routes.endings.len()
                        ),
                        Action::Language => labels::language(lang).to_owned(),
                        Action::Speed => speed(p.rate()),
                        Action::Mute => labels::yes(lang, !p.progress.muted).to_owned(),
                        Action::Flow => labels::yes(lang, p.progress.continuous).to_owned(),
                        _ => ">".to_owned(),
                    };
                    f.label(
                        labels::action(lang, *entry),
                        row.x + 18.,
                        mid,
                        17.5,
                        width * 0.58,
                        ink,
                    );
                    f.right(&value, row.x + width - 14., mid, 16., em);
                    self.hits.push((row, Hit::Pick(i)));
                }
            }
            Screen::Guide => {
                for (i, (key, keyboard, list)) in labels::GUIDE.iter().enumerate() {
                    let mid = y + body * (0.5 + i as f32) / labels::GUIDE.len() as f32;
                    f.draw(key, left + 10., mid, 17., rgb(0x855026));
                    f.draw(keyboard, left + 84., mid, 16., rgb(GREY));
                    f.label(
                        local(lang, list[0], list[1], list[2]),
                        left + 230.,
                        mid,
                        17.,
                        width - 241.,
                        rgb(INK),
                    );
                }
            }
            Screen::Gallery | Screen::Chapters | Screen::Books => {
                let chapters = p.screen == Screen::Chapters;
                let len = if chapters {
                    p.book.chapters.len()
                } else if p.screen == Screen::Books {
                    p.shelf.len()
                } else {
                    p.book.routes.endings.len()
                };
                let start = p.cursor / PAGE * PAGE;
                let dy = (body - 45.) / PAGE as f32;
                for i in start..(start + PAGE).min(len) {
                    let row = rect(left, y + dy * (i - start) as f32, width, dy - 2.);
                    let mid = row.y + row.height * 0.5;
                    let on = i == p.cursor;
                    let (ink, em) = highlight(row, on);
                    f.draw(&format!("{:02}", i + 1), row.x + 14., mid, 18., em);
                    if chapters {
                        let ch = &p.book.chapters[i];
                        let name = tr(&ch.title, lang);
                        f.label(name, row.x + 54., mid - 8., 18., width - 150., ink);
                        f.label(
                            tr(&ch.place, lang),
                            row.x + 54.,
                            mid + 11.,
                            14.,
                            width - 150.,
                            if on { rgb(MUTED) } else { rgb(GREY) },
                        );
                        let last = p.book.scenes[ch.end - 1].passage;
                        let indicator = if on {
                            format!("<  {}/{}  >", p.chosen_passage, last)
                        } else {
                            time(
                                p.book.scenes[ch.start..ch.end]
                                    .iter()
                                    .map(|s| s.voice[lang].duration())
                                    .sum(),
                            )
                        };
                        f.right(&indicator, row.x + width - 12., mid, 16., em);
                    } else if p.screen == Screen::Books {
                        let entry = &p.shelf[i];
                        f.label(
                            tr(&entry.title, lang),
                            row.x + 54.,
                            mid,
                            19.,
                            width - 82.,
                            ink,
                        );
                    } else {
                        let end = &p.book.routes.endings[i];
                        let unlocked = p.progress.completed.contains(&end.id);
                        let name = if unlocked {
                            tr(&end.title, lang)
                        } else {
                            local(lang, "尚未抵达", "Undiscovered", "未発見")
                        };
                        f.label(name, row.x + 54., mid, 18., width - 158., ink);
                        if unlocked {
                            f.right(
                                local(lang, "重看", "Replay", "もう一度"),
                                row.x + width - 16.,
                                mid,
                                15.,
                                em,
                            )
                        } else if let Some(ch) = p.clue(&end.id) {
                            f.right(
                                &labels::chapter(lang, ch + 1),
                                row.x + width - 14.,
                                mid,
                                15.,
                                em,
                            );
                        } else {
                            diamond(row.x + width - 26., mid, 7., em)
                        }
                    }
                    self.hits.push((row, Hit::Pick(i)));
                }
                if chapters {
                    let ch = &p.book.chapters[p.cursor];
                    let line = p.book.scenes[ch.start..ch.end]
                        .iter()
                        .find(|s| s.passage == p.chosen_passage)
                        .unwrap_or(&p.book.scenes[ch.start]);
                    let snippet = tr(&line.text, lang);
                    let size = f.fit(snippet, 15., width - 15.).max(13.);
                    for (j, l) in f
                        .caption(snippet, width - 16., size)
                        .iter()
                        .take(2)
                        .enumerate()
                    {
                        let part = snippet
                            .chars()
                            .skip(l.start)
                            .take(l.len())
                            .collect::<String>();
                        f.center(
                            &part,
                            self.w / 2.,
                            y + body - 28. + j as f32 * 18.,
                            size,
                            rgb(GREY),
                        );
                    }
                } else {
                    ornament(self.w / 2., y + body - 21., width * 0.48, rgb(BRASS));
                }
            }
            _ => {}
        }
        let mut controls = vec![("B", local(lang, "返回", "Back", "戻る"), Button::B)];
        if p.screen != Screen::Guide {
            controls.push(("A", local(lang, "确认", "Confirm", "決定"), Button::A));
        }
        if matches!(p.screen, Screen::Chapters | Screen::Gallery)
            || p.screen == Screen::Books && p.shelf.len() > PAGE
        {
            controls.push(("L  R", local(lang, "翻页", "Pages", "ページ"), Button::R1));
            if p.screen == Screen::Chapters {
                controls.push((
                    "<  >",
                    local(lang, "选段", "Passage", "場面"),
                    Button::Right,
                ));
            }
        }
        self.footer(self.h - 23., &controls);
    }
}

fn highlight(row: Rectangle, on: bool) -> (Color, Color) {
    if on {
        solid(row, rgb(INK));
        solid(rect(row.x, row.y, 4., row.height), rgb(BRASS));
        (rgb(IVORY), rgb(GOLD))
    } else {
        (rgb(INK), rgb(0x82512e))
    }
}
