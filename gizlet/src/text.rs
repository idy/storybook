//! One glyph atlas for every book language. The draw path uses the same
//! advances as line breaking and highlighting, including after a resize.
use crate::book::{Book, Localized, ShelfEntry};
use raylib_sys as rl;
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    path::Path,
};

pub fn alphabet(book: &Book, shelf: &[ShelfEntry]) -> BTreeSet<char> {
    let mut chars: BTreeSet<_> = (' '..='~').collect();
    for lit in [
        include_str!("ui.rs"),
        include_str!("ui/sheets.rs"),
        include_str!("ui/decisions.rs"),
        include_str!("ui/reading.rs"),
        include_str!("labels.rs"),
    ] {
        chars.extend(lit.chars().filter(|c| !c.is_ascii()));
    }
    chars.insert('一');
    let mut add = |v: &Localized| {
        chars.extend(
            v.values()
                .flat_map(|s| s.chars())
                .filter(|c| !c.is_control()),
        );
    };
    for entry in shelf {
        add(&entry.title)
    }
    add(&book.title);
    add(&book.author);
    for c in &book.chapters {
        add(&c.title);
        add(&c.place)
    }
    for scene in &book.scenes {
        add(&scene.text)
    }
    for name in book.speakers.values() {
        add(name)
    }
    for ch in &book.routes.choices {
        add(&ch.prompt);
        for opt in &ch.options {
            add(&opt.label)
        }
    }
    for end in &book.routes.endings {
        add(&end.title)
    }
    chars
}

#[derive(Clone, Copy)]
struct Glyph {
    src: rl::Rectangle,
    dx: f32,
    dy: f32,
    advance: f32,
}

pub struct Font {
    font: rl::Font,
    map: BTreeMap<char, Glyph>,
    middle: f32,
    em: f32,
}

impl Font {
    pub fn load(app: &Path, book: &Book, shelf: &[ShelfEntry]) -> Result<(Self, Self), String> {
        let source = std::env::var_os("GIZLET_FONT_DIR")
            .map(std::path::PathBuf::from)
            .map(|d| d.join("GizletSans-Bold.ttf"))
            .filter(|f| f.is_file())
            .unwrap_or_else(|| app.join("assets/fonts/GizletSans-Bold.ttf"));
        let data = std::fs::read(&source).map_err(|e| format!("{}: {e}", source.display()))?;
        let codes: Vec<_> = alphabet(book, shelf)
            .into_iter()
            .map(|c| c as i32)
            .collect();
        let px = if codes.len() > 2500 { 32 } else { 46 };
        let title_codes: BTreeSet<_> = "M? 一"
            .chars()
            .chain(book.title.values().flat_map(|s| s.chars()))
            .map(|c| c as i32)
            .collect();
        let title = Self::make(&data, &title_codes.into_iter().collect::<Vec<_>>(), 120)?;
        Ok((Self::make(&data, &codes, px)?, title))
    }
    fn make(data: &[u8], codes: &[i32], px: i32) -> Result<Self, String> {
        unsafe {
            let font = rl::LoadFontFromMemory(
                c".ttf".as_ptr(),
                data.as_ptr(),
                data.len() as i32,
                px,
                codes.as_ptr(),
                codes.len() as i32,
            );
            if font.texture.id == 0
                || font.glyphCount != codes.len() as i32
                || font.glyphs.is_null()
                || font.recs.is_null()
            {
                return Err("Could not prepare the Gizlet Sans glyph atlas".into());
            }
            rl::SetTextureFilter(
                font.texture,
                rl::TextureFilter::TEXTURE_FILTER_BILINEAR as i32,
            );
            let mut map = BTreeMap::new();
            let pad = font.glyphPadding as f32;
            for i in 0..codes.len() {
                let g = &*font.glyphs.add(i);
                let r = *font.recs.add(i);
                if let Some(ch) = char::from_u32(g.value as u32) {
                    let src = rl::Rectangle {
                        x: r.x - pad,
                        y: r.y - pad,
                        width: r.width + 2. * pad,
                        height: r.height + 2. * pad,
                    };
                    map.insert(
                        ch,
                        Glyph {
                            src,
                            dx: g.offsetX as f32 - pad,
                            dy: g.offsetY as f32 - pad,
                            advance: if g.advanceX > 0 {
                                g.advanceX as f32
                            } else {
                                r.width
                            },
                        },
                    );
                }
            }
            let cap = map[&'M'];
            let middle = cap.dy + cap.src.height / 2.;
            // raylib normalizes to ascent + descent. Use a full-width advance
            // as the em so a 34px subtitle actually occupies 34px per ideograph.
            let em = map[&'一'].advance.max(1.);
            Ok(Self {
                font,
                map,
                middle,
                em,
            })
        }
    }
    fn glyph(&self, ch: char) -> Glyph {
        self.map.get(&ch).copied().unwrap_or(self.map[&'?'])
    }
    pub fn width(&self, s: &str, size: f32) -> f32 {
        s.chars().map(|c| self.glyph(c).advance).sum::<f32>() * size / self.em
    }
    pub fn fit(&self, s: &str, size: f32, max: f32) -> f32 {
        size.min(max / self.width(s, 1.).max(0.01))
    }
    pub fn draw(&self, s: &str, x: f32, y: f32, size: f32, col: rl::Color) {
        let k = size / self.em;
        let mut pen = x;
        for ch in s.chars() {
            let g = self.glyph(ch);
            if !ch.is_whitespace() {
                let dest = rl::Rectangle {
                    x: pen + g.dx * k,
                    y: y + (g.dy - self.middle) * k,
                    width: g.src.width * k,
                    height: g.src.height * k,
                };
                unsafe {
                    rl::DrawTexturePro(
                        self.font.texture,
                        g.src,
                        dest,
                        rl::Vector2 { x: 0., y: 0. },
                        0.,
                        col,
                    )
                }
            }
            pen += g.advance * k;
        }
    }
    pub fn center(&self, s: &str, middle: f32, y: f32, size: f32, col: rl::Color) {
        self.draw(s, middle - self.width(s, size) * 0.5, y, size, col)
    }
    pub fn right(&self, s: &str, x: f32, y: f32, size: f32, col: rl::Color) {
        self.draw(s, x - self.width(s, size), y, size, col)
    }
    pub fn label(&self, s: &str, x: f32, y: f32, size: f32, max: f32, col: rl::Color) {
        self.draw(s, x, y, self.fit(s, size, max), col)
    }
    pub fn caption(&self, s: &str, max: f32, size: f32) -> Vec<Range<usize>> {
        self.spoken_lines(s, max, size, &[])
    }

