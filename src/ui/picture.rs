//! Pictures of the connected mouse.
//!
//! In order of preference: a picture the user chose, VHUB's product photo when VGN VHUB is
//! installed on this PC (read straight out of its `app.asar`; GearLite ships none of VGN's
//! images), and otherwise a drawing in the body colour of the model.
//!
//! Files are read and decoded on a worker thread. Decoding uses the Windows Imaging Component,
//! which already knows WebP, PNG and JPEG, so no image library is linked in.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use eframe::egui::{self, pos2, vec2, Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke};

use crate::mouse::vgn::Look;
use crate::mouse::MouseState;

/// Width / height of VHUB's photos and of the drawing.
pub const ASPECT: f32 = 0.618;
/// Pictures are scaled down to this many pixels in height before they become a texture.
const MAX_H: u32 = 720;
const MAX_W: u32 = 720;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The user's own file: may show anything, from any angle.
    Custom,
    /// VHUB's top view; all of them share the same framing.
    Vhub,
}

enum State {
    Loading(Receiver<Option<(Source, egui::ColorImage)>>),
    Ready(Source, egui::TextureHandle),
    Missing,
}

/// The picture of the mouse on screen, loaded once per model.
pub struct Pictures {
    current: Option<(String, State)>,
    /// Where the user's own pictures are kept. `None` in demo mode, which never uses them.
    pub custom_dir: Option<PathBuf>,
}

impl Default for Pictures {
    fn default() -> Self {
        let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
        Self { current: None, custom_dir: appdata.map(|d| d.join("GearLite").join("images")) }
    }
}

impl Pictures {
    pub fn get(&mut self, ctx: &egui::Context, st: &MouseState) -> Option<(Source, egui::TextureHandle)> {
        let key = model_key(st);
        if self.current.as_ref().is_none_or(|(k, _)| *k != key) {
            let (tx, rx) = mpsc::channel();
            let (ctx, photo, own) = (ctx.clone(), st.look.photo, self.custom_dir.as_ref().map(|d| d.join(&key)));
            std::thread::spawn(move || {
                let _ = tx.send(load(own.as_deref(), photo));
                ctx.request_repaint();
            });
            self.current = Some((key, State::Loading(rx)));
        }
        let (_, state) = self.current.as_mut()?;
        if let State::Loading(rx) = state {
            match rx.try_recv() {
                Err(TryRecvError::Empty) => return None,
                Ok(Some((source, img))) => {
                    let opts = egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
                    *state = State::Ready(source, ctx.load_texture("mouse_picture", img, opts));
                }
                Ok(None) | Err(TryRecvError::Disconnected) => *state = State::Missing,
            }
        }
        match state {
            State::Ready(source, tex) => Some((*source, tex.clone())),
            _ => None,
        }
    }

    #[cfg(debug_assertions)]
    pub fn loading(&self) -> bool {
        matches!(self.current, Some((_, State::Loading(_))))
    }

    /// Use `file` for this model from now on. It is copied, so the original can be moved.
    pub fn set_custom(&mut self, st: &MouseState, file: &Path) -> Result<(), String> {
        let bytes = read_limited(file).ok_or("The picture could not be read (32 MB at most)")?;
        if decode(&bytes).is_none() {
            return Err("Windows can't open this file as a picture".into());
        }
        let dir = self.custom_dir.as_ref().ok_or("APPDATA is not set")?;
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        // No extension: the decoder looks at the content.
        std::fs::write(dir.join(model_key(st)), &bytes).map_err(|e| e.to_string())?;
        self.current = None;
        Ok(())
    }

    /// Go back to the standard picture. Only removes GearLite's own copy.
    pub fn clear_custom(&mut self, st: &MouseState) -> Result<(), String> {
        let dir = self.custom_dir.as_ref().ok_or("APPDATA is not set")?;
        std::fs::remove_file(dir.join(model_key(st))).map_err(|e| e.to_string())?;
        self.current = None;
        Ok(())
    }
}

/// Same key for a mouse on its cable and on its receiver whenever the mouse says what it is.
fn model_key(st: &MouseState) -> String {
    if (st.cid, st.mid) == (0, 0) {
        format!("{:04x}-{:04x}", st.vid, st.pid)
    } else {
        format!("{:04x}-c{}-m{}", st.vid, st.cid, st.mid)
    }
}

