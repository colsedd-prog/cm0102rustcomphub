//! Our version's options (docs/OPTIONS.md §3): every option starts off (value 0 = the original 3.9.68 with the
//! Fixes' corrections). `options.cfg`, next to the exe, keeps the chosen ones as `key = value` lines; the screens opened
//! from the Game Settings box (`opt_screen`) change them, and `opt_texts` has what each one is called and does. Nothing here
//! reads the game or draws a random number, so with every option off the career is the same as without this module.
use super::*;
use cm0102_central::json::{file_text, Json};
use crate::screen_size;
use cm0102_central::lang::{pick, Lang};
use std::sync::{Mutex, Once, OnceLock};

/// One option: its key in `options.cfg`, its label (in the save's copy of the options) and its values as the files write
/// them (value 0 first, the original behaviour). What the player reads is in `opt_texts`.
pub(crate) struct GameOption {
    pub(crate) key: &'static str,
    pub(crate) label: &'static str,
    pub(crate) choices: &'static [&'static str],
}

// The options come in groups, one file each under motor/options/ (so the groups are written apart). A routine asks for an
// option by its key: `option_on!("subs_seven")`, `option_value!("key")`.
#[path = "options/subs.rs"]
pub(crate) mod opt_subs;
#[path = "options/start.rs"]
pub(crate) mod opt_start;
#[path = "options/rules.rs"]
pub(crate) mod opt_rules;
#[path = "options/season.rs"]
pub(crate) mod opt_season;
#[path = "options/people.rs"]
pub(crate) mod opt_people;
#[path = "options/finance.rs"]
pub(crate) mod opt_finance;
#[path = "options/competitions.rs"]
pub(crate) mod opt_competitions;
#[path = "options/packs.rs"]
pub(crate) mod opt_packs;
#[path = "options/packs_s1234.rs"]
pub(crate) mod opt_packs_s1234;
#[path = "options/interface.rs"]
pub(crate) mod opt_interface;

// The Rust Tweaks' options (docs/OPTIONS.md step 6)
#[path = "options/tweaks_regens.rs"]
pub(crate) mod opt_tweaks_regens;
#[path = "options/tweaks_contest.rs"]
pub(crate) mod opt_tweaks_contest;
#[path = "options/tweaks_career.rs"]
pub(crate) mod opt_tweaks_career;
#[path = "options/grey_signing.rs"]
pub(crate) mod opt_grey_signing;
#[path = "options/tweaks_attendance.rs"]
pub(crate) mod opt_tweaks_attendance;
#[path = "options/tweaks_loans.rs"]
pub(crate) mod opt_tweaks_loans;

// The CLZ's: what the features of the club share, then one file each, and the player search
#[path = "options/club.rs"]
pub(crate) mod opt_club;
#[path = "options/club_sponsors.rs"]
pub(crate) mod opt_club_sponsors;
#[path = "options/club_tickets.rs"]
pub(crate) mod opt_club_tickets;
#[path = "options/club_loan.rs"]
pub(crate) mod opt_club_loan;
#[path = "options/club_tasks.rs"]
pub(crate) mod opt_club_tasks;
#[path = "options/club_scouts.rs"]
pub(crate) mod opt_club_scouts;
#[path = "options/club_agents.rs"]
pub(crate) mod opt_club_agents;
#[path = "options/club_squad.rs"]
pub(crate) mod opt_club_squad;
#[path = "options/difficulty.rs"]
pub(crate) mod opt_difficulty;
#[path = "options/club_assistant.rs"]
pub(crate) mod opt_club_assistant;
#[path = "options/club_nations.rs"]
pub(crate) mod opt_club_nations;
#[path = "options/club_agents_more.rs"]
pub(crate) mod opt_club_agents_more;
#[path = "options/club_youth.rs"]
pub(crate) mod opt_club_youth;
#[path = "options/club_training.rs"]
pub(crate) mod opt_club_training;
#[path = "options/club_training_screen.rs"]
pub(crate) mod opt_club_training_screen;
#[path = "options/no_legends.rs"]
pub(crate) mod opt_legends;
#[path = "options/club_partner.rs"]
pub(crate) mod opt_club_partner;
#[path = "options/search.rs"]
pub(crate) mod opt_search;
#[path = "options/errors.rs"]
pub(crate) mod opt_errors;
#[path = "options/crest.rs"]
pub(crate) mod opt_crest;
#[path = "options/profile.rs"]
pub(crate) mod opt_profile;
#[path = "options/profile_bars.rs"]
pub(crate) mod opt_profile_bars;
#[path = "options/theme.rs"]
pub(crate) mod opt_theme;

// The editor of the game, which is no option of a career: its switch is in the Game Settings box
#[path = "options/editor.rs"]
pub(crate) mod opt_editor;
#[path = "options/editor_club.rs"]
pub(crate) mod opt_editor_club;
#[path = "options/editor_fields.rs"]
pub(crate) mod opt_editor_fields;
#[path = "options/editor_move.rs"]
pub(crate) mod opt_editor_move;
#[path = "options/editor_screen.rs"]
pub(crate) mod opt_editor_screen;
#[path = "options/editor_squad.rs"]
pub(crate) mod opt_editor_squad;

#[path = "options/texts.rs"]
pub(crate) mod opt_texts;
#[path = "options/screen.rs"]
pub(crate) mod opt_screen;
use opt_texts::{Row, SETS};

