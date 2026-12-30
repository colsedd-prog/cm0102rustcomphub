//! Option `sidebar_crest`: the badge of the manager's club, or of his national team, in the side bar, below the menu. Which picture is
//! whose comes from `Pictures\sidebar.cfg`, a file that packs of pictures already have. It is chosen and read when a screen is
//! made, and goes on it as one more picture of the game's (`Guio::draw`), mixed with what the bar has behind it.
use super::*;
use cm0102_base::win::{GetProcAddress, LoadLibraryA};
use cm0102_central::json::file_text;
use core::ffi::{c_void, CStr};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

pub(crate) static OPTIONS: &[GameOption] = &[GameOption { key: "sidebar_crest", label: "Badge in the side bar", choices: OFF_ON }];

/// What the file says: where the badge goes, if it does (across, down and the size, in the measure of 800 x 600), and the pictures of
/// each club and of each national team, by its name in small letters.
#[derive(Debug, Default, PartialEq)]
struct Pictures {
    place: [Option<i32>; 3],
    clubs: Vec<(String, Vec<String>)>,
    nations: Vec<(String, Vec<String>)>,
}

impl Pictures {
    fn read(text: &str) -> Pictures {
        let (mut said, mut section) = (Pictures::default(), String::new());
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with(['#', ';'])) {
            if line.starts_with('[') {
                section = line.to_lowercase();
                continue;
            }
            let Some((name, value)) = line.split_once(':').map(|(name, value)| (name.trim().to_lowercase(), value)) else { continue };
            let files = || value.split(',').map(|f| f.trim().to_string()).filter(|f| !f.is_empty()).collect::<Vec<_>>();
            match &section[..] {
                "" => ["x", "y", "size"].iter().zip(&mut said.place).filter(|(word, _)| **word == name).for_each(|(_, n)| *n = value.trim().parse().ok()),
                "[clubs]" => said.clubs.push((name, files())),
                "[nations]" => said.nations.push((name, files())),
                _ => {}
            }
        }
        said
    }

    /// The pictures of who has one of these names.
    fn of(&self, nation: bool, names: &[String]) -> &[String] {
        let list = if nation { &self.nations } else { &self.clubs };
        names.iter().find_map(|name| list.iter().find(|(of, files)| *of == name.to_lowercase() && !files.is_empty())).map_or(&[], |(_, files)| files)
    }
}

/// A file of the folder of the pictures, wherever the program is working now.
unsafe fn in_the_folder(file: &str) -> PathBuf {
    let folder = central_names::text(exe::utils_get_folder_for_key(BADGE_PICTURES_KEY));
    std::env::current_exe().unwrap_or_default().with_file_name(folder).join(file)
}

/// The picture for who is at the screen. One who has several shows one a day, in turn.
unsafe fn picture_of_the_manager(pictures: &Pictures) -> Option<PathBuf> {
    let manager = tel26_slot_manager();
    if manager.is_null() {
        return None;
    }
    let (club, nation) = (manager.club_job(), manager.national_job());
    let team = if club.is_null() { nation } else { club };
    if team.is_null() {
        return None;
    }
    let mut names = vec![team.addr() + club::NAME, exe::club_get_english_name(team), team.addr() + club::SHORT_NAME];
    if club.is_null() && !nation.nation().is_null() {
        names.push(nation.nation().addr() + 4);
    }
    let names: Vec<String> = names.into_iter().filter(|name| *name != 0).map(|name| central_names::text(name)).collect();
    let files = pictures.of(club.is_null(), &names);
    if files.is_empty() {
        // the badges the game itself knows, of the Spanish clubs
        let mut path = [0u8; 0x104];
        return (find_club_badge_picture_path(team.addr(), path.as_mut_ptr() as u32) != 0).then(|| in_the_folder("").with_file_name(central_names::text(path.as_ptr() as u32)));
    }
    let day = opt_club::today() - cm0102_central::rounds::Day::new(1, 1, 2000);
    Some(in_the_folder(&files[day.rem_euclid(files.len() as i32) as u32 as usize]))
}

/// A picture as its dots, from the top: the blue, the green, the red, and how much it hides of what is behind.
struct Dots {
    width: i32,
    height: i32,
    dots: Vec<[u8; 4]>,
}