    pub fn spoken_lines(
        &self,
        s: &str,
        max: f32,
        size: f32,
        words: &[[u32; 4]],
    ) -> Vec<Range<usize>> {
        let scale = size / self.em;
        wrap(s, max, words, |c| self.glyph(c).advance * scale)
    }
}

fn wrap(s: &str, max: f32, words: &[[u32; 4]], measure: impl Fn(char) -> f32) -> Vec<Range<usize>> {
    let chars: Vec<_> = s.chars().collect();
    let mut widths = vec![0.];
    for &ch in &chars {
        widths.push(widths.last().unwrap() + measure(ch));
    }
    // A timed word must be visible in full even at a page boundary. Only
    // allow a hard break for a single token wider than the entire stage.
    let breaks: Vec<_> = (0..chars.len())
        .map(|i| {
            i > 0
                && allow_break(chars[i - 1], chars[i])
                && !words
                    .iter()
                    .any(|&[a, b, _, _]| (a as usize) < i && i < b as usize)
        })
        .collect();
    let mut result = Vec::new();
    let mut start = 0;
    while start < chars.len() {
        let limit = widths
            .partition_point(|w| *w <= widths[start] + max + 0.01)
            .saturating_sub(1)
            .max(start + 1);
        let mut end = if limit == chars.len() {
            limit
        } else {
            (start + 1..=limit)
                .rev()
                .find(|&i| breaks[i])
                .unwrap_or(limit)
        };
        // Avoid stranding one character or one short word on the last line.
        if !words.is_empty()
            && limit < chars.len()
            && widths[chars.len()] - widths[end] < max * 0.45
        {
            let target = (widths[chars.len()] + widths[start]) * 0.5;
            if let Some(cut) = (start + 1..=end)
                .filter(|&i| breaks[i] && widths[chars.len()] - widths[i] <= max)
                .min_by(|&i, &j| {
                    (widths[i] - target)
                        .abs()
                        .total_cmp(&(widths[j] - target).abs())
                })
            {
                end = cut
            }
        }
        let mut trimmed = end;
        while trimmed > start && chars[trimmed - 1].is_whitespace() {
            trimmed -= 1;
        }
        if trimmed > start {
            result.push(start..trimmed)
        }
        start = end;
        while start < chars.len() && chars[start].is_whitespace() {
            start += 1
        }
    }
    result
}

fn allow_break(previous: char, current: char) -> bool {
    if previous.is_whitespace() {
        return true;
    }
    if "。、，！？）」』）…：；・.?!,".contains(current) || "「『（".contains(previous)
    {
        return false;
    }
    (previous as u32 >= 0x2e80) || (current as u32 >= 0x2e80)
}

impl Drop for Font {
    fn drop(&mut self) {
        unsafe { rl::UnloadFont(self.font) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_spoken_word_fits_an_unbroken_line_on_the_handheld() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let data = std::fs::read(root.join("assets/fonts/GizletSans-Bold.ttf")).unwrap();
        let face = ttf_parser::Face::parse(&data, 0).unwrap();
        for id in ["verne", "tide"] {
            let book = Book::load(&root.join("data").join(id)).unwrap();
            for scene in &book.scenes {
                for (lang, voice) in &scene.voice {
                    let text = &scene.text[lang];
                    let size = match lang.as_str() {
                        "en" => 30.,
                        "ja" => 32.,
                        _ => 34.,
                    };
                    let measure = |c| {
                        let g = face.glyph_index(c).unwrap();
                        size * f32::from(face.glyph_hor_advance(g).unwrap())
                            / f32::from(face.units_per_em())
                    };
                    let lines = wrap(text, 600., &voice.words, measure);
                    for line in &lines {
                        let width = text
                            .chars()
                            .skip(line.start)
                            .take(line.len())
                            .map(measure)
                            .sum::<f32>();
                        assert!(width <= 600.01, "{} {lang} {width}", scene.id);
                    }
                    for &[begin, end, _, _] in &voice.words {
                        assert!(
                            lines
                                .iter()
                                .any(|r| r.start <= begin as usize && r.end >= end as usize),
                            "{} {lang} {begin}..{end} missing from {lines:?}",
                            scene.id
                        );
                    }
                }
            }
        }
    }
}