fn load(own: Option<&Path>, photo: &str) -> Option<(Source, egui::ColorImage)> {
    if let Some(img) = own.and_then(read_limited).and_then(|b| decode(&b)) {
        return Some((Source::Custom, img));
    }
    if photo.is_empty() {
        return None;
    }
    let bytes = vhub_archives().iter().find_map(|a| read_from_asar(a, photo))?;
    Some((Source::Vhub, decode(&bytes)?))
}

fn read_limited(file: &Path) -> Option<Vec<u8>> {
    const MAX: u64 = 32 << 20;
    let f = std::fs::File::open(file).ok()?;
    let mut out = Vec::new();
    f.take(MAX + 1).read_to_end(&mut out).ok()?;
    (out.len() as u64 <= MAX).then_some(out)
}

/// Where VHUB may be installed: for all users, or only for this one.
fn vhub_archives() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(exe) = crate::platform::vhub_exe_from_registry() {
        dirs.extend(exe.parent().map(Path::to_path_buf));
    }
    for (var, sub) in [("ProgramFiles", "VGN VHUB"), ("LOCALAPPDATA", "Programs\\VGN VHUB")] {
        if let Some(base) = std::env::var_os(var) {
            dirs.push(PathBuf::from(base).join(sub));
        }
    }
    dirs.into_iter().map(|d| d.join("resources").join("app.asar")).filter(|p| p.is_file()).collect()
}

#[derive(serde::Deserialize)]
struct AsarEntry {
    size: u64,
    offset: String,
}

/// Read one file out of an Electron archive: a JSON index, then all files back to back.
/// `name` must be unique in the archive (VHUB's asset names carry a content hash).
fn read_from_asar(archive: &Path, name: &str) -> Option<Vec<u8>> {
    let mut f = std::fs::File::open(archive).ok()?;
    let mut head = [0u8; 16];
    f.read_exact(&mut head).ok()?;
    let word = |i: usize| u32::from_le_bytes([head[i], head[i + 1], head[i + 2], head[i + 3]]) as u64;
    let (header_len, json_len) = (word(4), word(12));
    if json_len > 64 << 20 {
        return None;
    }
    let mut json = vec![0u8; json_len as usize];
    f.read_exact(&mut json).ok()?;
    let entry = asar_entry(std::str::from_utf8(&json).ok()?, name)?;
    drop(json);
    if entry.size > 8 << 20 {
        return None;
    }
    f.seek(SeekFrom::Start(8 + header_len + entry.offset.parse::<u64>().ok()?)).ok()?;
    let mut out = vec![0u8; entry.size as usize];
    f.read_exact(&mut out).ok()?;
    Some(out)
}

/// Finds the entry by text instead of building a tree for tens of thousands of files.
fn asar_entry(json: &str, name: &str) -> Option<AsarEntry> {
    let key = format!("\"{name}\":");
    let rest = &json[json.find(&key)? + key.len()..];
    serde_json::Deserializer::from_str(rest).into_iter::<AsarEntry>().next()?.ok()
}

#[cfg(not(windows))]
fn decode(_bytes: &[u8]) -> Option<egui::ColorImage> {
    None
}

#[cfg(windows)]
fn decode(bytes: &[u8]) -> Option<egui::ColorImage> {
    let (size, rgba) = wic::decode(bytes, MAX_W, MAX_H)?;
    let pixels = rgba.chunks_exact(4).map(|p| Color32::from_rgba_premultiplied(p[0], p[1], p[2], p[3])).collect();
    Some(egui::ColorImage { size: [size.0 as usize, size.1 as usize], pixels })
}