const GROUPS: &[&[GameOption]] = &[opt_subs::OPTIONS, opt_start::OPTIONS, opt_rules::OPTIONS, opt_season::OPTIONS, opt_people::OPTIONS, opt_finance::OPTIONS, opt_competitions::OPTIONS, opt_packs::OPTIONS, opt_interface::OPTIONS,
    opt_tweaks_regens::OPTIONS, opt_tweaks_contest::OPTIONS, opt_tweaks_career::OPTIONS, opt_grey_signing::OPTIONS, opt_tweaks_attendance::OPTIONS, opt_tweaks_loans::OPTIONS,
    opt_club_sponsors::OPTIONS, opt_club_tickets::OPTIONS, opt_club_loan::OPTIONS, opt_club_scouts::OPTIONS, opt_club_agents::OPTIONS, opt_club_agents_more::OPTIONS, opt_club_youth::OPTIONS, opt_club_training::OPTIONS, opt_legends::OPTIONS, opt_club_partner::OPTIONS, opt_search::OPTIONS, opt_club_squad::OPTIONS, opt_difficulty::OPTIONS, opt_club_assistant::OPTIONS, opt_club_nations::OPTIONS, opt_errors::OPTIONS, opt_crest::OPTIONS, opt_profile::OPTIONS, opt_profile_bars::OPTIONS, opt_theme::OPTIONS];

/// Off and On, the values of most options.
pub(crate) const OFF_ON: &[&str] = &["Off", "On"];

/// The values of an option whose value is a text of the player's: the first is off, and any other stands for a text (`said`).
pub(crate) const A_TEXT: &[&str] = &["Off"];

fn is_text(o: &GameOption) -> bool {
    o.choices.len() == 1
}

/// The texts those options have had: the value of one is its place here, from 1 on.
static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The value that stands for a text (0: none).
fn said(text: &str) -> u32 {
    let mut all = SAID.lock().unwrap_or_else(|e| e.into_inner());
    if text.is_empty() {
        return 0;
    }
    let at = all.iter().position(|t| t == text).unwrap_or(all.len());
    if at == all.len() {
        all.push(text.to_string());
    }
    at as u32 + 1
}

/// The text a value stands for.
fn text_said(value: u32) -> String {
    SAID.lock().unwrap_or_else(|e| e.into_inner()).get((value as u32).wrapping_sub(1) as usize).cloned().unwrap_or_default()
}

/// The text of an option that has one; `None` when it is off.
pub(crate) fn option_text(key: &str) -> Option<String> {
    Some(option_value(option_index(key))).filter(|v| *v != 0).map(text_said)
}

/// What the options change that no screen draws again, done when they change.
pub(crate) unsafe fn options_changed() {
    opt_interface::name_the_window();
    opt_theme::paint();
    cash_set_currency(read_u8(CURRENCY_ID) as u32); // the multiplier of every amount
}

/// The value of every option now: what a database loaded with others does not have.
pub(crate) fn all_values() -> Vec<u32> {
    LOADED.call_once(load_options);
    IN_FORCE.iter().map(|v| v.load(Relaxed)).collect()
}

/// Every option.
pub(crate) fn options() -> &'static [&'static GameOption] {
    static ALL: OnceLock<Vec<&'static GameOption>> = OnceLock::new();
    ALL.get_or_init(|| {
        let all: Vec<&'static GameOption> = GROUPS.iter().copied().flatten().collect();
        assert!(all.len() <= (MAX_OPTIONS as usize), "too many options");
        for (i, o) in all.iter().enumerate() {
            assert!(!all[..i].iter().any(|p| p.key == o.key), "option key {} twice", o.key);
        }
        all
    })
}

/// The index of the option with key `key` (a key that does not exist is a programming error).
pub(crate) fn option_index(key: &str) -> u32 {
    options().iter().position(|o| o.key == key).unwrap_or_else(|| panic!("no option {}", key)) as u32
}

const MAX_OPTIONS: u32 = 512;

static VALUES: [AtomicU32; MAX_OPTIONS as usize] = [const { AtomicU32::new(0) }; MAX_OPTIONS as usize];
static LOADED: Once = Once::new();

/// What the hub's packs of the career ask of each option (`options` of a pack, docs/COMPETITION_FILES.md
/// §11): it holds over the player's own choice while they are in force, and is not written over it.
static ASKED: [AtomicU32; MAX_OPTIONS as usize] = [const { AtomicU32::new(NOT_ASKED) }; MAX_OPTIONS as usize];
const NOT_ASKED: u32 = u32::MAX;

/// What is asked of option `k`.
fn asked(k: u32) -> Option<u32> {
    Some(ASKED[k as usize].load(Relaxed)).filter(|v| *v != NOT_ASKED)
}

/// The player's own choice for option `k`, whatever a pack does with it.
fn own_value(k: u32) -> u32 {
    LOADED.call_once(load_options);
    VALUES[k as usize].load(Relaxed)
}

/// The answer of every option, ready (`settle`): the search for a player asks some of them millions of times a day.
static IN_FORCE: [AtomicU32; MAX_OPTIONS as usize] = [const { AtomicU32::new(0) }; MAX_OPTIONS as usize];

/// The value of option `k` (0 = off), read from `options.cfg` the first time.
#[inline]
pub(crate) fn option_value(k: u32) -> u32 {
    LOADED.call_once(load_options);
    IN_FORCE[k as usize].load(Relaxed)
}

/// Works the answers out again: after every change of `VALUES` or `ASKED`.
fn settle() {
    (0..options().len()).for_each(|k| IN_FORCE[k].store(worked_out(k as u32), Relaxed));
}

/// Whether this version has the option in one of its screens: one it does not have is off, whatever a file or a save says.
fn offered(o: &GameOption) -> bool {
    cfg!(feature = "clz") || row_with(o.key).is_some()
}

/// The value of option `k`: what is asked of it, the player's choice, or what a pack that is on carries.
fn worked_out(k: u32) -> u32 {
    if !offered(options()[k as usize]) {
        return 0;
    }
    if let Some(v) = asked(k) {
        return v;
    }
    let v = VALUES[k as usize].load(Relaxed);
    if v != 0 {
        return v;
    }
    // a pack that is on turns on the options of the other groups it carries (opt_packs::PACK_IMPLIES)
    implied_by_packs()[k as usize].iter().any(|&p| asked(p).unwrap_or(VALUES[p as usize].load(Relaxed)) != 0) as u32
}

