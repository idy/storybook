//! All typography and controls use the live screen aspect. The stage itself
//! remains 16:9; on 4:3 a dedicated reading strip fits below the illustration.
mod decisions;
mod reading;
mod sheets;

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
    // Preserve fractional bounds at desktop scales so stacked fades meet.
    unsafe {
        if horizontal {
            rl::DrawRectangleGradientEx(r, a, a, b, b)
        } else {
            rl::DrawRectangleGradientEx(r, a, b, b, a)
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
    captions: reading::Captions,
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
            captions: reading::Captions::default(),
        }
    }
    pub fn resize(&mut self) {
        let (w, h) = unsafe {
            (
                rl::GetScreenWidth().max(1) as f32,
                rl::GetScreenHeight().max(1) as f32,
            )
        };
        self.zoom = (w / 640.).min(h / 480.);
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
                    if p.screen == Screen::Chapters && p.cursor != *i {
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
        let reserve = if p.screen == Screen::Cover { 120. } else { 70. };
        let width = w.min((h - reserve) * 16. / 9.);
        let height = width * 9. / 16.;
        let top = ((h - height - 120.) * 0.5).max(0.);
        let mut d = rect((w - width) / 2., top, width, height);
        if p.screen == Screen::Reading && p.pos().waiting && p.options().len() >= 3 {
            d.y -= 29.;
        }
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
        let f = &self.font;
        let left = d.x + 29.;
        let panel = d.width * 0.49;
        let base = d.y;
        let bottom = self.h - 140.;
        let tall = (bottom - d.y - 340.).max(0.) * 0.5;
        gradient(
            rect(d.x, d.y, d.width * 0.75, d.height),
            rgba(NIGHT, 246),
            rgba(NIGHT, 0),
            true,
        );
        gradient(
            rect(d.x, d.y, d.width * 0.58, d.height),
            rgba(NIGHT, 170),
            rgba(NIGHT, 0),
            true,
        );
        stroke(
            rect(
                d.x + 9.,
                base + 9.,
                d.width - 18.,
                (bottom - base).min(d.height) - 18.,
            ),
            1.6,
            rgba(GOLD, 154),
        );
        let y = base + tall;
        lantern(left + 13., y + 44.);
        f.draw(
            local(lang, "剪影戏", "Shadow Theatre", "影絵劇"),
            left + 40.,
            y + 44.,
            26.,
            rgb(GOLD),
        );

        let title = tr(&p.book.title, lang);
        let title_font = &self.title_font;
        let mut size = if lang == "en" { 37. } else { 60. };
        let mut rows = title_font.caption(title, panel, size);
        while rows.len() > 2 && size > 21. {
            size -= 1.;
            rows = title_font.caption(title, panel, size)
        }
        for (i, range) in rows.iter().enumerate() {
            let part = slice(title, range);
            let cy = y + 119. + (i as f32 - (rows.len() as f32 - 1.) / 2.) * size * 1.14;
            title_font.draw(&part, left + 1., cy + 3., size, rgba(NIGHT, 210));
            title_font.draw(&part, left, cy, size, rgb(IVORY));
        }
        let by = tr(&p.book.author, lang);
        f.label(by, left, y + 179., 22., panel, rgb(IVORY));

        let resume = p.index() != 0 || p.pos().at_ms != 0;
        let label = if p.pos().finished {
            local(lang, "查看结局", "View ending", "結末を見る")
        } else if resume {
            local(lang, "继续阅读", "Continue", "つづきから")
        } else {
            local(lang, "开始阅读", "Begin", "読み始める")
        };
        let start = rect(left, y + 212., (f.width(label, 30.) + 96.).min(panel), 64.);
        rounded(
            rect(start.x, start.y + 4., start.width, start.height),
            16.,
            rgb(BRASS),
        );
        rounded(start, 16., rgb(GOLD));
        let cy = start.y + 32.;
        rounded(rect(left + 11., cy - 23., 46., 46.), 23., rgb(INK));
        f.center("A", left + 34., cy, 31., rgb(GOLD));
        f.label(label, left + 71., cy, 30., start.width - 85., rgb(INK));
        if resume && !p.pos().finished {
            let tag = if let Some(ch) = p.book.chapters.get(p.scene().chapter) {
                format!(
                    "{} · {}",
                    labels::chapter(lang, p.scene().chapter + 1),
                    tr(&ch.title, lang)
                )
            } else {
                local(lang, "尾声", "Finale", "結末").to_owned()
            };
            f.label(&tag, left, y + 304., 22., panel, rgb(IVORY));
        }
        self.hits.push((d, Hit::Key(Button::A)));

        let mid = bottom + 35.;
        solid(rect(0., bottom, self.w, 70.), rgb(0x0a282d));
        if p.book.routes.choices.is_empty() {
            f.center(labels::mode(lang, false), self.w / 2., mid, 26., rgb(GOLD));
        } else {
            let start = self.w / 2. - 252.;
            keycap(start + 36., mid, "LR", f);
            self.hits
                .push((rect(start, bottom, 82., 70.), Hit::Key(Button::Right)));
            for (branch, dx) in [(false, 86.), (true, 299.)] {
                let r = rect(start + dx, mid - 25., 204., 50.);
                let on = p.progress.interactive == branch;
                if on {
                    rounded(r, 11., rgb(GOLD));
                    rounded(rect(r.x + 2., r.y + 2., 200., 46.), 9., rgb(0x254a45));
                    line(xy(r.x + 17., mid), xy(r.x + 23., mid + 6.), 3., rgb(GOLD));
                    line(
                        xy(r.x + 23., mid + 6.),
                        xy(r.x + 36., mid - 7.),
                        3.,
                        rgb(GOLD),
                    );
                }
                let label = labels::mode(lang, branch);
                f.center(
                    label,
                    r.x + 102. + if on { 13. } else { 0. },
                    mid,
                    f.fit(label, 26., 153.),
                    rgb(if on { GOLD } else { IVORY }),
                );
                self.hits.push((r, Hit::Mode(branch)))
            }
        }
        self.footer(&[
            ("B", local(lang, "菜单", "Menu", "メニュー"), Button::B),
            ("X", local(lang, "语言", "Language", "言語"), Button::X),
            (
                "START",
                local(lang, "目录", "Chapters", "目次"),
                Button::Start,
            ),
        ]);
    }

    fn footer(&mut self, items: &[(&str, &str, Button)]) {
        let y = self.h - 70.;
        let f = &self.font;
        solid(rect(0., y, self.w, 70.), rgb(0x061d24));
        if !items.is_empty() {
            let pad = 12.;
            let width = self.w.min(820.) - 12.;
            let fixed = items
                .iter()
                .map(|(k, _, _)| key_width(k) + pad)
                .sum::<f32>();
            let units = items
                .iter()
                .map(|(_, name, _)| f.width(name, 1.))
                .sum::<f32>();
            let size = 28_f32.min((width - fixed - items.len() as f32 * 22.) / units.max(1.));
            let extra = (width - fixed - size * units) / items.len() as f32;
            let mut x = (self.w - width) / 2.;
            for (i, &(key, label, button)) in items.iter().enumerate() {
                let kw = key_width(key);
                let group = kw + pad + f.width(label, size) + extra;
                let cx = x + (extra + kw) / 2.;
                let center = y + 35.;
                if i > 0 {
                    solid(rect(x - 1., center - 16., 2., 32.), rgb(0x304b4d));
                }
                keycap(cx, center, key, f);
                f.draw(label, cx + kw / 2. + pad, center, size, rgb(IVORY));
                let prev = match key {
                    "UD" => Some(Button::Up),
                    "LR" => Some(Button::Left),
                    _ => None,
                };
                let left = if let Some(neg) = prev {
                    self.hits.push((rect(x, y, cx - x, 70.), Hit::Key(neg)));
                    cx
                } else {
                    x
                };
                self.hits
                    .push((rect(left, y, x + group - left, 70.), Hit::Key(button)));
                x += group
            }
        }
    }
}