/// The few Windows Imaging Component calls needed to turn a file into pixels. windows-sys has
/// no COM interfaces, so methods are called by their position in the vtable (wincodec.h).
#[cfg(windows)]
mod wic {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use windows_sys::core::{GUID, HRESULT};
    use windows_sys::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
    };

    const CLSID_FACTORY: GUID = GUID::from_u128(0xcacaf262_9370_4615_a13b_9f5539da4c0a);
    const IID_FACTORY: GUID = GUID::from_u128(0xec5ec8a9_c395_4314_9c77_54d7a935ff70);
    const PRGBA32: GUID = GUID::from_u128(0x3cc4a650_a527_4d37_a916_3142c7ebedba);
    const PBGRA32: GUID = GUID::from_u128(0x6fddc324_4e03_4bfe_b185_3d77768dc910);

    /// An owned COM pointer, released on drop.
    struct Com(*mut c_void);

    impl Com {
        /// Method `n` of the object's vtable.
        unsafe fn method<F: Copy>(&self, n: usize) -> F {
            const { assert!(size_of::<F>() == size_of::<*const c_void>()) };
            unsafe {
                let vtable = *(self.0 as *const *const *const c_void);
                std::mem::transmute_copy(&*vtable.add(n))
            }
        }

        /// Call a method that only returns a new object through its last argument.
        unsafe fn create(&self, n: usize) -> Option<Com> {
            let f: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT = unsafe { self.method(n) };
            let mut out = null_mut();
            (unsafe { f(self.0, &mut out) } >= 0 && !out.is_null()).then_some(Com(out))
        }
    }

    impl Drop for Com {
        fn drop(&mut self) {
            unsafe {
                let release: unsafe extern "system" fn(*mut c_void) -> u32 = self.method(2);
                release(self.0);
            }
        }
    }

    struct Apartment;

    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() };
        }
    }

    /// Decode to premultiplied RGBA, scaled down to fit `max_w` × `max_h`.
    pub fn decode(bytes: &[u8], max_w: u32, max_h: u32) -> Option<((u32, u32), Vec<u8>)> {
        type Size = unsafe extern "system" fn(*mut c_void, *mut u32, *mut u32) -> HRESULT;
        type FromMemory = unsafe extern "system" fn(*mut c_void, *const u8, u32) -> HRESULT;
        type FromStream =
            unsafe extern "system" fn(*mut c_void, *mut c_void, *const GUID, u32, *mut *mut c_void) -> HRESULT;
        type GetFrame = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> HRESULT;
        type Convert =
            unsafe extern "system" fn(*mut c_void, *mut c_void, *const GUID, u32, *mut c_void, f64, u32) -> HRESULT;
        type Scale = unsafe extern "system" fn(*mut c_void, *mut c_void, u32, u32, u32) -> HRESULT;
        type CopyPixels = unsafe extern "system" fn(*mut c_void, *const c_void, u32, u32, *mut u8) -> HRESULT;

        unsafe {
            // Fails when this thread already runs COM in another mode; COM works then too, but
            // must not be shut down from here.
            let _com = (CoInitializeEx(null(), COINIT_MULTITHREADED as u32) >= 0).then_some(Apartment);

            let mut raw = null_mut();
            if CoCreateInstance(&CLSID_FACTORY, null_mut(), CLSCTX_INPROC_SERVER, &IID_FACTORY, &mut raw) < 0 {
                return None;
            }
            let factory = Com(raw);
            let stream = factory.create(14)?; // CreateStream
            if stream.method::<FromMemory>(16)(stream.0, bytes.as_ptr(), u32::try_from(bytes.len()).ok()?) < 0 {
                return None;
            }
            let mut raw = null_mut();
            if factory.method::<FromStream>(4)(factory.0, stream.0, null(), 0, &mut raw) < 0 {
                return None;
            }
            let decoder = Com(raw);
            let mut raw = null_mut();
            if decoder.method::<GetFrame>(13)(decoder.0, 0, &mut raw) < 0 {
                return None;
            }
            let frame = Com(raw);

            let convert = |source: &Com, format: &GUID| -> Option<Com> {
                let c = factory.create(10)?; // CreateFormatConverter
                (c.method::<Convert>(8)(c.0, source.0, format, 0, null_mut(), 0.0, 0) >= 0).then_some(c)
            };
            // Premultiplied before scaling, so transparent pixels don't bleed into the edges.
            let source = convert(&frame, &PBGRA32)?;
            let (mut w, mut h) = (0u32, 0u32);
            if source.method::<Size>(3)(source.0, &mut w, &mut h) < 0 || w == 0 || h == 0 {
                return None;
            }
            let scale = (max_w as f64 / w as f64).min(max_h as f64 / h as f64).min(1.0);
            let (tw, th) = (((w as f64 * scale) as u32).max(1), ((h as f64 * scale) as u32).max(1));
            let scaler = factory.create(11)?; // CreateBitmapScaler
            const FANT: u32 = 3; // averages when shrinking
            if scaler.method::<Scale>(8)(scaler.0, source.0, tw, th, FANT) < 0 {
                return None;
            }
            // The scaler picks its own channel order, so RGBA is asked for last.
            let rgba = convert(&scaler, &PRGBA32)?;
            let mut out = vec![0u8; (tw * th * 4) as usize];
            if rgba.method::<CopyPixels>(7)(rgba.0, null(), tw * 4, out.len() as u32, out.as_mut_ptr()) < 0 {
                return None;
            }
            Some(((tw, th), out))
        }
    }
}

