//! Real shipped scripts, including every optional finale and all timed words.
use super::{
    book::{Book, Flags},
    player::{Player, Progress, Screen},
    runtime, text,
};
use gizlet_device_input::Button::*;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("data/verne")
}
fn book() -> Book {
    Book::load(&root()).unwrap()
}
fn elapse(player: &mut Player) {
    if player.transition.is_some() {
        player.advance(10_000., None)
    }
    let ms = player.voice().duration();
    player.advance(ms as f32, Some(ms));
}

#[test]
fn read_all_languages_with_no_branch_prompts() {
    let book = book();
    assert_eq!((book.chapters.len(), book.main_len), (45, 514));
    for language in &book.languages {
        let mut p = Player::fresh(&book, language);
        p.press(A);
        for i in 0..book.main_len {
            assert!(p.reading());
            assert_eq!(p.index(), i);
            assert!(!p.pos().waiting);
            let voice = p.voice();
            assert!(root().join(&voice.file).is_file());
            for &[from, to, a, b] in &voice.words {
                assert_eq!(
                    voice.highlight((a + b) / 2),
                    Some(from as usize..to as usize)
                );
            }
            elapse(&mut p)
        }
        assert!(p.pos().finished);
        assert_eq!(
            p.progress.completed,
            Flags::from([book.routes.default_end.clone()])
        );
    }
}

#[test]
fn twelve_endings_using_the_shared_choice_walks() {
    let book = book();
    let paths: BTreeMap<String, BTreeMap<String, usize>> =
        serde_json::from_slice(include_bytes!("../../tests/routes/verne.json")).unwrap();
    assert_eq!(paths.len(), 12);
    let mut p = Player::fresh(&book, "en");
    p.press(Right);
    for (ending, mut path) in paths {
        p.restart();
        for _ in 0..book.scenes.len() + book.routes.choices.len() {
            if p.pos().finished {
                break;
            }
            if p.pos().waiting {
                let choice = p.choice().unwrap();
                let selected = path
                    .remove(&choice.after)
                    .unwrap_or(choice.options.len() - 1);
                let n = p
                    .options()
                    .into_iter()
                    .position(|d| std::ptr::eq(d, &choice.options[selected]))
                    .unwrap();
                for _ in 0..n {
                    p.press(Down)
                }
                p.press(A);
            } else {
                elapse(&mut p)
            }
        }
        assert!(p.pos().finished && path.is_empty(), "{ending}: {path:?}");
        assert_eq!(book.ending(p.index()).unwrap().id, ending);
        let mark = p.pos().clone();
        p.advance(5000., None);
        assert_eq!(p.pos(), &mark, "end must not continue");
        p.press(Select);
        assert!(p.pos().waiting);
        assert!(p.progress.completed.contains(&ending));
    }
    assert_eq!(p.progress.completed.len(), 12);
    let save = p.pos().clone();
    p.open_gallery(1);
    assert!(p.replay.is_some());
    while !p.pos().finished {
        elapse(&mut p)
    }
    p.press(B);
    assert_eq!(p.screen, Screen::Gallery);
    assert_eq!(p.pos(), &save);
}

#[test]
fn choice_flags_restore_on_seek_and_back() {
    let book = book();
    let mut p = Player::fresh(&book, "zh");
    p.press(A);
    p.seek(book.index["c19s02"], 0);
    p.progress.interactive = true;
    p.progress.adventure = p.progress.story.clone();
    elapse(&mut p);
    assert!(p.pos().waiting);
    p.press(A);
    assert_eq!(p.pos().scene, "c19s08");
    elapse(&mut p);
    p.choose(0);
    assert_eq!(p.pos().scene, "c20s08");
    assert!(p.pos().flags.contains("hasFossil"));
    p.press(Select);
    assert_eq!(p.pos().scene, "c19s08");
    assert!(p.pos().waiting);
    assert!(p.pos().flags.contains("saw_fossil"));
    assert!(!p.pos().flags.contains("hasFossil"));
    p.press(Select);
    assert_eq!(p.pos().scene, "c19s02");
    assert!(p.pos().flags.is_empty());
    p.press(Down);
    p.press(A);
    assert_eq!(p.pos().scene, "c19s03");
    p.seek(book.index["c19s01"], 0);
    assert!(p.pos().trail.is_empty());
    p.seek(book.index["c19s10"], 0);
    assert!(p.pos().waiting);
    assert_eq!(p.pos().scene, "c19s02");
}