/// The choice a file means: the one with that text (2026, "On"), or the one of that number; `true` is the first that is not off.
fn choice_of(option: &GameOption, v: &Json) -> Option<u32> {
    let text = v.str().map(str::to_string).or(v.int().map(|n| n.to_string()));
    if is_text(option) {
        return text.and_then(|t| value_meant(option, &t));
    }
    let named = text.and_then(|t| option.choices.iter().position(|c| c.eq_ignore_ascii_case(&t)));
    let k = named.or(v.bool().map(u32::from).map(|x| x as usize)).or(v.int().and_then(|n| u32::try_from(n).ok()).map(|x| x as usize))?;
    (k < option.choices.len()).then_some(k as u32)
}

/// What the packs of the career ask goes in force (nothing: every option is the player's again).
pub(crate) fn ask_options(asks: &Json) {
    let mut said = Vec::new();
    for (k, o) in options().iter().enumerate() {
        let v = choice_of(o, asks.get(o.key));
        ASKED[k].store(v.unwrap_or(NOT_ASKED), Relaxed);
        said.extend(v.map(|v| format!("{} = {}", o.key, written(k as u32, v))));
    }
    settle();
    if !said.is_empty() {
        linha(&format!("options: the competition files ask for {}", said.join(", ")));
    }
}

/// The same for the player: the options that change with it, by the names of the screens, and what this version does not have.
pub(crate) fn told_of_asked(asks: &Json, lang: Lang) -> (Vec<String>, Vec<String>) {
    let of = |key: &str| options().iter().position(|o| o.key == key && offered(o));
    let known = asks.members().iter().filter_map(|(key, v)| Some((of(key)?, choice_of(options()[of(key)?], v)?)));
    let changed = known.filter(|(k, v)| VALUES[*k].load(Relaxed) != *v).map(|(k, v)| format!("{} ({})", text_of(k as u32).name[lang as u32 as usize], value_name(k as u32, v as u32, lang))).collect();
    let unknown = asks.members().iter().filter(|(key, v)| of(key).and_then(|k| choice_of(options()[k], v)).is_none()).map(|(key, v)| format!("{} = {}", key, v.text().trim())).collect();
    (changed, unknown)
}

/// For each option, the packs (option indices) that carry it, from `opt_packs::PACK_IMPLIES`; a key there that is not
/// an option is logged once and left out.
fn implied_by_packs() -> &'static [Vec<u32>] {
    static IMPLIED: OnceLock<Vec<Vec<u32>>> = OnceLock::new();
    IMPLIED.get_or_init(|| {
        let mut implied = vec![Vec::new(); options().len()];
        for (pack, keys) in opt_packs::PACK_IMPLIES {
            let p = option_index(pack);
            for key in keys.iter() {
                match options().iter().position(|o| o.key == *key) {
                    Some(k) => implied[k].push(p),
                    None => linha(&format!("options: pack {} carries {}, which is not an option", pack, key)),
                }
            }
        }
        implied
    })
}

// What the player reads (`opt_texts`): the names of the options and of their values.

fn row_with(key: &str) -> Option<&'static Row> {
    SETS.iter().flat_map(|set| set.groups).flat_map(|group| group.rows).find(|row| row.key == key)
}

/// The texts of option `k` (one that has none shows its label: a test says so).
fn text_of(k: u32) -> &'static Row {
    static TEXTS: OnceLock<Vec<&'static Row>> = OnceLock::new();
    let own = |o: &&GameOption| row_with(o.key).unwrap_or_else(|| Box::leak(Box::new(opt_texts::row(o.key, [o.label; 2], [""; 2]))));
    TEXTS.get_or_init(|| options().iter().map(own).collect())[k as usize]
}

/// What option `k` does, and whether it waits for a new career.
fn help_of(k: u32, lang: Lang) -> String {
    let row = text_of(k);
    format!("{}{}", row.help[lang as u32 as usize], if row.new_career { pick(lang, " Only in a new career.", " Só numa carreira nova.") } else { "" })
}

/// Whether an option is a switch: its two values are On and Off.
fn switch(o: &GameOption, row: &Row) -> bool {
    o.choices.len() == 2 && row.values.is_empty()
}

fn is_switch(k: u32) -> bool {
    switch(options()[k as usize], text_of(k))
}

/// Whether a value of option `k` is not the original game: the switch is on, a list is at another value than its first.
fn is_on(k: u32, value: u32) -> bool {
    let row = text_of(k);
    if is_switch(k) { value as u32 == row.on } else { value != 0 || !row.of.is_empty() }
}

/// The name of a value of option `k`.
fn value_name(k: u32, value: u32, lang: Lang) -> String {
    name_of(options()[k as usize], text_of(k), value, lang)
}

fn name_of(o: &GameOption, row: &Row, value: u32, lang: Lang) -> String {
    if is_text(o) && value != 0 {
        return row.values.get(1).map_or_else(|| text_said(value as u32), |name| name[lang as u32 as usize].to_string());
    }
    let on = match o.choices[value as usize] {
        _ if switch(o, row) => Some(value == row.on),
        "On" => Some(true),
        "Off" => Some(false),
        _ => None,
    };
    match (row.values.get(value as usize), on) {
        (Some(name), _) => name[lang as u32 as usize].to_string(),
        (None, Some(true)) => pick(lang, "On", "Ligado").to_string(),
        (None, Some(false)) => pick(lang, "Off", "Desligado").to_string(),
        (None, None) => amount(o.choices[value as usize], row.unit[lang as u32 as usize], lang),
    }
}

