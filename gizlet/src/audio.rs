//! One Ogg decoder for each active passage. Contiguous lines in the same
//! recording share the decoder so short words are never lost at sentence cuts.
use crate::book::{asset, Book, Voice};
use crate::player::Player;
use raylib_sys as rl;
use std::collections::BTreeMap;

use std::path::{Path, PathBuf};

struct Narrator {
    music: rl::Music,
    // stb_vorbis reads the compressed bytes lazily.
    _ogg: Vec<u8>,
    file: String,
    end_ms: u32,
    line: usize,
    revision: u64,
    stale: f32,
}

impl Drop for Narrator {
    fn drop(&mut self) {
        unsafe {
            rl::StopMusicStream(self.music);
            rl::UnloadMusicStream(self.music);
        }
    }
}

impl Narrator {
    fn begin(root: &Path, p: &Player) -> Option<Self> {
        let clip = p.voice();
        let path = asset(root, &clip.file).ok()?;
        let ogg = std::fs::read(path).ok()?;
        unsafe {
            let mut music =
                rl::LoadMusicStreamFromMemory(c".ogg".as_ptr(), ogg.as_ptr(), ogg.len() as i32);
            if !rl::IsMusicValid(music)
                || !rl::IsAudioStreamValid(music.stream)
                || music.frameCount == 0
            {
                if !music.ctxData.is_null() {
                    rl::UnloadMusicStream(music)
                }
                return None;
            }
            music.looping = false;
            let at = clip.start_ms + p.pos().at_ms;
            rl::SetMusicPitch(music, p.rate());
            rl::SetMusicVolume(music, if p.progress.muted { 0. } else { 1. });
            // PlayMusicStream zeros framesProcessed; seek after starting,
            // before the first decode, or GetMusicTimePlayed starts at zero.
            rl::PlayMusicStream(music);
            if at > 0 {
                rl::SeekMusicStream(music, at as f32 / 1000.);
            }
            rl::UpdateMusicStream(music);
            Some(Self {
                music,
                _ogg: ogg,
                file: clip.file.clone(),
                end_ms: clip.end_ms,
                line: p.index(),
                revision: p.revision,
                stale: 0.,
            })
        }
    }

    fn matches(&self, p: &Player, clip: &Voice) -> bool {
        self.revision == p.revision
            && self.file == clip.file
            && (self.line == p.index() || self.end_ms == clip.start_ms)
    }
}

pub struct Audio {
    root: PathBuf,
    stream: Option<Narrator>,
    effects: BTreeMap<String, rl::Sound>,
    last: Option<(u64, usize, u32)>,
    failed: Option<(u64, usize)>,
}

impl Drop for Audio {
    fn drop(&mut self) {
        self.stream = None;
        unsafe {
            for fx in self.effects.values() {
                rl::UnloadSound(*fx)
            }
            rl::CloseAudioDevice();
        }
    }
}

impl Audio {
    pub fn init(root: &Path, book: &Book) -> Option<Self> {
        unsafe {
            rl::InitAudioDevice();
            if !rl::IsAudioDeviceReady() {
                return None;
            }
            rl::SetAudioStreamBufferSizeDefault(2048);
        }
        let mut audio = Self {
            root: root.to_owned(),
            stream: None,
            effects: BTreeMap::new(),
            last: None,
            failed: None,
        };
        for (id, file) in &book.sounds {
            let Ok(path) = asset(root, file) else {
                continue;
            };
            let Ok(bytes) = std::fs::read(path) else {
                continue;
            };
            unsafe {
                let wave =
                    rl::LoadWaveFromMemory(c".ogg".as_ptr(), bytes.as_ptr(), bytes.len() as i32);
                if !rl::IsWaveValid(wave) {
                    continue;
                }
                let fx = rl::LoadSoundFromWave(wave);
                rl::UnloadWave(wave);
                if rl::IsSoundValid(fx) {
                    audio.effects.insert(id.clone(), fx);
                }
            }
        }
        Some(audio)
    }

    fn stop_effects(&self) {
        for effect in self.effects.values() {
            unsafe { rl::StopSound(*effect) }
        }
    }

    pub fn stop(&mut self) {
        if self.stream.take().is_some() || self.last.is_some() {
            self.stop_effects();
        }
        self.last = None;
    }

    fn effects(&mut self, p: &Player, now: u32) {
        let first = match self.last {
            Some((revision, line, ms)) if p.revision == revision && line == p.index() => {
                ms.saturating_add(1)
            }
            _ => p.pos().at_ms,
        };
        self.last = Some((p.revision, p.index(), now));
        if p.progress.muted {
            self.stop_effects();
            return;
        }
        for mark in &p.scene().sfx {
            if (first..=now).contains(&mark.at_ms) {
                if let Some(fx) = self.effects.get(&mark.id) {
                    unsafe {
                        rl::SetSoundVolume(*fx, mark.volume.clamp(0., 1.));
                        rl::PlaySound(*fx);
                    }
                }
            }
        }
    }

    /// Use the actual mixing cursor, not a second wall clock for the words.
    /// A missing stream or unavailable sound card falls back to the same
    /// silent timeline used by the replay tests.
    pub fn update(&mut self, p: &Player, dt: f32) -> Option<u32> {
        if !p.speaking() {
            self.stop();
            return None;
        }
        let clip = p.voice();
        if !self.stream.as_ref().is_some_and(|s| s.matches(p, clip)) {
            let key = (p.revision, p.index());
            if self.failed == Some(key) {
                return None;
            }
            self.stop();
            self.stream = Narrator::begin(&self.root, p);
            if self.stream.is_none() {
                self.failed = Some(key);
                eprintln!("Could not play {}", clip.file);
                return None;
            }
        }
        let stream = self.stream.as_mut()?;
        stream.line = p.index();
        stream.end_ms = clip.end_ms;
        let at = p.pos().at_ms;
        let current = unsafe {
            rl::SetMusicVolume(stream.music, if p.progress.muted { 0. } else { 1. });
            rl::SetMusicPitch(stream.music, p.rate());
            rl::UpdateMusicStream(stream.music);
            if !rl::IsMusicStreamPlaying(stream.music) {
                clip.duration()
            } else {
                let offset = (rl::GetMusicTimePlayed(stream.music) * 1000.).round() as u32;
                // The last partially filled double buffer can wrap the
                // mixer's position to zero just before the physical EOF.
                offset.saturating_sub(clip.start_ms).max(at)
            }
        };
        if current == at {
            stream.stale += dt
        } else {
            stream.stale = 0.
        }
        if stream.stale > 400. {
            self.failed = Some((p.revision, p.index()));
            self.stop();
            return None;
        }
        self.effects(p, current);
        Some(current)
    }
}
