//! Keep both the word highlight and the visible page on the narration clock.
use super::*;
use crate::book::Voice;
use std::ops::Range;

#[derive(Default)]
pub(super) struct Captions {
    scene: usize,
    lang: String,
    width: f32,
    rows: Vec<Range<usize>>,
}

impl Captions {
    fn page(&mut self, p: &Player, font: &Font, width: f32, size: f32) -> &[Range<usize>] {
        if self.scene != p.index() || self.lang != p.lang() || self.width != width {
            self.scene = p.index();
            self.lang = p.lang().to_owned();
            self.width = width;
            self.rows =
                font.spoken_lines(tr(&p.scene().text, p.lang()), width, size, &p.voice().words);
        }
        let start = page_start(&self.rows, p.voice(), p.pos().at_ms);
        &self.rows[start..(start + 2).min(self.rows.len())]
    }
}

// During pauses between words, keep the last page until the next cue.
// Seeking back and changing language do not depend on any previous frame.
fn page_start(rows: &[Range<usize>], voice: &Voice, at: u32) -> usize {
    let count = voice.words.partition_point(|w| w[2] <= at);
    if count == 0 {
        return 0;
    }
    let at_char = voice.words[count - 1][0] as usize;
    let line = rows
        .partition_point(|r| r.start <= at_char)
        .saturating_sub(1);
    line / 2 * 2
}

fn book_icon(x: f32, y: f32) {
    for sign in [-1., 1.] {
        let pt = |u: f32, v: f32| xy(x + sign * u, y + v);
        let c = rgb(GOLD);
        line(pt(0., 10.), pt(0., -8.), 2., c);
        for v in [-8., 10.] {
            line(pt(0., v), pt(6., v - 2.), 2., c);
            line(pt(6., v - 2.), pt(12., v - 1.), 2., c);
        }
        line(pt(12., -10.), pt(12., 10.), 2., c);
    }
}