/// A number of a list as people write it, with its unit (for one, for more): x1.5 is "1.5 times", and 5250000 is "5.250.000
/// libras" in Portuguese. Another text is itself.
fn amount(number: &str, unit: [&str; 2], lang: Lang) -> String {
    let plain = number.trim_start_matches('x');
    let plain = plain.strip_suffix(".00").or(plain.strip_suffix(".0")).unwrap_or(plain);
    if plain.parse::<f64>().is_err() {
        return number.to_string();
    }
    let (point, thousands) = if lang == Lang::Pt { (',', '.') } else { ('.', ',') };
    let (whole, part) = plain.split_once('.').map_or((plain, String::new()), |(whole, part)| (whole, format!("{point}{part}")));
    let mut text = String::new();
    for (k, digit) in whole.chars().enumerate() {
        if k > 0 && whole.len() > 4 && (whole.len() - k) % 3 == 0 {
            text.push(thousands);
        }
        text.push(digit);
    }
    text + &part + unit[(plain != "1") as u32 as usize]
}

// The file.

/// `options.cfg` next to the exe, wherever the game was opened from.
fn options_path() -> std::path::PathBuf {
    std::env::current_exe().unwrap_or_default().with_file_name("options.cfg")
}

/// What a package turns on: `options_default.cfg` beside the exe, `key = value` lines as in `options.cfg`. It holds for each
/// option that file does not name, so that a newer package never has to take the place of the player's file (29/12/2026: a
/// version extracted over the last one put the size of the screen and every choice back).
fn defaults_text() -> Option<String> {
    std::fs::read(options_path().with_file_name("options_default.cfg")).ok().map(|file| file_text(&file))
}

/// What is in it now, after the package's lines for what it does not name; `None` without either.
fn options_text() -> Option<String> {
    let own = std::fs::read(options_path()).ok().map(|file| file_text(&file));
    let defaults = defaults_text();
    (own.is_some() || defaults.is_some()).then(|| with_defaults(&own.unwrap_or_default(), &defaults.unwrap_or_default()))
}

/// `own` after the lines of `defaults` for the options of this version that `own` does not name.
fn with_defaults(own: &str, defaults: &str) -> String {
    let named = |key: &str| lines_of(own).any(|(k, ..)| k.eq_ignore_ascii_case(key));
    let ours = |key: &str| options().iter().any(|o| o.key.eq_ignore_ascii_case(key) && offered(o));
    let lines: Vec<&str> = lines_of(defaults).filter(|(key, ..)| ours(key) && !named(key)).map(|l| l.2).collect();
    if lines.is_empty() { own.to_string() } else { format!("{}\n{}", lines.join("\n"), own) }
}

/// The lines of `text` that say something (`#` starts a comment): the key, the value and the line as it is written.
fn lines_of(text: &str) -> impl Iterator<Item = (&str, &str, &str)> {
    text.lines().filter_map(|line| {
        let (key, value) = line.split('#').next()?.split_once('=')?;
        Some((key.trim(), value.trim(), line.trim_end()))
    })
}

/// The ones of options this version does not have.
fn unknown_lines(text: &str) -> Vec<&str> {
    lines_of(text).filter(|(key, ..)| ![screen_size::KEY, opt_editor::KEY].iter().any(|own| key.eq_ignore_ascii_case(own)) && !options().iter().any(|o| o.key.eq_ignore_ascii_case(key) && offered(o))).map(|l| l.2).collect()
}

/// The value a text means: the number of its place in the list, or its name, as the list has it or as the screen shows it in either
/// language ("1", "On", "Ligado", "90 days"). Of an option that has a text, the text itself.
fn value_meant(o: &GameOption, text: &str) -> Option<u32> {
    if is_text(o) {
        let off = ["0", "off", "desligado"].contains(&text.to_lowercase().as_str());
        return Some(if off { 0 } else { said(text) });
    }
    let place = text.parse::<u32>().ok().filter(|v| *v < (o.choices.len() as u32));
    let (row, text) = (row_with(o.key), text.to_lowercase());
    let shown = |v: u32, lang| row.is_some_and(|row| name_of(o, row, v, lang).to_lowercase() == text);
    let named = |v: &usize| o.choices[*v as usize].to_lowercase() == text || shown(*v as u32, Lang::En) || shown(*v as u32, Lang::Pt);
    place.or_else(|| (0..o.choices.len()).find(named).map(|x| x as u32)).map(|v| v as u32)
}

/// The values in `text` (`key = value` lines), for `options`: one it does not have, or with something that is no value of it,
/// stays off.
fn parse_options(text: &str, options: &[&GameOption]) -> Vec<u32> {
    let mut values = vec![0u32; options.len()];
    for (key, value, _) in lines_of(text) {
        let Some(k) = options.iter().position(|o| o.key.eq_ignore_ascii_case(key)) else { continue };
        if let Some(v) = value_meant(options[k], value) {
            values[k] = v;
        }
    }
    values
}

/// The whole `options.cfg`: each screen with its groups and, over each option, its name, what it does and its values, in Portuguese
/// and in English, for who opens it in a text editor. `others`, the lines of options this version does not have, go at the end.
fn config_text(values: &[u32], others: &[&str]) -> String {
    let screens = SETS.iter().map(|set| set.title).collect::<Vec<_>>().join(", ");
    let mut text = format!("\u{feff}\
        # O que está ligado nas telas {screens}, dentro das configurações do jogo. Depois do = vai um dos valores, pelo número ou\n\
        # pelo nome (1, Ligado, On); com tudo em 0, o jogo é o original. O jogo só escreve aqui quando você confirma em OK.\n\
        # Um pacote pode trazer um options_default.cfg, só com as linhas do que ele liga: elas valem para o que este arquivo não cita.\n\
        #\n\
        # What is on in the screens {screens}, inside the settings of the game. After the = goes one of the values, by its number or\n\
        # by its name (1, On, Ligado); with everything at 0 the game is the original. The game only writes here when you confirm with OK.\n\
        # A package may bring an options_default.cfg, with the lines of what it turns on: they hold for what this file does not name.\n");
    for set in SETS {
        text += &format!("\n\n# {0}\n# {1}\n# {0}\n", "=".repeat(100), set.title);
        for group in set.groups {
            text += &format!("\n# ---- {} / {} ----\n", group.name[1], group.name[0]);
            for row in group.rows {
                let k = option_index(row.key);
                for (n, lang) in [Lang::Pt, Lang::En].into_iter().enumerate() {
                    let feature = row.of.first().map_or(String::new(), |key| text_of(option_index(key)).name[lang as u32 as usize].to_string() + " > ");
                    text += &format!("{}# {}{}: {}\n", ["\n", ""][n], feature, row.name[lang as u32 as usize], help_of(k, lang));
                }
                text += &format!("# {}\n{} = {}\n", values_line(k), row.key, written(k, values[k as usize]));
            }
        }
    }
    if !others.is_empty() {
        text += &format!("\n\n# Opções que esta versão do jogo não tem / Options this version of the game does not have\n{}\n", others.join("\n"));
    }
    text.replace('\n', "\r\n")
}