// ---------------------------------------------------------------------------------------
// Painting
// ---------------------------------------------------------------------------------------

/// Paint the photo, or the drawing when there is none, as large as fits in `rect`.
pub fn paint(p: &Painter, rect: Rect, look: Look, photo: Option<&egui::TextureHandle>, opacity: f32) {
    match photo {
        Some(tex) => {
            let size = tex.size_vec2();
            let k = (rect.width() / size.x).min(rect.height() / size.y);
            let r = Rect::from_center_size(rect.center(), size * k);
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            p.image(tex.id(), r, uv, Color32::WHITE.gamma_multiply(opacity));
        }
        None => Drawing::new(rect).paint(p, look.body, opacity),
    }
}

/// Half the body width at each height, both as a fraction of the body length. Measured from
/// a typical symmetrical shell: rounded front, slight waist, wider back.
const PROFILE: [(f32, f32); 17] = [
    (0.000, 0.105),
    (0.006, 0.150),
    (0.020, 0.186),
    (0.045, 0.212),
    (0.090, 0.232),
    (0.180, 0.243),
    (0.340, 0.243),
    (0.480, 0.240),
    (0.600, 0.248),
    (0.710, 0.256),
    (0.800, 0.248),
    (0.870, 0.222),
    (0.925, 0.182),
    (0.962, 0.138),
    (0.985, 0.090),
    (0.996, 0.046),
    (1.000, 0.000),
];

fn half_width(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    let i = PROFILE.windows(2).position(|w| v <= w[1].0).unwrap_or(PROFILE.len() - 2);
    let slope = |a: usize, b: usize| (PROFILE[b].1 - PROFILE[a].1) / (PROFILE[b].0 - PROFILE[a].0);
    let tangent = |k: usize| match k {
        0 => slope(0, 1),
        k if k == PROFILE.len() - 1 => slope(k - 1, k),
        // Zero at peaks, otherwise the gentler side: keeps the curve from overshooting.
        k => {
            let (l, r) = (slope(k - 1, k), slope(k, k + 1));
            if l * r <= 0.0 { 0.0 } else { 2.0 * l * r / (l + r) }
        }
    };
    let ((x0, y0), (x1, y1)) = (PROFILE[i], PROFILE[i + 1]);
    let h = x1 - x0;
    let t = (v - x0) / h;
    let (t2, t3) = (t * t, t * t * t);
    y0 * (2.0 * t3 - 3.0 * t2 + 1.0)
        + h * tangent(i) * (t3 - 2.0 * t2 + t)
        + y1 * (3.0 * t2 - 2.0 * t3)
        + h * tangent(i + 1) * (t3 - t2)
}

/// Where the two main buttons end.
const SPLIT: f32 = 0.47;
/// Half width of the groove in the middle.
const GROOVE: f32 = 0.034;

/// A mouse seen from above, drawn with the same framing as VHUB's photos.
pub struct Drawing {
    rect: Rect,
    /// Body length in points.
    h: f32,
}

impl Drawing {
    pub fn new(rect: Rect) -> Self {
        let h = rect.height().min(rect.width() / ASPECT);
        Self { rect: Rect::from_center_size(rect.center(), vec2(h * ASPECT, h)), h }
    }

    /// Point at `x` body lengths from the centre line and `v` (0..=1) from front to back.
    pub fn at(&self, x: f32, v: f32) -> Pos2 {
        pos2(self.rect.center().x + x * self.h, self.rect.top() + v * self.h)
    }