impl Ui {
    pub(super) fn reading(&mut self, p: &Player, d: Rectangle) {
        let f = &self.font;
        let lang = p.lang();
        let s = p.scene();
        let range = p.book.chapter_range(p.index());
        let duration = |i: usize| p.book.scenes[i].voice[lang].duration();
        let elapsed = (range.start..p.index()).map(duration).sum::<u32>() + p.pos().at_ms;
        let total = range.map(duration).sum::<u32>().max(1);
        let left = d.x + 20.;
        let width = d.width - 40.;
        let cx = self.w / 2.;
        self.hits.push((d, Hit::Key(Button::A)));
        if p.paused {
            let y = d.y + 33.;
            solid(rect(d.x, d.y, d.width, 66.), rgb(NIGHT));
            solid(rect(d.x, d.y + 65., d.width, 1.5), rgb(BRASS));
            for x in [left, left + 13.] {
                rounded(rect(x, y - 11., 8., 22.), 2., rgb(GOLD));
            }
            f.draw(
                local(lang, "已暂停", "Paused", "一時停止"),
                left + 32.,
                y,
                29.,
                rgb(GOLD),
            );
            let clock = format!("{} / {}", time(elapsed), time(total));
            let right = left + width;
            f.right(&clock, right, y, 24., rgb(IVORY));
            let sep = right - f.width(&clock, 24.) - 24.;
            solid(rect(sep, y - 12., 2., 24.), rgb(MUTED));
            let status = if p.progress.muted {
                local(lang, "静音", "Muted", "消音")
            } else {
                labels::language(lang)
            };
            f.right(
                &format!("{} · {}", status, speed(p.rate())),
                sep - 24.,
                y,
                24.,
                rgb(IVORY),
            );
        } else {
            let (chapter, tag) = if let Some(ch) = p.book.chapters.get(s.chapter) {
                let n = s.chapter + 1;
                let tag = if lang == "en" {
                    format!("Ch. {n}")
                } else {
                    labels::chapter(lang, n)
                };
                (tr(&ch.title, lang), tag)
            } else {
                let ending = &p.book.routes.endings[s.chapter - p.book.chapters.len()];
                (
                    tr(&ending.title, lang),
                    local(lang, "尾声", "Finale", "結末").to_owned(),
                )
            };
            let y = d.y + 29.;
            gradient(
                rect(d.x, d.y, d.width, 67.),
                rgba(NIGHT, 235),
                rgba(NIGHT, 0),
                false,
            );
            book_icon(left + 13., y);
            f.draw(&tag, left + 36., y, 23., rgb(GOLD));
            let sep = left + 50. + f.width(&tag, 23.);
            solid(rect(sep, y - 11., 2., 22.), rgba(IVORY, 147));
            let muted = if p.progress.muted {
                local(lang, "静音", "Muted", "消音")
            } else {
                ""
            };
            let available = left + width - sep - 28. - f.width(muted, 21.);
            f.label(chapter, sep + 15., y, 24., available, rgb(IVORY));
            f.right(muted, left + width, y, 21., rgb(GOLD));
        }

        if p.transition.is_none() {
            let (size, pitch) = match lang {
                "en" => (30., 39.),
                "ja" => (32., 43.),
                _ => (34., 45.),
            };
            let rows = self.captions.page(p, f, width, size);
            let base = self.h - 112.;
            let first = base - rows.len().saturating_sub(1) as f32 * pitch;
            let name_y = first - pitch / 2. - 20.;
            gradient(
                rect(d.x, name_y - 77., d.width, 91.),
                rgba(NIGHT, 0),
                rgb(NIGHT),
                false,
            );
            solid(
                rect(d.x, name_y + 14., d.width, self.h - name_y - 14.),
                rgb(NIGHT),
            );
            let name = p
                .book
                .speakers
                .get(&s.speaker)
                .map(|t| tr(t, lang))
                .unwrap_or(&s.speaker);
            if !name.is_empty() {
                let sz = f.fit(name, 22., width - 155.);
                f.center(name, cx, name_y, sz, rgb(GOLD));
                let half = f.width(name, sz) / 2. + 14.;
                for side in [-1., 1.] {
                    let x = cx + half * side;
                    let a = rgba(GOLD, 0);
                    let b = rgba(GOLD, 212);
                    let (l, r) = if side < 0. { (a, b) } else { (b, a) };
                    gradient(
                        rect(x.min(x + 60. * side), name_y - 1., 60., 2.),
                        l,
                        r,
                        true,
                    );
                }
            }
            let text = tr(&s.text, lang);
            let active = p.voice().highlight(p.pos().at_ms);
            for (j, r) in rows.iter().enumerate() {
                let label = slice(text, r);
                let x = cx - f.width(&label, size) / 2.;
                let y = first + j as f32 * pitch;
                f.draw(&label, x, y, size, rgb(IVORY));
                if let Some(mark) = &active {
                    let start = mark.start.max(r.start);
                    let end = mark.end.min(r.end);
                    if start < end {
                        let prefix = slice(text, &(r.start..start));
                        let word = slice(text, &(start..end));
                        let pos = x + f.width(&prefix, size);
                        rounded(
                            rect(pos, y - size * 0.60, f.width(&word, size), size * 1.20),
                            5.,
                            rgb(GOLD),
                        );
                        f.draw(&word, pos, y, size, rgb(NIGHT));
                    }
                }
            }
        }
        let rail = self.h - 72.;
        let done = width * (elapsed as f32 / total as f32).min(1.);
        self.bar = rect(left, rail - 10., width, 20.);
        self.footer(&[
            (
                "A",
                if p.paused {
                    local(lang, "继续", "Play", "再生")
                } else {
                    local(lang, "暂停", "Pause", "一時停止")
                },
                Button::A,
            ),
            ("B", local(lang, "菜单", "Menu", "メニュー"), Button::B),
            (
                "START",
                local(lang, "目录", "Chapters", "目次"),
                Button::Start,
            ),
        ]);
        solid(rect(left, rail - 2.5, width, 5.), rgb(0x38545a));
        solid(rect(left, rail - 2.5, done, 5.), rgb(GOLD));
        diamond(left + done, rail, 10., rgb(GOLD));
        self.hits.push((self.bar, Hit::Timeline));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn page_tracks_cue_and_preserves_the_gap_on_a_seek() {
        let rows = [0..5, 6..12, 13..18, 19..27, 28..35];
        let v = Voice {
            file: String::new(),
            start_ms: 2500,
            end_ms: 4050,
            words: vec![
                [0, 5, 80, 300],
                [6, 12, 300, 670],
                [13, 18, 790, 900],
                [19, 27, 910, 1210],
                [28, 35, 1270, 1500],
            ],
        };
        for (ms, row) in [(0, 0), (789, 0), (790, 2), (1510, 4), (1190, 2), (200, 0)] {
            assert_eq!(page_start(&rows, &v, ms), row);
        }
    }
}
