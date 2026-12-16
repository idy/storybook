//! Data-driven paper theatre. All geometry lives in a 1280×720 space. Parts
//! use atlas-local source rectangles and centre transforms relative to the face.
use crate::book::{asset, read, Book, Role, Scene};
use raylib_sys as rl;
use rl::{Color, Rectangle, Vector2};
use serde::Deserialize;
use std::{collections::BTreeMap, fs, path::Path};

type Key = [f32; 7];
type Table<T> = BTreeMap<String, T>;

#[derive(Deserialize)]
struct Inventory {
    backgrounds: Table<String>,
    props: Table<String>,
    actors: Table<ActorSource>,
}
#[derive(Deserialize)]
struct ActorSource {
    sheet: String,
    rig: String,
    scale: f32,
    #[serde(default)]
    flip: bool,
}
#[derive(Deserialize)]
struct Rig {
    parts: Vec<[f32; 4]>,
    actions: Table<Vec<Vec<Key>>>,
    #[serde(default)]
    faces: Table<usize>,
}

struct Plate(rl::Texture2D);
impl Plate {
    fn load(root: &Path, name: &str) -> Result<Self, String> {
        let path = asset(root, name)?;
        let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        // Runtime 1 and desktop raylib builds may disable their JPEG decoder.
        // Rust owns the decoded pixels until the GPU upload has completed.
        let texture = if name.ends_with(".jpg") || name.ends_with(".jpeg") {
            use zune_jpeg::{zune_core::bytestream::ZCursor, JpegDecoder};
            let mut decoder = JpegDecoder::new(ZCursor::new(bytes));
            let mut pixels = decoder.decode().map_err(|e| format!("{name}: {e:?}"))?;
            let info = decoder
                .info()
                .ok_or_else(|| format!("No JPEG dimensions: {name}"))?;
            let (w, h) = (info.width as i32, info.height as i32);
            if pixels.len() != w as usize * h as usize * 3 {
                return Err(format!("Expected RGB JPEG: {name}"));
            }
            let image = rl::Image {
                data: pixels.as_mut_ptr().cast(),
                width: w,
                height: h,
                mipmaps: 1,
                format: rl::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8 as i32,
            };
            unsafe { rl::LoadTextureFromImage(image) }
        } else {
            // Read through std::fs so non-ASCII Windows paths work as well.
            unsafe {
                let image =
                    rl::LoadImageFromMemory(c".png".as_ptr(), bytes.as_ptr(), bytes.len() as i32);
                if image.data.is_null() {
                    return Err(format!("Cannot decode {name}"));
                }
                let t = rl::LoadTextureFromImage(image);
                rl::UnloadImage(image);
                t
            }
        };
        unsafe {
            if texture.id == 0 {
                return Err(format!("Cannot upload {name}"));
            }
            rl::SetTextureFilter(texture, rl::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
            Ok(Self(texture))
        }
    }
    fn draw(&self, d: Rectangle, rotation: f32, color: Color) {
        unsafe {
            rl::DrawTexturePro(
                self.0,
                rect(0., 0., self.0.width as f32, self.0.height as f32),
                d,
                Vector2 {
                    x: d.width * 0.5,
                    y: d.height * 0.5,
                },
                rotation,
                color,
            );
        }
    }
}
impl Drop for Plate {
    fn drop(&mut self) {
        unsafe { rl::UnloadTexture(self.0) }
    }
}
struct Puppet {
    def: ActorSource,
    sheet: Plate,
    rig: Rig,
}
pub struct Stage {
    scenery: Table<Plate>,
    props: Table<Plate>,
    puppets: Table<Puppet>,
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rectangle {
    Rectangle {
        x,
        y,
        width,
        height,
    }
}
fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color {
        r,
        g,
        b,
        a: (255. * a.clamp(0., 1.)) as u8,
    }
}
fn lerp(a: f32, b: f32, p: f32) -> f32 {
    a + (b - a) * p
}
fn key_at(track: &[Key], phase: f32) -> Option<Key> {
    let k = track.partition_point(|p| p[0] <= phase);
    if k == 0 {
        return track.first().copied();
    }
    let a = track[k - 1];
    if k == track.len() {
        return Some(a);
    }
    let b = track[k];
    let f = (phase - a[0]) / (b[0] - a[0]).max(f32::EPSILON);
    Some(std::array::from_fn(|i| lerp(a[i], b[i], f)))
}

impl Stage {
    pub fn load(root: &Path, book: &Book) -> Result<Self, String> {
        let inventory: Inventory = read(root, &book.art)?;
        let sheets = |names: Table<String>| -> Result<Table<Plate>, String> {
            names
                .into_iter()
                .map(|(id, path)| Ok((id, Plate::load(root, &path)?)))
                .collect()
        };
        let mut puppets = Table::new();
        for (id, def) in inventory.actors {
            let sheet = Plate::load(root, &def.sheet)?;
            let rig: Rig = read(root, &def.rig)?;
            if !rig.actions.contains_key("idle")
                || rig
                    .actions
                    .values()
                    .any(|tracks| tracks.len() != rig.parts.len())
            {
                return Err(format!("Invalid track layout for {id}"));
            }
            puppets.insert(id, Puppet { def, sheet, rig });
        }
        let stage = Self {
            scenery: sheets(inventory.backgrounds)?,
            props: sheets(inventory.props)?,
            puppets,
        };
        for s in &book.scenes {
            if !stage.scenery.contains_key(&s.bg) {
                return Err(format!("{}: missing background {}", s.id, s.bg));
            }
            if !s.prop.is_empty() && !stage.props.contains_key(&s.prop) {
                return Err(format!("{}: missing prop {}", s.id, s.prop));
            }
            for r in &s.cast {
                let p = stage
                    .puppets
                    .get(&r.id)
                    .ok_or_else(|| format!("{}: missing actor {}", s.id, r.id))?;
                if !p.rig.actions.contains_key(&r.action) {
                    return Err(format!("{}: missing {} gesture {}", s.id, r.id, r.action));
                }
            }
        }
        Ok(stage)
    }