    /// Strip from `v0` to `v1` between two x limits, coloured per vertex.
    fn fill(&self, v0: f32, v1: f32, x: impl Fn(f32) -> (f32, f32), color: impl Fn(f32, f32) -> Color32) -> Mesh {
        let (rows, cols) = (((v1 - v0) * 90.0).ceil().max(4.0) as u32, 20u32);
        let mut m = Mesh::default();
        for r in 0..=rows {
            let v = v0 + (v1 - v0) * r as f32 / rows as f32;
            let (a, b) = x(v);
            for c in 0..=cols {
                let px = a + (b - a) * c as f32 / cols as f32;
                m.colored_vertex(self.at(px, v), color(px, v));
                if r > 0 && c > 0 {
                    let i = r * (cols + 1) + c;
                    let up = i - (cols + 1);
                    m.add_triangle(up - 1, up, i - 1);
                    m.add_triangle(up, i, i - 1);
                }
            }
        }
        m
    }

    fn outline(&self, grow: f32) -> Vec<Pos2> {
        // Denser near the rounded ends, where the width changes fastest.
        let vs: Vec<f32> = (0..=64).map(|i| 0.5 - 0.5 * (i as f32 / 64.0 * std::f32::consts::PI).cos()).collect();
        let right = vs.iter().map(|&v| self.at(half_width(v) + grow, v));
        let left = vs.iter().rev().map(|&v| self.at(-half_width(v) - grow, v));
        right.chain(left).collect()
    }

    /// x limits of the left (0) or right (1) main button at height `v`.
    fn button_span(side: usize, v: f32) -> (f32, f32) {
        let w = half_width(v) - 0.012;
        if side == 0 { (-w, -GROOVE.min(w)) } else { (GROOVE.min(w), w) }
    }

    pub fn wheel(&self) -> Rect {
        Rect::from_center_size(self.at(0.0, 0.175), vec2(0.050, 0.135) * self.h)
    }

    pub fn dpi(&self) -> Rect {
        Rect::from_center_size(self.at(0.0, 0.325), vec2(0.036, 0.062) * self.h)
    }

    pub fn side(&self, front: bool) -> Rect {
        let v = if front { 0.365 } else { 0.505 };
        Rect::from_center_size(self.at(-half_width(v), v), vec2(0.026, 0.122) * self.h)
    }

    /// Which main button is under `p`: 0 left, 1 right.
    pub fn main_button_at(&self, p: Pos2) -> Option<usize> {
        let x = (p.x - self.rect.center().x) / self.h;
        let v = (p.y - self.rect.top()) / self.h;
        ((0.0..SPLIT).contains(&v) && x.abs() < half_width(v)).then_some((x > 0.0) as usize)
    }

    /// Tint one main button, e.g. because it is selected.
    pub fn tint_button(&self, p: &Painter, side: usize, color: Color32) {
        p.add(self.fill(0.012, SPLIT - 0.006, |v| Self::button_span(side, v), |_, _| color));
    }