/// The most values that go one by one, in a menu of the screen and in the file. (A menu of the game holds no more.)
const SHORT_LIST: u32 = 30;

/// The values of option `k` in a line, each with its name in Portuguese and in English; of a long list, how it goes.
fn values_line(k: u32) -> String {
    let one = |v: usize| {
        let [pt, en] = [Lang::Pt, Lang::En].map(|lang| value_name(k, v as u32, lang));
        if pt == en { format!("{v} = {pt}") } else { format!("{v} = {pt} / {en}") }
    };
    match options()[k as usize].choices {
        [_] => format!("{}, ou o texto / or the text", one(0)),
        [_, first, second, .., last] if options()[k as usize].choices.len() > (SHORT_LIST as usize) => format!("{}, {first}, {second} ... {last}", one(0)),
        all => (0..all.len()).map(one).collect::<Vec<_>>().join(", "),
    }
}

/// A value in the file: its number, or of a long list itself (a year), or its text.
fn written(k: u32, value: u32) -> String {
    match options()[k as usize].choices {
        [_] if value != 0 => text_said(value),
        all if all.len() > (SHORT_LIST as usize) && value != 0 => all[value as u32 as usize].to_string(),
        _ => value.to_string(),
    }
}

/// The first time the game opens in a folder, the file with everything off, or as the package has it (`defaults_text`), to see what
/// there is; one that is there is not touched.
/// Without a place to write, the game goes on without it. (A test career leaves nothing in its folder.)
pub(crate) fn first_options_file() {
    if options_path().exists() || std::env::var_os("CM_PARAR_EM").is_some() {
        return;
    }
    let (values, how) = match defaults_text() {
        Some(text) => (parse_options(&text, options()), "as options_default.cfg has it"),
        None => (vec![0; options().len()], "with everything off"),
    };
    match write_options(&config_text(&values, &[])) {
        Ok(()) => linha(&format!("options: options.cfg written, {how}")),
        Err(e) => linha(&format!("options: no options.cfg here, and it could not be written: {e}")),
    }
}

/// Writes the file whole, or leaves the one there was.
fn write_options(text: &str) -> std::io::Result<()> {
    let (path, new) = (options_path(), options_path().with_extension("new"));
    std::fs::write(&new, text).and_then(|()| std::fs::rename(&new, path)).inspect_err(|_| _ = std::fs::remove_file(&new))
}

/// What the player confirmed: it counts from now on, and goes to the file.
fn confirm(chosen: &[(u32, u32)]) {
    chosen.iter().for_each(|(k, v)| VALUES[*k as usize].store(*v, Relaxed));
    settle();
    let result = write_options(&confirmed_text(&options_text().unwrap_or_default(), chosen));
    let said = chosen.iter().map(|(k, v)| format!("{} = {}", options()[*k as usize].key, written(*k, *v))).collect::<Vec<_>>().join(", ");
    linha(&format!("options: confirmed by the player: {}", if said.is_empty() { "no change" } else { &said }));
    if let Err(e) = result {
        linha(&format!("options: options.cfg could not be written: {e}"));
    }
}

/// The file after it: every option, with the value it had there (a saved game may be played with others) or the one just chosen,
/// and what this version does not know as it was.
fn confirmed_text(before: &str, chosen: &[(u32, u32)]) -> String {
    let mut values = parse_options(before, options());
    chosen.iter().for_each(|(k, v)| values[*k as usize] = *v);
    config_text(&values, &unknown_lines(before)) + &of_the_computer(before, None, None)
}

/// The end of the file, what is of this computer and no option of a career: the size of the screen and the editor, each as just
/// chosen or as it was.
fn of_the_computer(before: &str, size: Option<(i32, i32)>, editor: Option<bool>) -> String {
    let size = size.or_else(|| screen_size::in_text(before)).map(screen_size::section).unwrap_or_default();
    size + &editor.or_else(|| opt_editor::in_text(before)).map(opt_editor::section).unwrap_or_default()
}

/// What the player confirmed in the Game Settings box itself, the size of the screen (`screen_size`) and the editor (`opt_editor`): to
/// the file, which keeps the rest as it was.
pub(crate) fn confirm_of_the_computer(size: Option<(i32, i32)>, editor: Option<bool>) {
    let before = options_text().unwrap_or_default();
    let end = of_the_computer(&before, size, editor);
    if end == of_the_computer(&before, None, None) {
        return;
    }
    let (values, others) = (parse_options(&before, options()), unknown_lines(&before));
    match write_options(&(config_text(&values, &others) + &end)) {
        Ok(()) => {
            size.into_iter().for_each(|(w, h)| linha(&format!("options: the screen is {w} x {h} when the game opens again")));
            editor.into_iter().for_each(|on| linha(&format!("options: the editor is {}", if on { "on" } else { "off" })));
        }
        Err(e) => linha(&format!("options: options.cfg could not be written: {e}")),
    }
}