    pub fn draw(
        &mut self,
        scene: &Scene,
        at_ms: u32,
        duration_ms: u32,
        shadow: f32,
        dest: Rectangle,
    ) {
        let frame = Frame {
            scene,
            dest,
            unit: dest.width / 1280.,
            ms: at_ms,
            t: at_ms as f32 * 0.001,
            progress: (at_ms as f32 / duration_ms.max(1) as f32).min(1.),
            shade: shadow.clamp(0., 1.),
        };
        unsafe {
            rl::BeginScissorMode(
                dest.x.round() as i32,
                dest.y.round() as i32,
                dest.width.round() as i32,
                dest.height.round() as i32,
            );
        }
        let pan = frame.progress * 2. - 1.;
        if let Some(plate) = self.scenery.get(&scene.bg) {
            let zoom = 1.043 + frame.progress * 0.04;
            plate.draw(
                frame.rect(
                    640. + pan * 19.,
                    360. + 6. * (frame.t * 0.7).sin(),
                    1280. * zoom,
                    720. * zoom,
                ),
                0.,
                rgba(240, 243, 246, 1.),
            );
        }
        frame.ambient();
        // Background listeners go first, so raised hands belong to the speaker.
        for front in [false, true] {
            for role in &scene.cast {
                if (scene.focus == role.id) != front {
                    continue;
                }
                if let Some(actor) = self.puppets.get(&role.id) {
                    frame.actor(role, actor)
                }
            }
        }
        if let Some(item) = self.props.get(&scene.prop) {
            let x = if scene.cast.is_empty() {
                640.
            } else if scene.cast[0].side == "left" {
                940.
            } else {
                340.
            };
            let a = (frame.t * 4.).min(1.);
            let tilt = if scene.prop == "spinning" {
                frame.progress * 510.
            } else {
                (frame.t * 1.2).sin() * 3.
            };
            item.draw(
                frame.rect(x, 304. + 24. * (1. - a) + 6. * frame.t.sin(), 468., 364.),
                tilt,
                rgba(255, 255, 255, a * (1. - frame.shade)),
            );
        }
        frame.foreground();
        unsafe { rl::EndScissorMode() }
    }
}

struct Frame<'a> {
    scene: &'a Scene,
    dest: Rectangle,
    unit: f32,
    ms: u32,
    t: f32,
    progress: f32,
    shade: f32,
}
impl Frame<'_> {
    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rectangle {
        rect(
            self.dest.x + x * self.unit,
            self.dest.y + y * self.unit,
            w * self.unit,
            h * self.unit,
        )
    }
    fn point(&self, x: f32, y: f32) -> Vector2 {
        Vector2 {
            x: self.dest.x + x * self.unit,
            y: self.dest.y + y * self.unit,
        }
    }
    fn disk(&self, x: f32, y: f32, r: f32, c: Color) {
        unsafe { rl::DrawCircleV(self.point(x, y), r * self.unit, c) }
    }
    fn overlay(&self, c: Color) {
        unsafe { rl::DrawRectangleRec(self.dest, c) }
    }
    fn actor(&self, role: &Role, actor: &Puppet) {
        let facing = if role.side == "left" { 1. } else { -1. };
        let both = self.scene.cast.len() > 1;
        let focus = self.scene.focus == role.id || self.scene.focus == "*" || !both;
        let x = if !self.scene.prop.is_empty() {
            317.
        } else if both {
            if focus {
                331.
            } else {
                231.
            }
        } else {
            490.
        };
        let x = 640. + facing * (x - 640. - 112. * self.shade + 9. * (self.t * 0.67).sin());
        let y = if focus { 241. } else { 284. } + 4. * (1.25 * self.t + facing).cos();
        let scale = actor.def.scale
            * (if both {
                if focus {
                    0.94
                } else {
                    0.77
                }
            } else {
                1.02
            })
            * (1. + 0.015 * (0.83 * self.t).sin())
            * (1. - 0.10 * self.shade);
        let dir = if actor.def.flip { -facing } else { facing };
        let phase = self.ms.saturating_sub(role.at_ms) as f32 / role.duration_ms.max(1) as f32;
        let active = role.action != "idle" && self.ms > role.at_ms && phase < 1.;
        let t = if active { phase } else { (self.t / 4.).fract() };
        let rig = &actor.rig;
        let Some(tracks) = rig
            .actions
            .get(if active { role.action.as_str() } else { "idle" })
        else {
            return;
        };
        let blink = (self.ms + if facing < 0. { 2200 } else { 600 }) % 3870 < 102;
        let talking = role.id == self.scene.speaker && self.ms % 330 < 182;
        let selected = if blink {
            rig.faces.get("blink")
        } else if talking {
            rig.faces.get("talk")
        } else {
            None
        }
        .or_else(|| rig.faces.get(&role.mood))
        .or_else(|| rig.faces.get("calm"));
        let c = if focus { 255. } else { 158. };
        let (red, green, blue) = (
            lerp(c, 44., self.shade) as u8,
            lerp(c, 25., self.shade) as u8,
            lerp(c, 29., self.shade) as u8,
        );
        for (i, track) in tracks.iter().enumerate() {
            if rig.faces.values().any(|k| *k == i) && selected != Some(&i) {
                continue;
            }
            let Some([_, dx, dy, rot, sx, sy, alpha]) = key_at(track, t) else {
                continue;
            };
            if alpha <= 0.01 || sx.abs() < 0.001 || sy.abs() < 0.001 {
                continue;
            }
            let [u, v, w, h] = rig.parts[i];
            let src = rect(u, v, w * (sx * dir).signum(), h * sy.signum());
            let d = self.rect(
                x + dir * dx * scale,
                y + dy * scale,
                w * sx.abs() * scale,
                h * sy.abs() * scale,
            );
            let origin = Vector2 {
                x: d.width * 0.5,
                y: d.height * 0.5,
            };
            unsafe {
                rl::DrawTexturePro(
                    actor.sheet.0,
                    src,
                    d,
                    origin,
                    dir * rot,
                    rgba(red, green, blue, alpha),
                )
            }
        }
    }
    fn ambient(&self) {
        let fx = self.scene.effect.as_str();
        let t = self.t;
        let dark = match fx {
            "blackout" => 0.84,
            "dark" => 0.42,
            _ => 0.12,
        };
        self.overlay(rgba(7, 26, 40, dark));
        if self.shade > 0.001 {
            let p = self.shade;
            self.overlay(rgba(214, 133, 69, p));
            self.disk(640., 258., 385., rgba(255, 209, 129, 0.63 * p));
            self.disk(640., 258., 242., rgba(255, 239, 176, 0.83 * p));
            for i in 0..15 {
                let x = (i * 103 - 96) as f32;
                let y = (i * 97 % 130 + 30) as f32;
                unsafe {
                    rl::DrawTriangle(
                        self.point(x, 0.),
                        self.point(x + 44., y * p),
                        self.point(x + 110., 0.),
                        rgba(85, 38, 28, p * 0.54),
                    )
                }
            }
        }
        let particles = match fx {
            "rain" | "snow" | "ash" | "embers" | "eruption" | "sparkle" | "stars" | "leaves"
            | "finale" => 35,
            _ => 9,
        };
        for i in 0..particles {
            let seed = i as f32;
            let speed = match fx {
                "rain" => 1.12,
                "snow" | "leaves" | "ash" => 0.18,
                _ => 0.052,
            };
            let f = (seed * 0.37 + t * speed * (1. + 0.12 * (i % 4) as f32)).fract();
            let x = 35. + (i * 327 % 1230) as f32 + 22. * (1.8 * t + seed).sin();
            let y = if matches!(fx, "rain" | "snow" | "leaves" | "ash") {
                720. * f
            } else {
                720. * (1. - f)
            };
            let intensity = (std::f32::consts::PI * f).sin();
            let color = match fx {
                "ash" | "embers" | "eruption" => rgba(255, 134, 53, 0.85 * intensity),
                "leaves" | "finale" => rgba(247, 205, 101, 0.85 * intensity),
                _ => rgba(242, 248, 233, intensity * 0.72),
            };
            let r = 1. + (i % 4) as f32;
            match fx {
                "rain" | "wind" => unsafe {
                    rl::DrawLineEx(
                        self.point(x, y),
                        self.point(x + 12., y - if fx == "rain" { 44. } else { 3. }),
                        1.8 * self.unit,
                        color,
                    )
                },
                "sparkle" | "stars" => {
                    self.disk(x, y, r * (1. + (t * 4. + seed).cos()), color);
                }
                _ => self.disk(x, y, r, color),
            }
        }
        if matches!(fx, "steam" | "water" | "geyser" | "spout" | "waves") {
            for i in 0..18 {
                let f = (i as f32 * 0.136 + t * 0.5).fract();
                let x = 640. + (t + i as f32).sin() * 126.;
                if fx == "steam" {
                    self.disk(
                        x,
                        480. - 210. * f,
                        12. + 25. * f,
                        rgba(253, 244, 222, (1. - f) * 0.14),
                    )
                } else {
                    let y = 505.
                        - if fx == "waves" {
                            8. * (x + t * 3.).sin()
                        } else {
                            (std::f32::consts::PI * f).sin()
                                * if fx == "spout" || fx == "geyser" {
                                    425.
                                } else {
                                    100.
                                }
                        };
                    self.disk(x, y, 4., rgba(151, 236, 241, 0.72 * (1. - f)));
                }
            }
        }
        if matches!(fx, "lantern" | "ballfire" | "glow") {
            let x = 410. + self.progress * 94.;
            for radius in [90., 55., 12.] {
                self.disk(
                    x,
                    297. - self.progress * 58.,
                    radius,
                    rgba(255, 201, 90, if radius < 15. { 0.94 } else { 0.17 }),
                )
            }
        }
        if fx == "gulls" {
            for i in 0..5 {
                let x = 85. + i as f32 * 77. + self.t * 41.;
                let y = 151. - (i * 49 % 90) as f32;
                for side in [-1., 1.] {
                    unsafe {
                        rl::DrawLineEx(
                            self.point(x, y),
                            self.point(x + 20. * side, y + 9. * (self.t * 4. + i as f32).sin()),
                            3. * self.unit,
                            rgba(39, 56, 59, 0.76),
                        )
                    }
                }
            }
        }
    }
    fn foreground(&self) {
        match self.scene.effect.as_str() {
            "lightning" | "flash" => self.overlay(rgba(
                248,
                247,
                243,
                (self.t * 4.7).sin().max(0.).powi(40) * 0.57,
            )),
            "echo" => {
                for i in 0..4 {
                    let p = (self.t * 0.6 + i as f32 * 0.25).fract();
                    let o = self.point(640., 301.);
                    unsafe {
                        rl::DrawCircleLines(
                            o.x as i32,
                            o.y as i32,
                            230. * p * self.unit,
                            rgba(204, 243, 247, 1. - p),
                        )
                    }
                }
            }
            _ => (),
        }
        // The swap occurs behind the brightest instant of the cloth.
        if self.shade > 0.84 {
            self.overlay(rgba(255, 217, 147, (self.shade - 0.84) / 0.16))
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn samples_constant_and_moving_joints() {
        let keys = [[0., 2., 0., 20., 1., 1., 1.], [1., 6., 0., 60., 1., 1., 0.]];
        assert_eq!(key_at(&[], 0.), None);
        assert_eq!(key_at(&keys[..1], 0.7), Some(keys[0]));
        assert_eq!(key_at(&keys, 0.5), Some([0.5, 4., 0., 40., 1., 1., 0.5]));
    }
}
