use super::*;

fn fork(cx: f32, cy: f32) {
    let c = rgb(GOLD);
    line(xy(cx, cy + 11.), xy(cx, cy + 2.), 2.6, c);
    for side in [-1., 1.] {
        let x = cx + side * 9.;
        let tip = xy(x, cy - 9.);
        line(xy(cx, cy + 3.), xy(x, cy - 3.), 2.6, c);
        line(xy(x, cy - 2.), tip, 2.6, c);
        for dx in [-4., 4.] {
            line(xy(x + dx, cy - 5.), tip, 2.6, c);
        }
    }
}

fn option(row: Rectangle, selected: bool) {
    let cx = row.x + 33.;
    let cy = row.y + row.height / 2.;
    if selected {
        rounded(
            rect(row.x, row.y + 3., row.width, row.height),
            12.,
            rgb(0x966124),
        );
    }
    rounded(row, 12., rgb(if selected { 0xffe6ab } else { 0x588181 }));
    rounded(
        rect(row.x + 2., row.y + 2., row.width - 4., row.height - 4.),
        10.,
        rgb(if selected { 0xffd17c } else { TEAL }),
    );
    if selected {
        pointer(cx, cy, 19., rgb(INK));
    } else {
        rounded(rect(cx - 9.5, cy - 9.5, 19., 19.), 9.5, rgb(MUTED));
        rounded(rect(cx - 6.5, cy - 6.5, 13., 13.), 6.5, rgb(TEAL));
    }
}

/// Prefer a complete clause on each line when the translation allows it.
fn prompt_lines(f: &Font, text: &str, width: f32, size: f32) -> Vec<std::ops::Range<usize>> {
    let mut lines = f.caption(text, width + 0.1, size);
    if lines.len() != 2 {
        return lines;
    }
    let split = text
        .match_indices(['。', '、', '，', '？', '！', '.', ',', '?', '!', ':'])
        .map(|(i, ch)| text.split_at(i + ch.len()))
        .map(|(a, b)| (a, b.trim_start()))
        .filter(|(a, b)| !b.is_empty() && f.width(a, size) <= width && f.width(b, size) <= width)
        .min_by_key(|(a, b)| a.len().abs_diff(b.len()));
    if let Some((left, right)) = split {
        let end = text.chars().count();
        return vec![0..left.chars().count(), end - right.chars().count()..end];
    }
    let target = f.width(text, size) * 0.5 + size * 2.;
    if target < width {
        let balanced = f.caption(text, target, size);
        if balanced.len() == 2 {
            lines = balanced;
        }
    }
    lines
}