/// The options in the short form of the save (`our_options.tmp`): every one, with its choices in a comment.
fn format_options(values: &[u32], options: &[&GameOption]) -> String {
    let mut text = String::from("# CM 01/02, our version: options (in the Game Settings). 0 = off, the original.\r\n");
    for (o, v) in options.iter().zip(values) {
        let choices: Vec<String> = o.choices.iter().enumerate().map(|(i, c)| format!("{} {}", i, c)).collect();
        let v = if is_text(o) && *v != 0 { text_said(*v) } else { v.to_string() };
        text += &format!("{} = {}  # {}: {}\r\n", o.key, v, o.label, choices.join(", "));
    }
    text
}

fn load_options() {
    let Some(text) = options_text() else { return };
    for (k, v) in parse_options(&text, options()).into_iter().enumerate() {
        VALUES[k].store(v, Relaxed);
    }
    settle();
    let unknown = unknown_lines(&text);
    if !unknown.is_empty() {
        linha(&format!("options: options.cfg has options this version does not have, kept as they are: {}", unknown.join(" | ")));
    }
    let known = |key: &str| options().iter().find(|o| o.key.eq_ignore_ascii_case(key));
    for (.., line) in lines_of(&text).filter(|(key, value, _)| known(key).is_some_and(|o| value_meant(o, value).is_none())) {
        linha(&format!("options: options.cfg: not a value of the option, which stays off: {line}"));
    }
}

/// Sets an option in this process (the tests of what reads it).
#[cfg(test)]
pub(crate) fn set_option(key: &str, value: u32) {
    LOADED.call_once(load_options);
    VALUES[option_index(key) as usize].store(value, Relaxed);
    settle();
}

/// The options of a new game: `options.cfg` again (every option it lacks off), after a saved game set its own.
pub(crate) fn options_from_cfg() {
    LOADED.call_once(|| {});
    for (k, v) in parse_options(&options_text().unwrap_or_default(), options()).into_iter().enumerate() {
        VALUES[k].store(v, Relaxed);
    }
    settle();
}

/// The saved game's own options (Lucas, 20/12/2026): `our_options.tmp`, in the save's temporary folder `folder`, goes
/// into the save with the game's other `*.tmp` files and comes out with them on load; the 3.9.68, NickPatcher and CLZ
/// exes unpack it and never read it (an extra `.tmp` loads, as the 2 GB filler test showed).
unsafe fn options_save_file(folder: *const u8) -> std::path::PathBuf {
    save_file(folder, c"our_options.tmp")
}

/// `name` in the save's temporary folder `folder` (our own files that go with the game's `*.tmp`).
pub(crate) unsafe fn save_file(folder: *const u8, name: &core::ffi::CStr) -> std::path::PathBuf {
    let mut path = [0u8; 0x104];
    exe::crt_makepath(path.as_mut_ptr(), 0, folder as u32, name.as_ptr() as u32, 0);
    std::path::PathBuf::from(std::ffi::CStr::from_ptr(path.as_ptr() as *const core::ffi::c_char).to_string_lossy().into_owned())
}

/// Before the `*.tmp` files are packed: the options in force (each its own value, not what a pack implies) and the
/// build into `our_options.tmp`, the same `key = value` text as `options.cfg`.
pub(crate) unsafe fn options_to_save(folder: *const u8) {
    LOADED.call_once(load_options);
    let values: Vec<u32> = (0..options().len()).map(|k| VALUES[k].load(Relaxed)).collect();
    let text = format!("# build {}\r\n{}", env!("CARGO_PKG_VERSION"), format_options(&values, options()));
    if std::fs::write(options_save_file(folder), text).is_err() {
        linha("options: our_options.tmp could not be written: the save goes without its options");
    }
}

/// The options of a saved game: what its text names holds, and an option it does not name (the save of an older version of
/// ours) is as in `options.cfg`. The second says which those are.
fn options_of_save(save: &str, cfg: &str, options: &[&GameOption]) -> (Vec<u32>, Vec<u32>) {
    let (mut values, file) = (parse_options(save, options), parse_options(cfg, options));
    let not_named: Vec<u32> = (0..options.len()).filter(|k| !lines_of(save).any(|(key, ..)| key.eq_ignore_ascii_case(options[*k].key))).map(|x| x as u32).collect();
    not_named.iter().for_each(|k| values[*k as usize] = file[*k as usize]);
    (values, not_named)
}