/// The badge that is on the screen, or the last one: its file, the size of its place and the dots, when they could be read.
static LAST: Mutex<Option<(PathBuf, i32, Option<Dots>)>> = Mutex::new(None);

/// What the item of the badge has for the name of a picture.
const NAME: &CStr = c"\x01badge";

/// Puts it in the bar, below the area of the menu.
pub(crate) unsafe fn add(menu: u32) {
    static PICTURES: OnceLock<Pictures> = OnceLock::new();
    if !option_on!("sidebar_crest") {
        return;
    }
    let pictures = PICTURES.get_or_init(|| Pictures::read(&file_text(&std::fs::read(in_the_folder("sidebar.cfg")).unwrap_or_default())));
    let Some(file) = picture_of_the_manager(pictures) else { return };
    let display = current_human_display();
    let area = display_area_at(display, menu as i16);
    let last = display_item_at(display, read_i16(area + area_fields::ITEM_LIST + (read_i16(area + area_fields::ITEM_COUNT).max(1) as u32 - 1) * 2));
    let below = 10 + (read_i32(last + display_item::ROW) + 1) * 581 / 13 + 3;
    let [x, y, size] = pictures.place;
    let size = size.unwrap_or(80).clamp(8, BAR);
    let (x, y) = (x.unwrap_or((BAR - size) / 2).clamp(0, BAR - size), y.unwrap_or(below));
    let place = [x, y, x + size - 1, y + size - 1].map(|n| n as u32);
    let [x1, y1, x2, y2] = if display_coords_scaled() { scale_rect(place) } else { place }.map(|n| n as i32);
    let side = (x2 - x1).min(y2 - y1) + 1;

    let mut shown = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if shown.as_ref().is_none_or(|(of, large, _)| *of != file || *large != side) {
        let dots = load(&file, side);
        if dots.is_none() {
            linha(&format!("option sidebar_crest: no picture in {}", file.display()));
        }
        *shown = Some((file, side, dots));
    }
    if shown.as_ref().is_some_and(|(.., dots)| dots.is_some()) {
        let [x1, y1, x2, y2] = place.map(|n| n as u32);
        menubar_item([0x400, x1, y1, x2, y2, 0, 0, 1, 0, 0, 0xc, 1, 0, NAME.as_ptr() as u32, 0, 0, 0, u32::MAX]);
    }
}

/// The width of the bar.
const BAR: i32 = 0x59;

/// In `Guio::draw`: the image of the item of the badge, what is behind it with the badge in the middle; `None` for any other item.
pub(crate) unsafe fn image_of(item: u32) -> Option<u32> {
    if !guio_same_c_string(item + display_item::TEXT, NAME.as_ptr() as u32) {
        return None;
    }
    let [x1, y1, x2, y2] = [display_item::X1, display_item::Y1, display_item::X2, display_item::Y2].map(|at| read_i32(item + at));
    let behind = || exe::gui_save_screen_image(x1, y1, x2, y2, 0u32);
    let image = crate::allocator::aside(behind).unwrap_or_else(behind);
    if let (true, Some((.., Some(badge)))) = (image != 0, &*LAST.lock().unwrap_or_else(|e| e.into_inner())) {
        let (width, height, pixels) = (read_i32(image), read_i32(image + 4), read_usize(image + gui_image::PIXELS));
        let (left, top) = ((width - badge.width) / 2, (height - badge.height) / 2);
        for (k, dot) in badge.dots.iter().enumerate() {
            let (x, y) = (left + k as i32 % badge.width, top + k as i32 / badge.width);
            if (0..width).contains(&x) && (0..height).contains(&y) {
                let at = pixels + (y * width + x) as u32 * 2;
                let [r, g, b] = mixed(*dot, unpack_pixel(read_u16(at) as u32, SCREEN_PIXEL_FORMAT));
                write_u16(at, pack_pixel(r, g, b, SCREEN_PIXEL_FORMAT));
            }
        }
    }
    Some(image)
}

/// The red, the green and the blue of a dot over what is behind it.
fn mixed([b, g, r, a]: [u8; 4], behind: [u8; 3]) -> [u8; 3] {
    let mix = |over: u8, under: u8| ((over as u32 * a as u32 + under as u32 * (255 - a as u32) + 127) / 255) as u8;
    [mix(r, behind[0]), mix(g, behind[1]), mix(b, behind[2])]
}

