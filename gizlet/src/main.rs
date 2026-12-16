//! Shadow Theatre — native handheld and desktop reading room.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod audio;
mod book;
mod labels;
mod player;
mod runtime;
mod stage;
mod text;
mod ui;

use book::Book;
use player::{Player, Progress};
use raylib_sys::{self as rl, ConfigFlags as Window};
use std::{
    env,
    ffi::CString,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

const HANDHELD: bool = cfg!(feature = "gizlet-os");
static STOP: AtomicBool = AtomicBool::new(false);

#[cfg(unix)]
fn termination() {
    extern "C" fn request_exit(_: libc::c_int) {
        STOP.store(true, Ordering::Relaxed);
    }
    unsafe {
        libc::signal(
            libc::SIGTERM,
            request_exit as extern "C" fn(libc::c_int) as libc::sighandler_t,
        );
    }
}

fn window_size() -> (i32, i32) {
    if HANDHELD {
        return (0, 0);
    }
    let value = env::var("STORYBOOK_WINDOW").unwrap_or_default();
    let parsed = value
        .split_once('x')
        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
    parsed
        .filter(|(w, h)| (320..=7680).contains(w) && (240..=4320).contains(h))
        .unwrap_or((1024, 768))
}

struct Display {
    batch: Option<Box<rl::rlRenderBatch>>,
}
impl Display {
    fn open(hidden: bool) -> Result<Self, String> {
        let flags = if HANDHELD {
            Window::FLAG_VSYNC_HINT as u32
        } else if hidden {
            Window::FLAG_WINDOW_HIDDEN as u32
        } else {
            Window::FLAG_VSYNC_HINT as u32
                | Window::FLAG_WINDOW_RESIZABLE as u32
                | Window::FLAG_WINDOW_HIGHDPI as u32
        };
        let (w, h) = window_size();
        unsafe {
            rl::SetTraceLogLevel(rl::TraceLogLevel::LOG_WARNING as i32);
            rl::SetConfigFlags(flags);
            #[cfg(target_os = "macos")]
            if hidden {
                unsafe extern "C" {
                    fn glfwInitHint(hint: i32, value: i32);
                }
                glfwInitHint(0x0005_1002, 0);
            }
            rl::InitWindow(w, h, c"Shadow Theatre".as_ptr());
            if !rl::IsWindowReady() || rl::rlGetShaderIdDefault() == 0 {
                return Err("Display initialization failed".into());
            }
            if !HANDHELD {
                rl::SetWindowMinSize(320, 240);
            }
            rl::SetExitKey(0);
            if !hidden || HANDHELD {
                rl::SetTargetFPS(60);
            }
            rl::BeginDrawing();
            rl::ClearBackground(rl::Color {
                r: 8,
                g: 29,
                b: 35,
                a: 255,
            });
            rl::EndDrawing();
            let batch = if HANDHELD {
                let mut b = Box::new(rl::rlLoadRenderBatch(24, 4096));
                rl::rlSetRenderBatchActive(b.as_mut());
                Some(b)
            } else {
                None
            };
            Ok(Self { batch })
        }
    }
}
impl Drop for Display {
    fn drop(&mut self) {
        unsafe {
            if let Some(batch) = self.batch.take() {
                rl::rlSetRenderBatchActive(std::ptr::null_mut());
                rl::rlUnloadRenderBatch(*batch)
            }
            rl::CloseWindow();
        }
    }
}

fn screenshot(path: &Path) -> Result<(), String> {
    let path = CString::new(path.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
    unsafe {
        rl::rlDrawRenderBatchActive();
        let pixels = rl::LoadImageFromScreen();
        let ok = rl::ExportImage(pixels, path.as_ptr());
        rl::UnloadImage(pixels);
        if !ok {
            return Err(format!("Could not save capture {path:?}"));
        }
    }
    Ok(())
}

fn run() -> Result<(), String> {
    if env::args().nth(1).as_deref() == Some("--version") {
        println!(
            "storybook {}",
            option_env!("GIZLET_APP_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
        );
        return Ok(());
    }
    let (app, root) = runtime::locations()?;
    let locale = env::var("GIZLET_LANG").unwrap_or_else(|_| "zh".to_owned());
    let mut next = Some(root);
    let mut display = None;
    while let Some(path) = next.take() {
        next = read_book(&app, &path, &locale, &mut display)?;
    }
    Ok(())
}

fn read_book(
    app: &Path,
    root: &Path,
    locale: &str,
    display: &mut Option<Display>,
) -> Result<Option<PathBuf>, String> {
    let book = Book::load(root)?;
    let save = env::var_os("GIZLET_SAVE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("save"));
    let replay = env::var_os("STORYBOOK_REPLAY");
    let capture = env::var_os("STORYBOOK_CAPTURE");
    let limit = env::var("STORYBOOK_PROFILE_FRAMES")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|v| *v > 0 && *v <= 10000);
    let scripted = capture.is_some() || replay.is_some() || limit.is_some();
    let mut reader = if scripted {
        Player::fresh(&book, locale)
    } else {
        Player::new(&book, Progress::load(&book, locale, &save))
    };
    reader.shelf = book::shelf(root);
    if let Some(path) = replay {
        runtime::replay(&mut reader, Path::new(&path))?;
        if capture.is_none() && limit.is_none() {
            return Ok(None);
        }
    } else if scripted {
        let name = env::var("STORYBOOK_SCENE").unwrap_or_else(|_| "cover".into());
        let at = env::var("STORYBOOK_AT_MS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        runtime::capture_scene(&mut reader, &name, at)?;
    }
    #[cfg(unix)]
    termination();
    // Keep the window and graphics context alive while changing books.
    if display.is_none() {
        *display = Some(Display::open(scripted)?)
    }
    if !scripted && root.parent() == Some(app.join("data").as_path()) {
        if let Some(id) = root.file_name().and_then(|s| s.to_str()) {
            if std::fs::create_dir_all(&save).is_ok() {
                let _ = std::fs::write(save.join("last-book.txt"), id);
            }
        }
    }
    let mut controls = runtime::Controls::default();
    let mut ui = ui::Ui::new(
        text::Font::load(app, &book, &reader.shelf)?,
        stage::Stage::load(root, &book)?,
    );
    let mut audio = if !scripted && env::var_os("STORYBOOK_SILENT").is_none() {
        audio::Audio::init(root, &book)
    } else {
        None
    };
    let mut count = 0;
    let mut total = 0.;
    let mut worst: f64 = 0.;
    let mut last_save = 0.;
    let mut signature = None;
    let mut old_focus = true;
    let start = unsafe { rl::GetTime() };
    while !reader.quit
        && reader.change_book.is_none()
        && !STOP.load(Ordering::Relaxed)
        && !unsafe { rl::WindowShouldClose() }
    {
        let before = unsafe { rl::GetTime() };
        let time = before - start;
        let dt = unsafe { rl::GetFrameTime() }.clamp(0., 0.1);
        ui.resize();
        if !scripted {
            let focused = HANDHELD || unsafe { rl::IsWindowFocused() };
            if !focused && old_focus && reader.reading() {
                reader.paused = true
            }
            old_focus = focused;
            if let Some(b) = controls.poll(time, dt) {
                reader.press(b);
            }
            if unsafe { rl::IsMouseButtonPressed(0) } {
                ui.click(&mut reader, unsafe { rl::GetMousePosition() });
            }
            let cursor = audio.as_mut().and_then(|a| a.update(&reader, dt * 1000.));
            reader.advance(dt * 1000., cursor);
            if !reader.speaking() {
                if let Some(a) = audio.as_mut() {
                    a.stop();
                }
            }
            let pos = reader.pos();
            let current = (
                reader.index(),
                pos.waiting,
                pos.finished,
                reader.paused,
                reader.progress.interactive,
            );
            if signature != Some(current) || reader.speaking() && time - last_save >= 5. {
                if let Err(e) = reader.progress.save(&save) {
                    eprintln!("Saving progress failed: {e}")
                }
                signature = Some(current);
                last_save = time;
            }
        }
        if limit.is_some() && reader.speaking() {
            let ms = reader.voice().duration();
            reader.pos_for_profile((count as u32 * 16) % ms);
        }
        unsafe {
            rl::BeginDrawing();
        }
        ui.draw(&reader, time as f32);
        unsafe {
            rl::rlPopMatrix();
        }
        if let Some(path) = &capture {
            let result = screenshot(Path::new(path));
            unsafe {
                rl::EndDrawing();
            }
            return result.map(|_| None);
        }
        unsafe {
            rl::EndDrawing();
        }
        if let Some(frames) = limit {
            if count >= 30 {
                let elapsed = (unsafe { rl::GetTime() } - before) * 1000.;
                total += elapsed;
                worst = worst.max(elapsed);
            }
            count += 1;
            if count >= frames + 30 {
                println!(
                    "{} frames: mean {:.3} ms, worst {:.3} ms",
                    frames,
                    total / frames as f64,
                    worst
                );
                break;
            }
        }
    }
    if !scripted {
        reader
            .progress
            .save(&save)
            .map_err(|e| format!("Cannot save progress: {e}"))?
    }
    Ok(reader.change_book)
}

fn main() {
    // Runtime 1 on the R36S can tear down the DRM surface while Mesa's
    // GL worker still uses it. Keep rendering on the main thread. Set this
    // before raylib starts any graphics or audio threads, for this app only.
    #[cfg(feature = "gizlet-os")]
    if env::var_os("mesa_glthread").is_none() {
        env::set_var("mesa_glthread", "false");
    }
    if let Err(e) = run() {
        eprintln!("Shadow Theatre: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests;
