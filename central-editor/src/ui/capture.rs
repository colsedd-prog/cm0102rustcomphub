//! A page saved as an image, without a click, to look at the screens: `HUB_CAPTURE=file.png` (or `.bmp`, or a folder for
//! one image of each page) and `HUB_CAPTURE_PAGE=page;page`. The window opens outside the screen and closes at the end.
//!
//! Pages: `home`, `new-competition`, `new-nation`, `import=<file>`, `pack`, `database` (`database=<search>`), `menus` (and
//! `menus=uefa`, `menus=nation:bra`; a row of one is a place: "nation:bra@menu.3.items.0"), `catalogue` (`catalogue=bra/2026`,
//! `catalogue=bra/2026/bra_cup`, `catalogue=~<search>`), `<file>:<tab>` ("eng_prm:rules", "nation:eng:season"), and
//! `<file>@<place>` to go to a place ("eng_prm@rules.bench"). Also `HUB_CAPTURE_FOLDER` (the game's), `_CATALOGUE` (the
//! catalogue's), `_LANG` (en, pt), `_THEME` (dark, light), `_SIZE` (1440x900), `_SCROLL` (points) and `_MOUSE`: clicks and
//! drags before the image, "x,y" and "x,y>x,y", separated by spaces; "x,y>x,y..." stops with what is dragged in the hand.

use eframe::egui::{self, Event, PointerButton, Pos2, ViewportBuilder, ViewportCommand};
use eframe::icon_data::IconDataExt;
use std::path::{Path, PathBuf};

/// The frames a page takes to settle: the widths of one frame are used in the next.
const SETTLE: u32 = 8;

#[derive(Default)]
pub struct Capture {
    to: PathBuf,
    pages: Vec<String>,
    at: usize,
    frame: u32,
    pub folder: Option<PathBuf>,
    pub catalogue: Option<PathBuf>,
    pub english: bool,
    pub light: bool,
    pub scroll: Option<f32>,
    size: [f32; 2],
    mouse: Vec<Event>,
    waiting: Vec<Event>,
}

fn point(text: &str) -> Option<Pos2> {
    let (x, y) = text.split_once(',')?;
    Some(Pos2::new(x.trim().parse().ok()?, y.trim().parse().ok()?))
}

/// The events of "x,y" (a click), "x,y>x,y" (a drag) and "x,y>x,y..." (a drag without its end).
fn mouse(text: &str) -> Vec<Event> {
    let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() };
    text.split_whitespace().filter_map(|t| match t.split_once('>') {
        Some((a, b)) => point(a).zip(point(b.trim_end_matches('.'))).map(|(a, z)| {
            let on_the_way = (1..=4).map(|i| Event::PointerMoved(a + (z - a) * (i as f32 / 4.0)));
            [Event::PointerMoved(a), button(a, true)].into_iter().chain(on_the_way).chain((!b.ends_with("...")).then(|| button(z, false))).collect::<Vec<_>>()
        }),
        None => point(t).map(|p| vec![Event::PointerMoved(p), button(p, true), button(p, false)]),
    }).flatten().collect()
}