/// After the `*.tmp` files are unpacked: the saved game's options, or `options.cfg` for a save without them (from the
/// original game, NickPatcher or CLZ; it carries them from its next save on) and for each one it does not name.
pub(crate) unsafe fn options_from_save(folder: *const u8) {
    LOADED.call_once(|| {});
    let Ok(text) = std::fs::read_to_string(options_save_file(folder)) else {
        options_from_cfg();
        linha("options: the saved game has no options of ours: options.cfg");
        return;
    };
    let (values, not_named) = options_of_save(&text, &options_text().unwrap_or_default(), options());
    if !not_named.is_empty() {
        let list: Vec<String> = not_named.iter().map(|k| format!("{} = {}", options()[*k as usize].key, written(*k, values[*k as usize]))).collect();
        linha(&format!("options: the saved game does not name these, which are as in options.cfg: {}", list.join(", ")));
    }
    let on = values.iter().filter(|&&v| v != 0).count();
    for (k, v) in values.into_iter().enumerate() {
        VALUES[k].store(v, Relaxed);
    }
    settle();
    linha(&format!("options: the saved game's options ({} on)", on));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answers_ready_are_the_ones_worked_out() {
        for value in [1, 0] {
            set_option("partner_ai", value); // (no other test turns it on)
            let holds = if cfg!(feature = "clz") { value } else { 0 }; // (an option of a screen this version does not have stays off)
            assert_eq!((option_value!("partner_ai"), worked_out(option_index("partner_ai"))), (holds, holds));
        }
    }

    static SAMPLE_OPTIONS: &[GameOption] = &[
        GameOption { key: "regen_age", label: "Regen age", choices: &["original", "young"] },
        GameOption { key: "foreigners", label: "Foreigners", choices: &["original", "3", "5", "unlimited"] },
    ];

    fn sample() -> Vec<&'static GameOption> {
        SAMPLE_OPTIONS.iter().collect()
    }

    #[test]
    fn options_round_trip() {
        let text = format_options(&[1, 3], &sample());
        assert_eq!(parse_options(&text, &sample()), vec![1, 3]);
    }

    #[test]
    fn options_ignore_what_they_do_not_know() {
        let text = "# comment\r\nunknown = 1\r\nregen_age = 7\r\nFOREIGNERS = unlimited # by name\r\nbroken line\r\n";
        assert_eq!(parse_options(text, &sample()), vec![0, 3]);
        assert_eq!(parse_options("", &sample()), vec![0, 0]);
    }

    #[test]
    fn an_option_the_save_does_not_name_is_as_in_the_file() {
        let of = |save: &str, cfg: &str| options_of_save(save, cfg, &sample());
        assert_eq!(of("regen_age = 0\r\n", "regen_age = 1\r\nforeigners = 2\r\n"), (vec![0, 2], vec![1]), "what the save names holds, off too");
        assert_eq!(of("# foreigners = 1\r\n", "foreigners = 3"), (vec![0, 3], vec![0, 1]));
        assert_eq!(of("foreigners = 9\r\nREGEN_AGE = 1 # young", "foreigners = 2"), (vec![1, 0], vec![]), "named with a value there is not: off, as ever");
    }

    #[test]
    fn what_a_pack_asks() {
        let of = |v: &str| choice_of(&SAMPLE_OPTIONS[1], &Json::parse(v).unwrap());
        assert_eq!(["3", "\"unlimited\"", "\"Original\"", "true", "2", "0", "7", "\"x\"", "null"].map(of), [Some(1), Some(3), Some(0), Some(1), Some(2), Some(0), None, None, None]);
        let asks = Json::parse(r#"{"start_year": 2026, "manage_any_team": 1, "nothing_like_it": 1}"#).unwrap();
        let unknown = vec!["nothing_like_it = 1".to_string()];
        assert_eq!(told_of_asked(&asks, Lang::En), (vec!["Year the career starts in (2026)".to_string(), "Start at any national team (On)".to_string()], unknown.clone()));
        assert_eq!(told_of_asked(&asks, Lang::Pt), (vec!["Ano em que a carreira começa (2026)".to_string(), "Começar em qualquer seleção (Ligado)".to_string()], unknown));
    }

    /// What the screens and `options.cfg` need of a new option (docs/OPTIONS.md §3).
    #[test]
    fn every_option_has_its_place_and_its_texts_in_both_languages() {
        let rows: Vec<&Row> = SETS.iter().flat_map(|set| set.groups).flat_map(|group| group.rows).collect();
        for o in options().iter().filter(|o| offered(o)) {
            assert_eq!(rows.iter().filter(|row| row.key == o.key).count(), 1, "option {} is in one group of one screen of opt_texts", o.key);
        }
        for row in rows {
            let k = option_index(row.key);
            assert!(row.of.iter().all(|key| text_of(option_index(key)).of.is_empty()), "{}: a finer setting is of a feature", row.key);
            assert!(row.values.len() <= options()[k as usize].choices.len() + (is_text(options()[k as usize]) as u32 as usize), "{}: a name for a value it does not have", row.key);
            assert!(options()[k as usize].choices.len() <= 0x100, "{}: a click carries the value in a byte", row.key);
            for lang in [Lang::En, Lang::Pt] {
                let (name, help) = (row.name[lang as u32 as usize].chars().count(), help_of(k, lang).chars().count());
                assert!((1..=48).contains(&name) && (1..=175).contains(&help), "{} in {lang:?}: {name} letters of 48, {help} of 175 (two lines at the foot)", row.key);
                for v in 0..options()[k as usize].choices.len() {
                    assert!(value_name(k, v as u32, lang).chars().count() <= 36, "{}: {}", row.key, value_name(k, v as u32, lang));
                }
            }
            assert_ne!(row.help[0], row.help[1], "{}", row.key);
            let on = options()[k as usize].choices.iter().position(|c| *c == "On");
            assert!(!is_switch(k) || on.is_none_or(|on| on == (row.on as usize)), "{}: On is the other one", row.key);
            let said = |v: u32| is_switch(k) || row.values.get(v as usize).is_some() || ["On", "Off"].contains(&options()[k as usize].choices[v as usize]) || value_name(k, v, Lang::Pt) != options()[k as usize].choices[v as usize];
            let number = |v: u32| options()[k as usize].choices[v as usize].parse::<f64>().is_ok();
            assert!(row.key == "ai_tactics" || (0..options()[k as usize].choices.len()).all(|v| said(v as u32) || number(v as u32)), "{}: a value has no name in Portuguese", row.key);
        }
    }

    #[test]
    fn numbers_as_people_write_them() {
        let of = |number, unit| [Lang::En, Lang::Pt].map(|lang| amount(number, unit, lang));
        assert_eq!(of("5250000", [" pound", " pounds"]), ["5,250,000 pounds", "5.250.000 pounds"]);
        assert_eq!(of("x1.5", [" time", " times"]), ["1.5 times", "1,5 times"]);
        assert_eq!(of("x3.0", ["", ""]), ["3", "3"]);
        assert_eq!(of("1", [" year", " years"]), ["1 year", "1 year"]);
        assert_eq!(of("7500", ["", ""]), ["7500", "7500"]);
        assert_eq!(of("Aeelon - AI Lite", ["", ""]), ["Aeelon - AI Lite", "Aeelon - AI Lite"]);
    }

    #[test]
    fn a_value_by_its_number_or_by_its_name() {
        let of = |key: &str, text: &str| value_meant(options()[option_index(key) as usize], text);
        assert_eq!(["1", "On", "on", "Ligado", "LIGADO"].map(|text| of("subs_seven", text)), [Some(1); 5]);
        assert_eq!(["0", "off", "Desligado"].map(|text| of("subs_seven", text)), [Some(0); 3]);
        assert_eq!((of("subs_seven", "2"), of("subs_seven", "maybe"), of("subs_seven", "")), (None, None, None));
        assert_eq!(["77", "2026"].map(|text| of("start_year", text)), [Some(77); 2]);
        assert_eq!(["3", "x4", "4 vezes", "4 times"].map(|text| of("game_speed", text)), [Some(3); 4]);
        assert_eq!(["1", "90", "90 dias", "90 days"].map(|text| of("idle_days", text)), [Some(1); 4]);
        assert_eq!(["10", "2.50", "2,50 vezes"].map(|text| of("currency_inflation", text)), [Some(10); 3]);
        // the first value of these is the switch on, and of the last one the word of the list is the other way round
        assert_eq!((of("intake_news", "Desligado"), of("title_race", "Ligado"), of("stadium_shrink", "Ligado"), of("stadium_shrink", "Yes")), (Some(1), Some(0), Some(1), Some(0)));
    }

    #[cfg(feature = "clz")] // (the title of the window is of its screen)
    #[test]
    fn an_option_with_a_text_of_the_players() {
        let k = option_index("window_title");
        let text = confirmed_text("window_title = Liga São João 2026 # mine\r\n", &[]);
        let values = parse_options(&text, options());
        assert!(text.contains("\nwindow_title = Liga São João 2026\r"));
        assert_eq!([Lang::En, Lang::Pt].map(|lang| value_name(k, values[k as usize] as u32, lang)), ["Liga São João 2026"; 2]);
        assert_eq!(parse_options(&format_options(&values, options()), options()), values, "in the save too");
        assert_eq!(choice_of(options()[k as usize], &Json::parse("\"Liga São João 2026\"").unwrap()), Some(values[k as usize]), "and in a pack");
        assert_eq!(["", "0", "Off", "desligado"].map(|t| value_meant(options()[k as usize], t)), [Some(0); 4]);
        assert_eq!((said("one"), said("one") == said("two"), text_said(said("two")), text_said(0)), (said("one"), false, "two".to_string(), String::new()));
    }

    #[test]
    fn the_file_has_every_option_and_reads_back() {
        let values: Vec<u32> = options().iter().enumerate().map(|(k, o)| if offered(o) { (k % o.choices.len()) as u32 } else { 0 }).collect();
        let text = config_text(&values, &["later = 3 # mine"]);
        assert_eq!(parse_options(&text, options()), values);
        assert_eq!(unknown_lines(&text), ["later = 3 # mine"]);
        assert_eq!(config_text(&parse_options(&text, options()), &unknown_lines(&text)), text, "written again it is the same");
        let lines: Vec<&str> = text.lines().collect();
        for o in options().iter().filter(|o| offered(o)) {
            let at = lines.iter().position(|l| l.starts_with(&format!("{} = ", o.key))).unwrap();
            assert!(lines[at - 3..at].iter().all(|l| l.starts_with("# ") && l.len() > 10), "{}", o.key);
        }
        for title in SETS.iter().map(|set| set.title) {
            assert!(lines.contains(&format!("# {title}").as_str()));
        }
        // the short form, in the saves and in the files of before
        assert_eq!(parse_options(&format_options(&values, options()), options()), values);
    }

    /// The package's own file holds for what the player's does not name, and for nothing else: his choices, the size of his screen
    /// and the lines this version does not know are his file's alone.
    #[test]
    fn the_package_holds_for_what_the_player_does_not_name() {
        let own = "\u{feff}# mine\r\nmasking_off = 0\r\nno_work_permits = Ligado\r\nlater = 3 # mine\r\nresolution = 1280x800\r\n";
        let package = "# the package\r\nmasking_off = Ligado\r\nstart_year = 2026\r\nnot_an_option = 1\r\nresolution = 1920x1080\r\n";
        let text = with_defaults(own, package);
        let on: Vec<(&str, u32)> = options().iter().zip(parse_options(&text, options())).filter(|(_, v)| *v != 0).map(|(o, v)| (o.key, v)).collect();
        assert_eq!(on, [("start_year", 77), ("no_work_permits", 1)], "his own off stays off, and the package turns on what he never named");
        assert_eq!(unknown_lines(&text), ["later = 3 # mine"]);
        assert_eq!(crate::screen_size::in_text(&text), Some((1280, 800)));
        // without a file of his, the package's; without a package, his as it is
        assert_eq!(parse_options(&with_defaults("", package), options()), parse_options(package, options()));
        assert_eq!(with_defaults(own, ""), own);
        // confirmed in a screen, every option is in his file, and the package has no more to say
        let written = confirmed_text(&text, &[]);
        assert_eq!(parse_options(&with_defaults(&written, "start_year = 2001\r\nmasking_off = 1\r\n"), options()), parse_options(&text, options()));
    }

    #[test]
    fn a_file_with_a_few_lines_is_completed_by_ok() {
        let package = "# my package\r\nno_work_permits = Ligado\r\nlater = 3 # mine\r\nstart_year = 2026\r\n";
        let text = confirmed_text(package, &[(option_index("masking_off"), 1)]);
        let on: Vec<(&str, u32)> = options().iter().zip(parse_options(&text, options())).filter(|(_, v)| *v != 0).map(|(o, v)| (o.key, v)).collect();
        assert_eq!(on, [("start_year", 77), ("no_work_permits", 1), ("masking_off", 1)]);
        assert_eq!(unknown_lines(&text), ["later = 3 # mine"]);
        assert!(options().iter().filter(|o| offered(o)).all(|o| text.contains(&format!("\n{} = ", o.key))) && text.contains("\nstart_year = 2026\r"));
    }
}