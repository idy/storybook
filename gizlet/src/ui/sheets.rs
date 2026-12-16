//! The five-row paper panel is shared by the menu, lists and controller guide.
//! Each hit target refers to its absolute index in the player, even on later pages.
use super::*;

fn heading_icon(screen: Screen, x: f32, y: f32) {
    let ink = rgb(INK);
    if screen == Screen::Guide || screen == Screen::Books {
        for d in [-1., 1.] {
            let tip = x + d * 13.;
            for edge in [-10., 10.] {
                line(
                    xy(x, y + edge + 2.),
                    xy(x + d * 6., y + edge - 1.),
                    2.6,
                    ink,
                );
                line(xy(x + d * 6., y + edge - 1.), xy(tip, y + edge), 2.6, ink);
            }
            line(xy(tip, y - 11.), xy(tip, y + 11.), 2.6, ink);
        }
        line(xy(x, y - 8.), xy(x, y + 13.), 2.6, ink);
        return;
    }
    for (i, dx) in [-6., 7., 0.].into_iter().enumerate() {
        let cy = y + (i as f32 - 1.) * 8.;
        if screen == Screen::Menu {
            line(xy(x - 14., cy), xy(x + 14., cy), 2.5, ink);
            rounded(rect(x + dx - 4.5, cy - 4.5, 9., 9.), 4.5, ink);
            rounded(rect(x + dx - 2., cy - 2., 4., 4.), 2., rgb(PAPER));
        } else {
            rounded(rect(x - 14., cy - 2., 5., 4.), 2., ink);
            rounded(rect(x - 6., cy - 2., 20., 4.), 2., ink);
        }
    }
}

fn chevron(cx: f32, cy: f32, dir: f32, c: Color) {
    for d in [-1., 1.] {
        line(
            xy(cx - dir * 4., cy + d * 8.),
            xy(cx + dir * 4., cy - d),
            2.8,
            c,
        );
    }
}

fn guide_row(font: &Font, i: usize, row: Rectangle, lang: &str) {
    let (keys, shortcut, text) = labels::GUIDE[i];
    let mid = row.y + row.height / 2.;
    let mut cx = row.x + 78.;
    if keys == "L R" {
        cx -= 26.;
    }
    for key in keys.split_whitespace() {
        let width = key_width(key);
        let h = if width > 46. { 46. } else { 50. };
        rounded(
            rect(cx - width / 2. - 2., mid - h / 2., width + 4., h),
            if h == 50. { 25. } else { 14. },
            rgb(0xc9b491),
        );
        keycap(cx, mid, key, font);
        cx += 52.;
    }
    let mut left = row.x + 164.;
    if !crate::HANDHELD {
        font.label(shortcut, left, mid, 22., 139., rgb(GREY));
        left += 153.;
    }
    let action = local(lang, text[0], text[1], text[2]);
    font.label(
        action,
        left,
        mid,
        25.,
        row.x + row.width - left - 12.,
        rgb(INK),
    );
}

fn menu_value(p: &Player, action: Action) -> String {
    let lang = p.lang();
    match action {
        Action::Resume if p.pos().finished => {
            local(lang, "全书完", "The End", "おしまい").to_owned()
        }
        Action::Resume => {
            labels::chapter(lang, p.scene().chapter.min(p.book.chapters.len() - 1) + 1)
        }
        Action::Mode => labels::mode(lang, p.progress.interactive).to_owned(),
        Action::Gallery => format!(
            "{} / {}",
            p.progress.completed.len(),
            p.book.routes.endings.len()
        ),
        Action::Language => labels::language(lang).to_owned(),
        Action::Speed => speed(p.rate()),
        Action::Mute => labels::yes(lang, !p.progress.muted).to_owned(),
        Action::Flow => labels::yes(lang, p.progress.continuous).to_owned(),
        _ => String::new(),
    }
}