/// A picture of the game's format as its dots: what is pink (all red and all blue) is not part of it.
unsafe fn load_rgn(file: &Path) -> Option<Dots> {
    let path = cm0102_central::database::bytes(&file.to_string_lossy());
    let image = exe::gui_load_rgn_picture(path.as_ptr() as u32, 0u32);
    if image == 0 {
        return None;
    }
    let (width, height, pixels) = (read_i32(image), read_i32(image + 4), read_usize(image + gui_image::PIXELS));
    let pink = pack_pixel(0xff, 0, 0xff, SCREEN_PIXEL_FORMAT);
    let dot = |k: u32| {
        let pixel = read_u16(pixels + k * 2);
        let [r, g, b] = unpack_pixel(pixel as u32, SCREEN_PIXEL_FORMAT);
        [b, g, r, if pixel == pink { 0 } else { 0xff }]
    };
    let dots = (0..(width * height).max(0) as u32).map(dot).collect();
    exe::gui_free_image(image);
    Some(Dots { width, height, dots })
}

/// The size of a picture that fits whole in a square.
fn fitted(width: i32, height: i32, side: i32) -> (i32, i32) {
    let most = width.max(height).max(1);
    ((width * side / most).max(1), (height * side / most).max(1))
}

/// The picture of a file in the largest size that fits in a square of `side`. Windows reads the PNG, the JPG, the BMP and the GIF, and
/// makes them smaller; of an RGN with a PNG of the same name beside it, it is the PNG.
unsafe fn load(file: &Path, side: i32) -> Option<Dots> {
    /// The colours of the dots of an image, as `Dots` has them.
    const DOTS: i32 = 0x26_200a;
    #[repr(C)]
    struct Start {
        version: u32,
        told: usize, // (a pointer to Windows, and so are its handles below)
        no_thread: i32,
        no_codecs: i32,
    }
    let png = file.with_extension("png");
    let rgn = file.extension().is_some_and(|e| e.eq_ignore_ascii_case("rgn"));
    let file = if rgn && png.exists() { &png } else { file };
    let own = if rgn && !png.exists() { Some(load_rgn(file)?) } else { None };

    let library = LoadLibraryA(c"gdiplus.dll".as_ptr() as *const u8);
    let find = |name: &CStr| Some(GetProcAddress(library, name.as_ptr() as *const u8)).filter(|f| !library.is_null() && !f.is_null());
    macro_rules! of_windows {
        ($name:literal, ($($kind:ty),*)) => { core::mem::transmute::<*mut c_void, unsafe extern "system" fn($($kind),*) -> i32>(find($name)?) };
    }
    let start = of_windows!(c"GdiplusStartup", (*mut usize, *const Start, usize));
    let stop = of_windows!(c"GdiplusShutdown", (usize));
    let from_file = of_windows!(c"GdipCreateBitmapFromFile", (*const u16, *mut usize));
    let from_dots = of_windows!(c"GdipCreateBitmapFromScan0", (i32, i32, i32, i32, *const u8, *mut usize));
    let width_of = of_windows!(c"GdipGetImageWidth", (usize, *mut i32));
    let height_of = of_windows!(c"GdipGetImageHeight", (usize, *mut i32));
    let pen_on = of_windows!(c"GdipGetImageGraphicsContext", (usize, *mut usize));
    let set_smooth = of_windows!(c"GdipSetInterpolationMode", (usize, i32));
    let set_centres = of_windows!(c"GdipSetPixelOffsetMode", (usize, i32));
    let draw = of_windows!(c"GdipDrawImageRectI", (usize, usize, i32, i32, i32, i32));
    let drop_pen = of_windows!(c"GdipDeleteGraphics", (usize));
    let drop_image = of_windows!(c"GdipDisposeImage", (usize));

    let mut token = 0usize;
    if start(&mut token, &Start { version: 1, told: 0, no_thread: 0, no_codecs: 0 }, 0) != 0 {
        return None;
    }
    let (mut whole, mut small, mut pen, mut width, mut height) = (0usize, 0usize, 0usize, 0, 0);
    match &own {
        Some(own) => from_dots(own.width, own.height, own.width * 4, DOTS, own.dots.as_ptr() as *const u8, &mut whole),
        None => from_file(std::os::windows::ffi::OsStrExt::encode_wide(file.as_os_str()).chain([0]).collect::<Vec<u16>>().as_ptr(), &mut whole),
    };
    let read = whole != 0 && width_of(whole, &mut width) == 0 && height_of(whole, &mut height) == 0;
    (width, height) = fitted(width, height, side);
    let mut dots = vec![[0u8; 4]; (width * height) as u32 as usize]; // the small one is drawn in these dots themselves
    from_dots(width, height, width * 4, DOTS, dots.as_mut_ptr() as *const u8, &mut small);
    let ready = read && small != 0 && pen_on(small, &mut pen) == 0 && set_smooth(pen, 7) == 0 && set_centres(pen, 2) == 0 && draw(pen, whole, 0, 0, width, height) == 0;
    if pen != 0 {
        drop_pen(pen);
    }
    for image in [small, whole].into_iter().filter(|image| *image != 0) {
        drop_image(image);
    }
    stop(token);
    ready.then_some(Dots { width, height, dots })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_file_of_the_pictures_says() {
        let text = "# mine\r\nX: 3\r\nY: 370\r\nSize: 80\r\nRotateHourly: true\r\n\r\n[CLUBS]\r\nSport Club Corinthians Paulista: Escudos\\a.png\r\nGrêmio : b.png, c.rgn,\r\nEmpty:\r\n[Other]\r\nx: 9\r\n[NATIONS]\r\n# Brazil: no.png\r\nBrazil: br.png\r\n";
        let said = Pictures::read(text);
        assert_eq!(said.place, [Some(3), Some(370), Some(80)]);
        let of = |nation, names: &[&str]| said.of(nation, &names.iter().map(|n| n.to_string()).collect::<Vec<_>>()).to_vec();
        assert_eq!(of(false, &["Corinthians", "SPORT CLUB CORINTHIANS PAULISTA"]), ["Escudos\\a.png"], "by any of its names");
        assert_eq!(of(false, &["GRÊMIO"]), ["b.png", "c.rgn"]);
        assert_eq!((of(true, &["Brazil"]), of(false, &["Brazil"]), of(false, &["Empty"])), (vec!["br.png".to_string()], vec![], vec![]));
        assert_eq!(Pictures::read(""), Pictures::default());
    }

    #[test]
    fn a_badge_over_the_bar() {
        assert_eq!((fitted(500, 250, 80), fitted(20, 40, 80), fitted(1000, 1, 80)), ((80, 40), (40, 80), (80, 1)));
        assert_eq!(mixed([10, 20, 30, 0], [1, 2, 3]), [1, 2, 3], "nothing of it");
        assert_eq!(mixed([10, 20, 30, 255], [1, 2, 3]), [30, 20, 10]);
        assert_eq!(mixed([0, 0, 255, 128], [0, 0, 255]), [128, 0, 127]);
    }

    /// The library of Windows reads a file and gives its colours in the order and with the transparency the game mixes.
    #[test]
    fn a_picture_file() {
        const PNG: [u8; 74] = [0x89, 0x50, 0x4e, 0x47, 0xd, 0xa, 0x1a, 0xa, 0, 0, 0, 0xd, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 2, 0, 0, 0, 1, 8, 6, 0, 0, 0, 0xf4, 0x22, 0x7f, 0x8a, 0, 0, 0, 0x11, 0x49, 0x44,
            0x41, 0x54, 0x78, 0xda, 0x63, 0xf8, 0xcf, 0xc0, 0xf0, 0x9f, 0x81, 0x81, 0x81, 1, 0, 0xc, 0xfc, 1, 0xff, 0x80, 0xc2, 0xe8, 0x73, 0, 0, 0, 0, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82]; // red, and nothing
        let file = std::env::temp_dir().join(format!("cm0102_badge_{}.png", std::process::id()));
        std::fs::write(&file, PNG).unwrap();
        let dots = unsafe { load(&file, 2) };
        let missing = unsafe { load(&file.with_extension("none"), 2) };
        std::fs::remove_file(&file).unwrap();
        let dots = dots.unwrap();
        assert_eq!((dots.width, dots.height, dots.dots[0][3], dots.dots[1][3]), (2, 1, 255, 0));
        assert_eq!(dots.dots[0], [0, 0, 255, 255]);
        assert!(missing.is_none());
    }
}