fn slice(text: &str, range: &std::ops::Range<usize>) -> String {
    text.chars().skip(range.start).take(range.len()).collect()
}
fn rounded(r: Rectangle, radius: f32, c: Color) {
    let ratio = (2. * radius / r.width.min(r.height)).min(1.);
    unsafe { rl::DrawRectangleRounded(r, ratio, 8, c) }
}
fn pointer(cx: f32, cy: f32, size: f32, c: Color) {
    unsafe {
        rl::DrawTriangle(
            xy(cx - size * 0.38, cy - size / 2.),
            xy(cx - size * 0.38, cy + size / 2.),
            xy(cx + size * 0.42, cy),
            c,
        )
    }
}
fn key_width(key: &str) -> f32 {
    match key {
        "UD" | "LR" => 72.,
        "START" => 94.,
        "SELECT" => 105.,
        _ => 46.,
    }
}
fn keycap(cx: f32, cy: f32, key: &str, font: &Font) {
    let width = key_width(key);
    let round = width == 46.;
    let height = if round { 46. } else { 42. };
    let radius = if round { 23. } else { 12. };
    let col = match key {
        "A" => 0xffcf71,
        "B" => 0xa8e3d8,
        "X" => 0xa5d8fc,
        "Y" => 0xf6bab2,
        _ => 0xf5ebd4,
    };
    let r = rect(cx - width / 2., cy - height / 2., width, height);
    rounded(r, radius, rgb(col));
    rounded(r, radius, rgba(INK, 49));
    rounded(rect(r.x, r.y, width, height - 3.), radius, rgb(col));
    if key == "UD" {
        for d in [-1., 1.] {
            let x = cx + 8. * d;
            let tip = cy + 10. * d - 1.;
            line(xy(x, cy - 11. * d - 1.), xy(x, tip), 3.4, rgb(INK));
            for side in [-1., 1.] {
                line(
                    xy(x - side * 7., tip - d * 7.),
                    xy(x + side, tip + d),
                    3.4,
                    rgb(INK),
                );
            }
        }
    } else if key == "LR" {
        let y = cy - 1.;
        line(xy(cx - 13., y), xy(cx + 13., y), 3.6, rgb(INK));
        for d in [-1., 1.] {
            for side in [-1., 1.] {
                line(
                    xy(cx + d * 6., y + side * 8.),
                    xy(cx + d * 14., y - side),
                    3.6,
                    rgb(INK),
                );
            }
        }
    } else {
        font.center(
            key,
            cx,
            cy - 1.,
            font.fit(key, if round { 31. } else { 21. }, width - 10.),
            rgb(0x09282d),
        );
    }
}
fn lantern(cx: f32, cy: f32) {
    let c = rgb(GOLD);
    for dir in [-1., 1.] {
        line(
            xy(cx + dir * 7., cy - 9.),
            xy(cx + dir * 10., cy - 4.),
            2.6,
            c,
        );
        line(
            xy(cx + dir * 9., cy - 4.),
            xy(cx + dir * 6., cy + 8.),
            2.6,
            c,
        );
        line(xy(cx + dir * 5., cy - 9.), xy(cx, cy - 14.), 2.6, c)
    }
    for (offset, dx) in [(-9., 8.), (-4., 12.), (8., 7.), (12., 8.)] {
        line(xy(cx - dx, cy + offset), xy(cx + dx, cy + offset), 2.5, c);
    }
    line(xy(cx, cy - 1.), xy(cx, cy + 5.), 3., c)
}