// Allow two lines for long translated chapter and ending titles. The chapter
// number and passage selectors keep their columns on either side.
fn title(font: &Font, text: &str, x: f32, y: f32, width: f32, ink: Color) {
    let size = font.fit(text, 27., width);
    if size >= 23. {
        font.draw(text, x, y, size, ink);
        return;
    }
    let lines = font.caption(text, width, 23.);
    if lines.len() != 2 {
        font.draw(text, x, y, size, ink);
        return;
    }
    for (i, span) in lines.iter().enumerate() {
        font.draw(&slice(text, span), x, y - 13. + i as f32 * 26., 23., ink);
    }
}

impl Ui {
    pub(super) fn sheet(&mut self, p: &Player) {
        let lang = p.lang();
        let menu = if p.screen == Screen::Menu {
            p.menu_items()
        } else {
            vec![]
        };
        let (heading, count) = match p.screen {
            Screen::Menu => (
                local(lang, "阅读菜单", "Reading menu", "読書メニュー"),
                menu.len(),
            ),
            Screen::Guide => (
                local(lang, "按键说明", "Controls", "操作方法"),
                labels::GUIDE.len(),
            ),
            Screen::Chapters => (
                local(lang, "章节目录", "Chapters", "目次"),
                p.book.chapters.len(),
            ),
            Screen::Gallery => (
                local(lang, "结局收藏", "Endings", "結末の記録"),
                p.book.routes.endings.len(),
            ),
            Screen::Books => (local(lang, "书架", "Bookshelf", "本棚"), p.shelf.len()),
            _ => return,
        };
        let page = p.cursor / PAGE;
        let pages = count.div_ceil(PAGE);
        let meta = match p.screen {
            Screen::Chapters => match lang {
                "zh" => format!("第 {} / {count} 章", p.cursor + 1),
                "ja" => format!("第{} / {count}章", p.cursor + 1),
                _ => format!("{} / {count}", p.cursor + 1),
            },
            Screen::Gallery => format!("{} / {count}", p.progress.completed.len()),
            Screen::Books => format!("{} / {count}", p.cursor + 1),
            _ => format!(
                "{} / {pages}{}",
                page + 1,
                local(lang, " 页", "", " ページ")
            ),
        };

        let f = &self.font;
        let w = self.w.min(820.);
        let h = self.h - 70.;
        let x = (self.w - w) / 2.;
        let left = x + 21.;
        let right = x + w - 21.;
        solid(rect(0., 0., self.w, h), rgba(NIGHT, 190));
        gradient(rect(x, 0., w, h), rgb(0xfffaeb), rgb(0xf5e9ca), false);
        heading_icon(p.screen, left + 16., 38.);
        f.label(heading, left + 43., 38., 33., w - 290., rgb(INK));
        f.right(&meta, right, 38., 23., rgb(0x794a1a));
        line(xy(left, 75.), xy(right, 75.), 2., rgb(0xbe9459));
        if pages > 1 {
            // The two halves of the page count also work as page buttons.
            let mid = right - f.width(&meta, 23.) / 2.;
            self.hits
                .push((rect(mid - 90., 0., 90., 74.), Hit::Key(Button::L1)));
            self.hits
                .push((rect(mid, 0., 90., 74.), Hit::Key(Button::R1)));
        }

        let step = ((h - 95.) / PAGE as f32).min(78.);
        let y = 85. + ((h - 95.) - PAGE as f32 * step) / 2.;
        let start = page * PAGE;
        for i in start..count.min(start + PAGE) {
            let row = rect(left, y + (i - start) as f32 * step, right - left, step - 2.);
            let mid = row.y + row.height / 2.;
            let guide = p.screen == Screen::Guide;
            let focused = i == p.cursor && !guide;
            if focused {
                rounded(
                    rect(row.x, row.y + 2., row.width, row.height),
                    10.,
                    rgb(NIGHT),
                );
                rounded(row, 10., rgb(0x10393a));
                pointer(left + 23., mid, 17., rgb(GOLD));
            } else if i > start && (guide || p.cursor != i - 1) {
                solid(
                    rect(left + 44., row.y - 1., row.width - 62., 1.),
                    rgb(0xdecba7),
                );
            }
            if guide {
                guide_row(f, i, row, lang);
                continue;
            }
            let (ink, accent) = if focused {
                (rgb(IVORY), rgb(GOLD))
            } else {
                (rgb(INK), rgb(0x744921))
            };
            let mut tx = left + 46.;
            let mut end = right - 16.;
            self.hits.push((row, Hit::Pick(i)));
            match p.screen {
                Screen::Menu => {
                    let action = menu[i];
                    let value = menu_value(p, action);
                    if value.is_empty() {
                        chevron(end - 14., mid, 1., accent);
                        end -= 30.;
                    } else {
                        f.right(&value, end, mid, 23., accent);
                        end -= f.width(&value, 23.) + 18.;
                    }
                    title(f, labels::action(lang, action), tx, mid, end - tx, ink);
                }
                Screen::Chapters => {
                    let ch = &p.book.chapters[i];
                    let num = match lang {
                        "zh" | "ja" => format!("第{}章", i + 1),
                        _ => format!("{:02}", i + 1),
                    };
                    f.draw(&num, tx, mid, 23., accent);
                    tx += if lang == "en" { 45. } else { 83. };
                    if focused {
                        let last = p.book.scenes[ch.end - 1].passage;
                        let value = format!(
                            "{} / {}{}",
                            p.chosen_passage,
                            last,
                            local(lang, " 段", "", "")
                        );
                        let center = end - 13. - f.width(&value, 23.) / 2. - 18.;
                        f.center(&value, center, mid, 23., accent);
                        let half = end - center;
                        for (dir, key) in [(-1., Button::Left), (1., Button::Right)] {
                            chevron(center + dir * (half - 10.), mid, dir, accent);
                            self.hits.push((
                                rect(
                                    center + if dir < 0. { -half } else { 0. },
                                    row.y,
                                    half,
                                    row.height,
                                ),
                                Hit::Key(key),
                            ));
                        }
                        end = center - half - 12.;
                    }
                    title(f, tr(&ch.title, lang), tx, mid, end - tx, ink);
                }
                Screen::Books => title(f, tr(&p.shelf[i].title, lang), tx, mid, end - tx, ink),
                Screen::Gallery => {
                    let ending = &p.book.routes.endings[i];
                    let unlocked = p.progress.completed.contains(&ending.id);
                    let name = if unlocked {
                        tr(&ending.title, lang)
                    } else {
                        local(lang, "尚未抵达", "Undiscovered", "未発見")
                    };
                    let value = if unlocked {
                        local(lang, "重看", "Replay", "もう一度").to_owned()
                    } else {
                        p.clue(&ending.id)
                            .map(|chapter| labels::chapter(lang, chapter + 1))
                            .unwrap_or_default()
                    };
                    f.draw(&format!("{:02}", i + 1), tx, mid, 23., accent);
                    tx += 45.;
                    f.right(&value, end, mid, 23., accent);
                    end -= f.width(&value, 23.) + 18.;
                    title(f, name, tx, mid, end - tx, ink);
                }
                _ => unreachable!(),
            }
        }
        let back = ("B", local(lang, "返回", "Back", "戻る"), Button::B);
        if p.screen == Screen::Guide {
            self.footer(&[
                ("LR", local(lang, "翻页", "Pages", "ページ"), Button::Right),
                back,
            ]);
        } else {
            let (move_label, confirm) = if p.screen == Screen::Chapters {
                (
                    local(lang, "选章", "Choose", "章選択"),
                    local(lang, "朗读", "Read", "読む"),
                )
            } else {
                (
                    local(lang, "选择", "Move", "選択"),
                    local(lang, "确定", "OK", "決定"),
                )
            };
            self.footer(&[
                ("UD", move_label, Button::Down),
                ("A", confirm, Button::A),
                back,
            ]);
        }
    }
}