impl Ui {
    pub(super) fn choice(&mut self, p: &Player, d: Rectangle) {
        let Some(choice) = p.choice() else { return };
        let lang = p.lang();
        let options = p.options();
        let f = &self.font;
        let cx = self.w / 2.;
        let width = d.width.min(800.) - 42.;
        let x = cx - width / 2.;
        let start = p.cursor / 3 * 3;
        let count = options.len().saturating_sub(start).min(3);
        let triple = count == 3;
        let gap = if triple { 7. } else { 9. };
        let bottom = self.h - 70. - if triple { 9. } else { 12. };
        let first = bottom - (54. + gap) * count as f32 + gap;

        let banner = local(lang, "轮到你选了", "Your turn", "選んでみよう");
        let y = d.y.max(0.);
        gradient(
            rect(d.x, y, d.width, 43.),
            rgba(NIGHT, 242),
            rgba(NIGHT, 160),
            false,
        );
        gradient(
            rect(d.x, y + 43., d.width, 15.),
            rgba(NIGHT, 160),
            rgba(NIGHT, 0),
            false,
        );
        let left = if triple {
            cx - (35. + f.width(banner, 23.)) / 2.
        } else {
            d.x + 20.
        };
        fork(left + 13., y + 29.);
        f.draw(banner, left + 35., y + 29., 23., rgb(GOLD));

        // Keep the answer keys fixed. Longer translations grow upward and
        // break near the middle, avoiding a tiny last line for a single word.
        let prompt = tr(&choice.prompt, lang);
        let fit = f.fit(prompt, 28., width);
        let size = if fit >= 24. { fit } else { 28. };
        let lines = prompt_lines(f, prompt, width, size);
        let top = first - 17. - lines.len() as f32 * 35.;
        let shade = if triple { 47. } else { 62. };
        gradient(
            rect(0., top - shade, self.w, shade),
            rgba(NIGHT, 0),
            rgb(NIGHT),
            false,
        );
        solid(rect(0., top, self.w, self.h - top), rgb(NIGHT));
        for (i, range) in lines.iter().enumerate() {
            let part = slice(prompt, range);
            f.center(&part, cx, top + 19. + i as f32 * 35., size, rgb(IVORY));
        }

        for (j, item) in options.iter().enumerate().skip(start).take(count) {
            let y = first + (j - start) as f32 * (54. + gap);
            let row = rect(x, y, width, 54.);
            let selected = p.cursor == j;
            option(row, selected);
            f.label(
                tr(&item.label, lang),
                x + 62.,
                y + 27.,
                28.,
                width - 80.,
                rgb(if selected { INK } else { IVORY }),
            );
            self.hits.push((row, Hit::Pick(j)));
        }

        if options.len() > 1 && !choice.prop.is_empty() {
            // The stage shows the first option's prop beside the left actor,
            // or in the center if no actor is on stage. Clip at the question.
            let center = if p.scene().cast.is_empty() {
                0.5
            } else {
                940. / 1280.
            };
            let y = d.y + d.height * 0.20;
            let r = rect(
                d.x + d.width * (center - 0.165),
                y,
                d.width * 0.33,
                (d.height * 0.44).min((top - y).max(0.)),
            );
            self.hits.push((r, Hit::Pick(0)));
        }
        self.footer(&[
            ("UD", local(lang, "选择", "Choose", "選ぶ"), Button::Down),
            ("A", local(lang, "确定", "Confirm", "決定"), Button::A),
            ("B", local(lang, "菜单", "Menu", "メニュー"), Button::B),
        ]);
    }

    pub(super) fn end(&mut self, p: &Player, d: Rectangle) {
        let lang = p.lang();
        let f = &self.font;
        let title = p
            .book
            .ending(p.index())
            .map(|e| tr(&e.title, lang))
            .unwrap_or_else(|| tr(&p.book.title, lang));
        let y = self.h - 171.;
        gradient(
            rect(0., y - 92., self.w, 108.),
            rgba(NIGHT, 0),
            rgb(NIGHT),
            false,
        );
        solid(rect(0., y + 16., self.w, self.h - y - 16.), rgb(NIGHT));
        let cx = self.w / 2.;
        f.center(
            local(lang, "全书完", "The End", "おしまい"),
            cx,
            y,
            26.,
            rgb(GOLD),
        );
        f.center(
            title,
            cx,
            y + 46.,
            f.fit(title, 42., d.width - 48.),
            rgb(IVORY),
        );
        ornament(cx, y + 85., d.width * 0.45, rgb(BRASS));
        if p.replay.is_some() {
            self.footer(&[
                (
                    "A",
                    local(lang, "结局收藏", "Endings", "結末の記録"),
                    Button::A,
                ),
                ("B", local(lang, "返回", "Back", "戻る"), Button::B),
            ]);
        } else {
            let hints = [
                (
                    "A",
                    local(lang, "再读一次", "Restart", "もう一度"),
                    Button::A,
                ),
                ("B", local(lang, "菜单", "Menu", "メニュー"), Button::B),
                (
                    "SELECT",
                    local(lang, "重选", "Revisit", "選び直す"),
                    Button::Select,
                ),
            ];
            self.footer(if p.pos().trail.is_empty() {
                &hints[..2]
            } else {
                &hints
            });
        }
    }
}
