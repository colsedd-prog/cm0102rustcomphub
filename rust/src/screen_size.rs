//! The size of the standalone exe's screen, chosen in the Game Settings box and kept in `options.cfg` (`resolution = 1280x800`).
//! It counts when the game opens again: the exe takes the numbers of that size (`data::RESOLUTIONS`) before anything runs.
use cm0102_central::json::file_text;

/// The key in `options.cfg`. It is no option of the screens (`motor/options.rs`): it is of this computer, and a save does not have it.
pub const KEY: &str = "resolution";

/// The sizes there are numbers for (tools/dados_exe.py `SIZES`), after the original's.
pub const SIZES: [(i32, i32); 10] = [(800, 600), (1024, 600), (1024, 768), (1280, 720), (1280, 800), (1280, 1024), (1366, 768), (1400, 900), (1680, 1050), (1920, 1080)];

/// The value of the key in the text of an `options.cfg`, when it is a size there is.
pub fn in_text(text: &str) -> Option<(i32, i32)> {
    text.lines().filter_map(|line| line.split('#').next()?.split_once('=')).filter(|(key, _)| key.trim().eq_ignore_ascii_case(KEY)).find_map(|(_, value)| {
        let (w, h) = value.trim().split_once(['x', 'X'])?;
        let size = (w.trim().parse().ok()?, h.trim().parse().ok()?);
        SIZES.contains(&size).then_some(size)
    })
}

/// What `options.cfg` asks for, next to the exe.
pub fn asked() -> Option<(i32, i32)> {
    in_text(&file_text(&std::fs::read(std::env::current_exe().ok()?.with_file_name("options.cfg")).ok()?))
}

/// Without that: 1920x1080 for an exe with "1080" in its name, as the packages had it before the choice, and the original's.
pub fn by_name() -> (i32, i32) {
    let name = std::env::current_exe().ok().and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned())).unwrap_or_default();
    if name.contains("1080") { (1920, 1080) } else { SIZES[0] }
}

/// The end of an `options.cfg`, with the size.
pub fn section((w, h): (i32, i32)) -> String {
    let all = SIZES.map(|(w, h)| format!("{w}x{h}")).join(", ");
    format!("\r\n\r\n# Tamanho da tela do jogo; vale quando ele abre de novo / Size of the game's screen; it counts when it opens again\r\n# {all}\r\n{KEY} = {w}x{h}\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_is_read_as_it_is_written() {
        for size in SIZES {
            assert_eq!(in_text(&section(size)), Some(size));
        }
        assert_eq!(in_text("Resolution = 1366 X 768 # mine"), Some((1366, 768)));
        assert_eq!(in_text("resolution = 1000x1000\n#resolution = 1280x800\n"), None, "one there are no numbers for, and a comment");
    }
}