impl Capture {
    pub fn from_env() -> Option<Capture> {
        let var = |k: &str| std::env::var(format!("HUB_CAPTURE{k}")).ok().filter(|v| !v.is_empty());
        let to = PathBuf::from(var("")?);
        let size = var("_SIZE").and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some([w.parse().ok()?, h.parse().ok()?])
        });
        Some(Capture {
            to,
            pages: var("_PAGE").unwrap_or("home".into()).split(';').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect(),
            at: 0,
            frame: 0,
            folder: var("_FOLDER").map(PathBuf::from),
            catalogue: var("_CATALOGUE").map(PathBuf::from),
            english: var("_LANG").is_some_and(|l| l == "en"),
            light: var("_THEME").is_some_and(|t| t == "light"),
            scroll: var("_SCROLL").and_then(|s| s.parse().ok()),
            size: size.unwrap_or([1440.0, 900.0]),
            mouse: var("_MOUSE").map(|m| mouse(&m)).unwrap_or_default(),
            waiting: Vec::new(),
        })
    }

    /// Outside the screen, without taking the focus or a place in the task bar.
    pub fn viewport(&self, v: ViewportBuilder) -> ViewportBuilder {
        v.with_inner_size(self.size).with_position([-20000.0, -20000.0]).with_active(false).with_taskbar(false).with_decorations(false).with_clamp_size_to_monitor_size(false)
    }

    /// The page to open in this frame, when it is another one.
    pub fn page(&mut self) -> Option<String> {
        (self.frame == 0).then(|| {
            self.waiting = self.mouse.iter().rev().cloned().collect();
            self.pages.get(self.at).cloned()
        }).flatten()
    }

    /// One event of the mouse in each frame, once the page has settled.
    pub fn input(&mut self, raw: &mut egui::RawInput) {
        if self.frame > 3 {
            raw.events.extend(self.waiting.pop());
        }
    }

    pub fn step(&mut self, ctx: &egui::Context) {
        ctx.request_repaint();
        let image = ctx.input(|i| i.events.iter().find_map(|e| match e {
            Event::Screenshot { image, .. } => Some(image.clone()),
            _ => None,
        }));
        if let Some(image) = image {
            let page = self.pages.get(self.at).cloned().unwrap_or_default();
            let name: String = page.chars().map(|c| if c.is_ascii_alphanumeric() || "_-.".contains(c) { c } else { '-' }).collect();
            let path = if self.to.is_dir() { self.to.join(format!("{name}.png")) } else { self.to.clone() };
            if let Err(e) = write(&path, &image) {
                eprintln!("{}: {e}", path.display());
            }
            self.at += 1;
            self.frame = 0;
            if self.at >= self.pages.len() {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            return;
        }
        if self.at < self.pages.len() {
            self.frame += 1;
            if self.frame == SETTLE + 2 * self.mouse.len() as u32 {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
        }
    }
}

fn write(path: &Path, image: &egui::ColorImage) -> Result<(), String> {
    let [w, h] = image.size;
    let bytes = if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("bmp")) {
        let data = (w * h * 4) as u32;
        let mut out = b"BM".to_vec();
        [54 + data, 0, 54, 40, w as u32, (h as i32).wrapping_neg() as u32, 1 | 32 << 16, 0, data, 0, 0, 0, 0].iter().for_each(|n| out.extend(n.to_le_bytes()));
        image.pixels.iter().for_each(|p| out.extend([p.b(), p.g(), p.r(), 255]));
        out
    } else {
        let rgba = image.pixels.iter().flat_map(|p| [p.r(), p.g(), p.b(), 255]).collect();
        egui::IconData { rgba, width: w as u32, height: h as u32 }.to_png_bytes()?
    };
    std::fs::write(path, bytes).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mouse_and_the_images() {
        assert_eq!(mouse("10,20").len(), 3);
        assert_eq!(mouse("10,20 1,1>5,5").len(), 3 + 7);
        assert_eq!(mouse("1,1>5,5...").len(), 6);
        assert!(mouse("x").is_empty());
        let image = egui::ColorImage::new([3, 2], egui::Color32::RED);
        for (name, start) in [("hub_capture.bmp", &b"BM"[..]), ("hub_capture.png", &b"\x89PNG"[..])] {
            let path = std::env::temp_dir().join(name);
            write(&path, &image).unwrap();
            let bytes = std::fs::read(&path).unwrap();
            std::fs::remove_file(&path).unwrap();
            assert!(bytes.starts_with(start));
            if name.ends_with("bmp") {
                assert_eq!((bytes.len(), &bytes[54..58]), (54 + 3 * 2 * 4, &[0, 0, 255, 255][..]));
            }
        }
    }
}