    pub fn paint(&self, p: &Painter, body: [u8; 3], opacity: f32) {
        let h = self.h;
        let base = [body[0] as f32, body[1] as f32, body[2] as f32];
        let light = base.iter().sum::<f32>() / 765.0;
        let mix = |k: f32, gloss: f32| -> Color32 {
            let c = base.map(|c| (c * k + 255.0 * gloss).clamp(0.0, 255.0) as u8);
            Color32::from_rgb(c[0], c[1], c[2]).gamma_multiply(opacity)
        };
        // Lit from the upper left: a soft band of gloss on the left, darker towards the rim.
        let shade = |x: f32, v: f32| {
            let u = (x / half_width(v).max(0.02)).clamp(-1.0, 1.0);
            let rim = u.abs().powi(6);
            let gloss = (-((u + 0.45) / 0.30).powi(2)).exp() * (0.55 + 0.45 * (1.0 - v));
            let back = ((v - 0.80) / 0.20).max(0.0);
            mix(
                1.0 - 0.10 * u - 0.38 * rim - 0.24 * back,
                (0.075 + 0.05 * light) * gloss + 0.02 * (1.0 - v),
            )
        };
        let line = if light > 0.45 { mix(0.52, 0.0) } else { Color32::from_black_alpha(200).gamma_multiply(opacity) };
        let edge = if light > 0.45 { mix(0.72, 0.0) } else { mix(1.1, 0.13) };

        // Shadow on the desk.
        for i in (1..=9).rev() {
            let (i, a) = (i as f32, 5 + 3 * (9 - i) as u8);
            let pts: Vec<Pos2> = self.outline(0.0045 * i).iter().map(|q| *q + vec2(0.0, 0.012 * h)).collect();
            p.add(Shape::Path(egui::epaint::PathShape {
                points: pts,
                closed: true,
                fill: Color32::TRANSPARENT,
                stroke: Stroke::new(0.011 * h, Color32::from_black_alpha(a).gamma_multiply(opacity)).into(),
            }));
        }
        // Side buttons stick out from under the shell.
        for front in [true, false] {
            let r = self.side(front);
            p.rect(
                r,
                egui::CornerRadius::same((0.011 * h).min(9.0) as u8),
                mix(0.70, 0.02),
                Stroke::new((0.004 * h).max(0.6), line),
                egui::StrokeKind::Inside,
            );
        }
        p.add(self.fill(0.0, 1.0, |v| (-half_width(v), half_width(v)), shade));
        p.add(Shape::closed_line(self.outline(0.0), Stroke::new((0.006 * h).max(0.8), edge)));

        // Main buttons: a seam around them and the split in the middle.
        let seam = Stroke::new((0.0048 * h).max(0.6), line);
        let n = 24;
        let curve = |v: f32| SPLIT + 0.012 * (1.0 - (v / 0.24).powi(2)); // sags towards the middle
        for side in [-1.0_f32, 1.0] {
            let step = |i: i32| i as f32 / n as f32;
            const ROUND: f32 = 0.045;
            let edge = |v: f32| half_width(v) - 0.020;
            let mut pts: Vec<Pos2> =
                (0..=n).map(|i| 0.030 + (SPLIT - ROUND - 0.030) * step(i)).map(|v| self.at(side * edge(v), v)).collect();
            // Rounded corner, then along the back of the button to the middle.
            let (from, corner, x0) = (edge(SPLIT - ROUND), edge(SPLIT), edge(SPLIT) - ROUND);
            pts.extend((1..8).map(|i| i as f32 / 8.0).map(|t| {
                let (a, b, c) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t), t * t);
                self.at(side * (a * from + b * corner + c * x0), a * (SPLIT - ROUND) + b * curve(corner) + c * curve(x0))
            }));
            pts.extend((0..=n).map(|i| x0 * (1.0 - step(i))).map(|x| self.at(side * x, curve(x))));
            p.add(Shape::line(pts, seam));
        }
        let wheel = self.wheel();
        p.line_segment([pos2(wheel.center().x, wheel.bottom()), self.at(0.0, SPLIT + 0.012)], seam);
        p.line_segment([self.at(-GROOVE, 0.0), self.at(-GROOVE, 0.10)], seam);
        p.line_segment([self.at(GROOVE, 0.0), self.at(GROOVE, 0.10)], seam);

        // Wheel in its well, with ribs.
        let round = |r: f32| egui::CornerRadius::same((r * h).clamp(1.0, 24.0) as u8);
        p.rect_filled(wheel.expand(0.008 * h), round(0.022), Color32::from_rgb(10, 10, 12).gamma_multiply(opacity));
        let rubber = if light > 0.45 { 62.0 } else { 104.0 };
        if h > 110.0 {
            // Ribs that catch the light in the middle of the roll and turn away at its ends.
            let n = 13;
            let step = wheel.height() / n as f32;
            for i in 0..n {
                let across = ((i as f32 + 0.5) / n as f32 * std::f32::consts::PI).sin();
                let g = (rubber * (0.28 + 0.72 * across)) as u8;
                let rib = Rect::from_min_size(
                    pos2(wheel.left(), wheel.top() + i as f32 * step),
                    vec2(wheel.width(), step * 0.62),
                )
                .shrink2(vec2((1.0 - across) * wheel.width() * 0.10, 0.0));
                p.rect_filled(rib, egui::CornerRadius::same(1), Color32::from_gray(g).gamma_multiply(opacity));
            }
        } else {
            p.rect_filled(wheel, round(0.018), Color32::from_gray(rubber as u8).gamma_multiply(opacity));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asar_index_is_searched_by_name() {
        let json = r#"{"files":{"a":{"files":{"x-1.webp":{"size":5,"integrity":{"blocks":["q"]},"offset":"17"},"y.js":{"size":1,"offset":"2"}}}}}"#;
        let e = asar_entry(json, "x-1.webp").unwrap();
        assert_eq!((e.size, e.offset.as_str()), (5, "17"));
        assert!(asar_entry(json, "x.webp").is_none());
        assert!(asar_entry(json, "a").is_none(), "folders have no size");
    }

    #[test]
    fn reads_one_file_from_an_archive() {
        let index = r#"{"files":{"one":{"size":3,"offset":"0"},"two":{"size":4,"offset":"3"}}}"#;
        let mut bytes = Vec::new();
        for n in [4u32, index.len() as u32 + 8, index.len() as u32 + 4, index.len() as u32] {
            bytes.extend(n.to_le_bytes());
        }
        bytes.extend(index.as_bytes());
        bytes.extend(b"abcDEFG");
        let file = std::env::temp_dir().join(format!("gearlite-test-{}.asar", std::process::id()));
        std::fs::write(&file, &bytes).unwrap();
        let two = read_from_asar(&file, "two");
        let missing = read_from_asar(&file, "three");
        std::fs::remove_file(&file).unwrap();
        assert_eq!(two.as_deref(), Some(&b"DEFG"[..]));
        assert_eq!(missing, None);
    }

    #[test]
    fn body_outline_is_smooth_and_closed() {
        assert!(half_width(1.0).abs() < 1e-6);
        for (v, w) in PROFILE {
            assert!((half_width(v) - w).abs() < 1e-5, "at {v}");
        }
        for i in 0..=1000 {
            let w = half_width(i as f32 / 1000.0);
            assert!((0.0..=0.2561).contains(&w), "overshoot at {i}: {w}");
        }
    }

    /// 2 × 1 pixels, 24 bit: blue, then red.
    #[cfg(windows)]
    fn small_bmp() -> Vec<u8> {
        let mut bmp = Vec::new();
        bmp.extend(b"BM");
        bmp.extend(62u32.to_le_bytes());
        bmp.extend([0u8; 4]);
        bmp.extend(54u32.to_le_bytes());
        bmp.extend(40u32.to_le_bytes());
        bmp.extend(2i32.to_le_bytes());
        bmp.extend(1i32.to_le_bytes());
        bmp.extend(1u16.to_le_bytes());
        bmp.extend(24u16.to_le_bytes());
        bmp.extend([0u8; 24]);
        bmp.extend([255, 0, 0, 0, 0, 255, 0, 0]);
        bmp
    }

    #[cfg(windows)]
    #[test]
    fn own_picture_is_copied_used_and_removed() {
        let dir = std::env::temp_dir().join(format!("gearlite-pics-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (original, text) = (dir.join("photo.bmp"), dir.join("notes.txt"));
        std::fs::write(&original, small_bmp()).unwrap();
        std::fs::write(&text, "hello").unwrap();
        let st = MouseState { vid: 0x3554, cid: 118, mid: 32, ..Default::default() };
        let mut pics = Pictures { current: None, custom_dir: Some(dir.join("own")) };

        assert!(pics.set_custom(&st, &text).is_err(), "not a picture");
        pics.set_custom(&st, &original).unwrap();
        let copy = dir.join("own").join(model_key(&st));
        assert!(matches!(load(Some(&copy), ""), Some((Source::Custom, _))));
        pics.clear_custom(&st).unwrap();
        assert!(load(Some(&copy), "").is_none());
        assert!(original.exists(), "the user's own file stays");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn windows_decodes_pictures_with_the_right_colours() {
        let img = decode(&small_bmp()).expect("Windows can read BMP");
        assert_eq!(img.size, [2, 1]);
        assert_eq!(img.pixels, vec![Color32::from_rgb(0, 0, 255), Color32::from_rgb(255, 0, 0)]);
        assert!(decode(b"not a picture").is_none());
    }
}