#[test]
fn both_hidden_routes_can_coexist() {
    let book = book();
    let mut p = Player::fresh(&book, "ja");
    p.press(A);
    p.seek(book.index["c40s09"], 0);
    p.progress.interactive = true;
    p.progress.adventure = p.progress.story.clone();
    elapse(&mut p);
    assert!(!p.pos().waiting);
    p.progress.adventure = p.progress.story.clone();
    p.progress.adventure.flags = [
        "reverse_copy",
        "library_stamp",
        "rubbing",
        "distance",
        "echo_time",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    elapse(&mut p);
    let options = p.options();
    assert_eq!(options.len(), 3);
    assert_eq!(options[0].end, "library-below");
    assert_eq!(options[1].end, "centre");
    assert!(options[2].end.is_empty());
}

#[test]
fn resume_and_change_languages_at_the_same_line() {
    let b = book();
    let mut p = Player::fresh(&b, "en-US");
    p.press(A);
    p.seek(4, p.book.scenes[4].voice["en"].duration() / 2);
    let expected = p.pos().scene.clone();
    p.press(X);
    assert_eq!(p.lang(), "ja");
    assert_eq!(p.pos().scene, expected);
    assert!(p.pos().at_ms.abs_diff(p.voice().duration() / 2) <= 1);
    p.press(A);
    let at = p.pos().at_ms;
    p.advance(350., None);
    assert_eq!(p.pos().at_ms, at);
    p.press(A);
    p.press(Up);
    p.advance(100., None);
    assert_eq!(p.pos().at_ms, at + 125);
    p.press(Y);
    assert!(p.progress.muted);
    p.press(B);
    p.press(Down);
    p.press(A);
    p.press(B);
    assert!(p.interacting());
    assert_eq!(p.index(), 0);
    p.press(Start);
    p.press(L1);
    p.press(A);
    assert_eq!(p.scene().id, "c03s10");
    assert!(p.pos().waiting);
    p.press(A);
    p.seek(b.index["c06s02"], 0);
    assert!(p.pos().waiting);
    let dir = std::env::temp_dir().join(format!("storybook-test-{}", std::process::id()));
    p.progress.save(&dir).unwrap();
    p.progress.save(&dir).unwrap();
    let saved = Progress::load(&b, "zh", &dir);
    assert_eq!(saved.adventure, p.progress.adventure);
    assert_eq!(saved.story, p.progress.story);
    assert_eq!(saved.language, "ja");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn capture_profiles_are_valid() {
    let b = book();
    for name in [
        "cover", "menu", "chapters", "gallery", "choices", "guide", "ending", "c01s05",
    ] {
        let mut p = Player::fresh(&b, "en");
        runtime::capture_scene(&mut p, name, 800).unwrap();
        if name == "choices" {
            assert!(p.pos().waiting)
        }
        if name == "ending" {
            assert!(p.pos().finished)
        }
    }
}

#[test]
fn licensed_font_covers_every_glyph() {
    let data = std::fs::read(root().join("../../assets/fonts/GizletSans-Bold.ttf")).unwrap();
    let face = ttf_parser::Face::parse(&data, 0).unwrap();
    let tide = Book::load(&root().join("../tide")).unwrap();
    let missing: String = text::alphabet(&book(), &super::book::shelf(&root()))
        .union(&text::alphabet(&tide, &super::book::shelf(&root())))
        .copied()
        .filter(|c| face.glyph_index(*c).is_none())
        .collect();
    assert!(missing.is_empty(), "Missing glyphs: {missing}");
}

#[test]
#[ignore = "needs a host audio device"]
fn live_decoder_seeks_pauses_and_changes_streams() {
    let b = book();
    let mut p = Player::fresh(&b, "en");
    p.press(A);
    p.press(Y);
    let mut audio = super::audio::Audio::init(&root(), &b).unwrap();
    for i in [0, 1, 4, 87, 202, 456] {
        p.press(X);
        p.seek(i, 150);
        let mut ticks = 0;
        for _ in 0..16 {
            std::thread::sleep(std::time::Duration::from_millis(20));
            let pos = audio.update(&p, 20.).expect("playback clock");
            if pos > p.pos().at_ms {
                ticks += 1
            }
            p.advance(20., Some(pos));
        }
        assert_eq!(p.index(), i);
        assert!(ticks > 2);
        assert!(
            (250..950).contains(&p.pos().at_ms),
            "clock = {}",
            p.pos().at_ms
        );
        p.press(A);
        assert!(audio.update(&p, 25.).is_none());
        p.press(A);
    }
}

#[test]
fn two_books_share_one_runner_and_have_separate_bookmarks() {
    let verne = book();
    let dir = root().join("../tide");
    let tide = Book::load(&dir).unwrap();
    assert_ne!(tide.id, verne.id);
    assert_ne!(tide.chapters.len(), verne.chapters.len());
    let mut p = Player::fresh(&verne, "zh");
    p.shelf = super::book::shelf(&root());
    p.press(A);
    p.seek(11, 380);
    p.press(B);
    let option = p
        .menu_items()
        .iter()
        .position(|a| *a == super::player::Action::Books)
        .unwrap();
    for _ in 0..option {
        p.press(Down)
    }
    p.press(A);
    assert_eq!(p.screen, Screen::Books);
    let atlas = text::alphabet(&verne, &p.shelf);
    assert!(tide
        .title
        .values()
        .all(|title| title.chars().all(|c| atlas.contains(&c))));
    let destination = p
        .shelf
        .iter()
        .position(|entry| entry.title == tide.title)
        .unwrap();
    while p.cursor != destination {
        p.press(Down)
    }
    p.press(A);
    assert_eq!(Book::load(&p.change_book.unwrap()).unwrap().id, tide.id);
    let saves = std::env::temp_dir().join(format!("storybook-shelf-test-{}", std::process::id()));
    p.progress.save(&saves).unwrap();
    let mut q = Player::new(&tide, Progress::load(&tide, "ja", &saves));
    assert_eq!(q.index(), 0);
    q.press(A);
    for _ in 0..tide.main_len {
        elapse(&mut q)
    }
    assert!(q.pos().finished);
    q.progress.save(&saves).unwrap();
    assert_eq!(Progress::load(&verne, "zh", &saves).story, p.progress.story);
    std::fs::remove_dir_all(&saves).unwrap();
}
