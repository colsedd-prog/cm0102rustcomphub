//! Rust Tweaks options: grey players, jobs, retirement and the guards (the tweaks.cfg keys of the Cinzentos and Inativos tabs, squad_guard and match_text_guard; their spec, range and default in the Tweaks' configurador/src/chaves.rs).
//! Value 0 is always the Tweaks DLL without the line, the original game; a number's list starts with that value.
//! The behaviour is the Tweaks' (src/regens/cinzentos.rs, inativos.rs, nomes.rs, src/jogo/assumir.rs, ofertas.rs,
//! evolucao.rs, profissional.rs, narracao.rs), written into our routines; docs/OPTIONS.md says where.
use super::*;

pub(crate) static OPTIONS: &[GameOption] = &[
    // the Cinzentos tab
    GameOption { key: "grey_players", label: "Grey players' level", choices: &["Original", "Club's level"] },
    GameOption { key: "grey_players_spread", label: "Grey: spread", choices: &["10", "0", "5", "20", "30"] },
    GameOption { key: "grey_players_template", label: "Grey: attributes", choices: &["Original", "At his level"] },
    GameOption { key: "grey_players_surprise", label: "Grey: surprise %", choices: &["2", "0", "5", "10", "20"] },
    GameOption { key: "grey_players_surprise_min", label: "Grey: surprise from", choices: &["15", "5", "10", "20", "30"] },
    GameOption { key: "grey_players_surprise_max", label: "Grey: surprise up to", choices: &["35", "20", "25", "50", "60"] },
    GameOption { key: "grey_players_names", label: "Grey players' names", choices: &["Original", "Nickname"] },
    GameOption { key: "manage_any_team", label: "Manage any team", choices: OFF_ON },
    GameOption { key: "national_team_jobs", label: "Jobs at every nat. team", choices: OFF_ON },
    GameOption { key: "manager_offers", label: "Job offers on merit", choices: OFF_ON },
    // the Inativos tab
    GameOption { key: "retire_idle_players", label: "Retire idle players", choices: OFF_ON },
    GameOption { key: "idle_days", label: "Idle: days without club", choices: &["180", "90", "365", "730"] },
    GameOption { key: "idle_min_age", label: "Idle: minimum age", choices: &["28", "25", "30", "32", "35"] },
    GameOption { key: "idle_rep", label: "Idle: reputation limit", choices: &["1500", "500", "1000", "2500", "5000"] },
    GameOption { key: "idle_rep_per_year", label: "Idle: more per year", choices: &["250", "0", "100", "500", "1000"] },
    GameOption { key: "protect_young_unemployed", label: "Idle: protect under", choices: &["Off", "18", "21", "23", "25"] },
    GameOption { key: "free_development", label: "Ability development", choices: &["Original", "Balanced", "Free"] },
    GameOption { key: "professional_status", label: "Turning professional", choices: &["Original", "By division"] },
    GameOption { key: "professional_league_reputation", label: "Pro: division rep from", choices: &["9", "6", "8", "10", "12", "15"] },
    GameOption { key: "semi_professional_league_reputation", label: "Semi: division rep from", choices: &["5", "3", "4", "6", "8"] },
    GameOption { key: "professional_club_reputation", label: "Pro: club rep from", choices: &["Off", "5000", "6000", "7000", "8000"] },
    GameOption { key: "semi_professional_club_reputation", label: "Semi: club rep from", choices: &["Off", "2500", "3500", "4500", "5500"] },
    GameOption { key: "professional_status_down", label: "Losing professional", choices: &["Original", "Never", "By division"] },
    GameOption { key: "professional_status_grace", label: "Pro: grace seasons", choices: &["0", "1", "2", "3", "5"] },
];

/// The number chosen for a numeric option: its label (`Off` = 0).
fn number(k: u32) -> i32 {
    options()[k as usize].choices[option_value(k) as u32 as usize].parse().unwrap_or(0)
}

macro_rules! param {
    ($key:literal) => {{
        static INDEX: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
        number(*INDEX.get_or_init(|| option_index($key)))
    }};
}

// ---- retire_idle_players (Tweaks src/regens/inativos.rs) ----

/// Option retire_idle_players: the unemployed player's retirement (0x7a8050, after the shortlist and job checks).
/// `None` keeps the original rule. Under `protect_young_unemployed` years he stays; at `idle_min_age` or more and over
/// `idle_days` days without a club, he retires with random(reputation) < `idle_rep` + `idle_rep_per_year` × (age −
/// `idle_min_age`).
pub(crate) unsafe fn idle_retirement(person: Staff, days: i32, reputation: i32) -> Option<bool> {
    if !option_on!("retire_idle_players") {
        return None;
    }
    let age = read_i8(person.addr() + staff::AGE) as i32;
    let protect = param!("protect_young_unemployed");
    if protect > 0 && age < protect {
        return Some(false);
    }
    let min_age = param!("idle_min_age");
    if age < min_age || days <= param!("idle_days") {
        return None;
    }
    let limit = param!("idle_rep") + param!("idle_rep_per_year") * (age - min_age);
    let retires = reputation <= 0 || exe::utils_random(reputation) < limit;
    if retires {
        fixed!("option retire_idle_players", "person {} retires idle (age {}, reputation {}, {} days without a club)", read_i32(person.addr()), age, reputation, days);
    }
    Some(retires)
}

// ---- free_development (Tweaks src/jogo/evolucao.rs) ----

/// Option free_development: the end of the day when some development moved an ability. Original: the day's
/// abilities handed back in order (`staff_day_hand_back_abilities`); Free: nothing (the world's total grows);
/// Balanced: each keeps his own development and the surplus over the day's total is taken back one point at a time from
/// a drawn player (ability 10 or more, never above his potential).
pub(crate) unsafe fn day_abilities_end() {
    match option_value!("free_development") {
        0 => staff_day_hand_back_abilities(),
        1 => balance_abilities(),
        _ => fixed!("option free_development", "free: no daily redistribution"),
    }
}

unsafe fn balance_abilities() {
    let (n, records, values) = (read_usize(G_PLAYER_DATA_COUNT), read_usize(G_PLAYER_DATA_PTRS_BY_ABILITY), read_usize(G_PLAYER_ABILITY_VALUES_SORTED));
    if n == 0 || records == 0 || values == 0 || n > 2_000_000 {
        return;
    }
    let list: Vec<PlayerSheet> = (0..n).map(|i| PlayerSheet(read_usize(records + 4 * i))).filter(|p| p.addr() != 0).collect();
    let day_total: i64 = (0..n).map(|i| read_i16(values + 2 * i) as i64).sum();
    let now: i64 = list.iter().map(|p| p.current_ability() as i64).sum();
    let surplus = now - day_total;
    // ponytail: capped (10 × players, 4 tries a point); a day's surplus is a few hundred points
    let (step, mut left) = (surplus.signum() as i32, surplus.abs().min(10 * list.len() as i64));
    let mut tries = 4 * left + 100;
    while left > 0 && tries > 0 {
        tries -= 1;
        let p = list[((exe::utils_random(32768) as u32 * (list.len() as u32)) / 32768) as usize];
        let ca = p.current_ability() as i32 - step;
        if ca >= 10 && ca <= p.potential_ability() as i32 {
            p.set_current_ability(ca as i16);
            left -= 1;
        }
    }
    fixed!("option free_development", "balanced: a surplus of {} points spread back", surplus);
}

// ---- professional_status (Tweaks src/jogo/profissional.rs) ----

/// The size of a competition record (`G_CLUB_COMP_TABLE`).
const COMPETITION_SIZE: u32 = 0x6b;

/// Option professional_status = by division: a club joining a loaded division (the end of 0x6830b0, after the original's
/// amateur-to-semi) turns professional when the division's reputation reaches `professional_league_reputation`, at
/// least semi-professional when it reaches `semi_professional_league_reputation`. Only up.
pub(crate) unsafe fn joined_division(club: Club, division: u32) {
    if option_value!("professional_status") == 0 {
        return;
    }
    let rep = read_i16(division + competition::REPUTATION) as i32;
    let before = club.professional_status();
    if rep >= param!("professional_league_reputation") {
        club.set_professional_status(professional_status::PROFESSIONAL);
    } else if rep >= param!("semi_professional_league_reputation") && before > professional_status::SEMI_PROFESSIONAL {
        club.set_professional_status(professional_status::SEMI_PROFESSIONAL);
    }
    if club.professional_status() != before {
        fixed!("option professional_status", "club {} joins a division of reputation {}: status {} -> {}", read_i32(club.addr()), rep, before, club.professional_status());
    }
}

/// Option professional_status_down (never or by division): the original's fixed season-end demotions (0x68a980 with
/// `baixar` 0) are not applied.
pub(crate) fn keep_professional_status() -> bool {
    let keep = option_value!("professional_status_down") != 0;
    if keep {
        fixed!("option professional_status_down", "a fixed season-end demotion is not applied");
    }
    keep
}

/// The season turnover of a key nation entry (`G_LEAGUE_TABLE` row, after its competitions restart, 0x5d5dd4): with
/// professional_status_down = by division, a professional club in a division weaker than
/// `professional_league_reputation` that came from a strong one drops to semi-professional after
/// `professional_status_grace` full seasons there (from the club's league history); then
/// `professional_club_reputation` / `semi_professional_club_reputation` (0 = off) raise clubs by their own reputation.
pub(crate) unsafe fn season_turnover(entry: u32) {
    let (pro_club, semi_club, down) = (param!("professional_club_reputation"), param!("semi_professional_club_reputation"), option_value!("professional_status_down") == 2);
    let nation = read_usize(entry);
    let clubs = read_usize(G_CLUB_TABLE);
    if (pro_club == 0 && semi_club == 0 && !down) || nation == 0 || clubs == 0 {
        return;
    }
    let pro_league = param!("professional_league_reputation");
    for i in 0..read_usize(G_CLUB_COUNT) {
        let c = Club(clubs + club::SIZE * i);
        let div = c.division().addr();
        if c.nation().addr() != nation || loaded_comp(div) == 0 {
            continue;
        }
        if down && c.professional_status() == professional_status::PROFESSIONAL && (read_i16(div + competition::REPUTATION) as i32) < pro_league {
            // the competition object's year (+0x40) is the season starting
            let (seasons, previous) = seasons_in_division(c, read_usize(div), read_i16(loaded_comp(div) + 0x40));
            if previous != 0 && seasons >= param!("professional_status_grace")
                && read_i16(read_usize(G_CLUB_COMP_TABLE) + (previous - 1) * COMPETITION_SIZE + competition::REPUTATION) as i32 >= pro_league
            {
                c.set_professional_status(professional_status::SEMI_PROFESSIONAL);
                fixed!("option professional_status_down", "club {} drops to semi-professional after {} seasons in a weak division", read_i32(c.addr()), seasons);
            }
        }
        let (rep, before) = (c.reputation() as i32, c.professional_status());
        if pro_club > 0 && rep >= pro_club {
            c.set_professional_status(professional_status::PROFESSIONAL);
        } else if semi_club > 0 && rep >= semi_club && before > professional_status::SEMI_PROFESSIONAL {
            c.set_professional_status(professional_status::SEMI_PROFESSIONAL);
        }
        if c.professional_status() != before {
            fixed!("option professional_club_reputation", "club {} of reputation {}: status {} -> {}", read_i32(c.addr()), rep, before, c.professional_status());
        }
    }
}

/// The loaded competition object of division record `rec` (or 0).
unsafe fn loaded_comp(rec: u32) -> u32 {
    let table = read_usize(G_COMP_OBJECT_TABLE);
    if rec == 0 || table == 0 { 0 } else { read_usize(table + read_usize(rec) * 4) }
}

/// From the club's league history (`Club_History::get_league_history`): how many seasons in a row before `year` it
/// played competition `id`, and which competition (id + 1; 0 = no record) it played the season before that run.
unsafe fn seasons_in_division(club: Club, id: u32, year: i16) -> (i32, u32) {
    let history = read_usize(G_CLUB_HISTORY);
    if history == 0 {
        return (0, 0);
    }
    let list = exe::club_history_get_league_history(history, club);
    if list == 0 {
        return (0, 0);
    }
    // LLIST: head at +2; a node has its data at +0 and the next at +6; each record: competition id (+0), year (+4)
    let mut years = Vec::new();
    let mut node = read_usize(list + 2);
    while node != 0 {
        let rec = read_usize(node);
        if rec != 0 {
            years.push((read_usize(rec), read_i16(rec + 4)));
        }
        node = read_usize(node + 6);
    }
    exe::drop_llist(list);
    exe::crt_operator_delete(list);
    let mut k = 0;
    while years.contains(&(id, year - 1 - k as i16)) {
        k += 1;
    }
    let previous = years.iter().find(|r| r.1 == year - 1 - k as i16).map_or(0, |r| r.0 + 1);
    (k, previous)
}

// ---- grey players (Tweaks src/regens/cinzentos.rs and the nicknames of src/regens/nomes.rs) ----

/// The squad's level: the average ability of the 16 best real players (50 slots; real = id below `G_STAFF_COUNT`,
/// with a player sheet, ability above 0). None with fewer than 5.
unsafe fn squad_level(club: Club) -> Option<i32> {
    let mut cas: Vec<i32> = (0..50)
        .filter_map(|k| {
            let p = club.squad(k);
            if p == 0 || read_u32(p) >= read_u32(G_STAFF_COUNT) || read_usize(p + staff::PLAYER) == 0 {
                return None;
            }
            Some(PlayerSheet(read_usize(p + staff::PLAYER)).current_ability() as i32).filter(|&ca| ca > 0)
        })
        .collect();
    if cas.len() < 5 {
        return None;
    }
    cas.sort_unstable_by(|a, b| b.cmp(a));
    cas.truncate(16);
    Some(cas.iter().sum::<i32>() / cas.len() as i32)
}

/// The level of a team: the higher of its squad's and of what its reputation says.
pub(crate) unsafe fn team_level(club: Club) -> i32 {
    let rep = club.reputation() as i32;
    let by_rep = if exe::database_is_national_team(club) != 0 { rep / 100 + 40 } else { rep * 16 / 1000 + 20 };
    squad_level(club).map_or(by_rep, |n| n.max(by_rep))
}

/// Option grey_players = club's level: the ability of a virtual player (in place of the original's, `ability`) is the
/// club's level, the higher of the squad's (`squad_level`) and the reputation's (R × 0.016 + 20 at a club, R / 100 + 40
/// at a national team), within `grey_players_spread`; `grey_players_surprise` % of them get `_min` to `_max` above it.
/// The draws are the CRT rand the routine seeded by club and group, so a club keeps getting the same ones.
pub(crate) unsafe fn grey_ability(club: Club, ability: i32) -> i32 {
    if option_value!("grey_players") == 0 {
        return ability;
    }
    let (rep, base) = (club.reputation() as i32, team_level(club));
    let spread = param!("grey_players_spread");
    let mut ca = (base + if spread > 0 { exe::crt_rand() % (spread + 1) - spread / 2 } else { 0 }).clamp(1, 200);
    let (chance, min) = (param!("grey_players_surprise"), param!("grey_players_surprise_min"));
    let max = param!("grey_players_surprise_max").max(min);
    if chance > 0 && exe::crt_rand() % 100 < chance {
        ca = (base + min + exe::crt_rand() % (max - min + 1)).clamp(1, 200);
    }
    fixed!("option grey_players", "club {} (reputation {}): grey player ability {} (the original's {})", read_i32(club.addr()), rep, ca, ability);
    ca
}

/// After `create_virtual_player`: grey_players_template = at his level (the attributes from a natural of the position
/// with ability within 8, 16 or 32 of his, drawn by a hash of the club and the template, so a slot keeps its template)
/// and grey_players_names = nickname (one-word names and a free nickname of the club's nation; a name a real squad player
/// already has is drawn again, up to 10 times).
pub(crate) unsafe fn grey_created(club: Club, group: u8, person: Staff, sheet: PlayerSheet) {
    if option_value!("grey_players_template") != 0 {
        grey_template(club, group, sheet);
    }
    let nation = club.nation().addr();
    let nicknames = option_value!("grey_players_names") != 0;
    if !nicknames && !option_on!("grey_signing") || nation == 0 {
        return;
    }
    let p = person.addr();
    if nicknames {
        nickname(p, nation);
    }
    let mut n = 0;
    while opt_grey_signing::names_again(club, person) && n < 10 {
        write_usize(p + 4, exe::database_pick_first_name_for_nation(nation));
        write_usize(p + 8, exe::database_pick_second_name_for_nation(nation));
        if nicknames {
            nickname(p, nation);
        }
        n += 1;
    }
}

unsafe fn grey_template(club: Club, group: u8, sheet: PlayerSheet) {
    const SIZE: u32 = virtual_player_consts::PLAYER_SIZE;
    let target = sheet.current_ability() as i32;
    let n = read_usize(G_PLAYER_DATA_COUNT).min(30000);
    let sheets = read_usize(G_PLAYER_DATA_TABLE);
    if sheet.addr() == 0 || target <= 0 || n == 0 || sheets == 0 {
        return;
    }
    let mut x: u32 = read_u32(club.addr()).wrapping_mul(2654435761) ^ 0x9e3779b9;
    for o in player_sheet::GOALKEEPER..0x20 {
        x = (x ^ read_u8(sheet.addr() + o) as u32).wrapping_mul(16777619);
    }
    for band in [8, 16, 32] {
        for _ in 0..3000 {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            let t = PlayerSheet(sheets + SIZE * (x as u32 % n));
            if t.addr() != sheet.addr() && template_fits_group(t, group as i8 as i32) && (t.current_ability() as i32 - target).abs() <= band {
                // the id, number, abilities and reputations (the first 15 bytes) stay
                core::ptr::copy_nonoverlapping((t.addr() + player_sheet::GOALKEEPER) as *const u8, (sheet.addr() + player_sheet::GOALKEEPER) as *mut u8, (SIZE - player_sheet::GOALKEEPER) as usize);
                fixed!("option grey_players_template", "club {} group {}: ability {}, template of ability {}", read_i32(club.addr()), group, target, t.current_ability());
                return;
            }
        }
    }
}

/// A name of 2 to 12 letters without a space or a dot.
unsafe fn short_name(name: u32) -> bool {
    if name == 0 {
        return false;
    }
    let s = c_string_bytes(name);
    let s = s.strip_suffix(&[0]).unwrap_or(&s);
    (2..=12).contains(&s.len()) && !s.contains(&b' ') && !s.contains(&b'.')
}

type UsedNames = std::sync::Mutex<((u32, u32, u32), Vec<bool>)>;

/// The common names some real person uses, built once per database (staff table, staff count, names table).
fn used_common_names() -> &'static UsedNames {
    static USED: std::sync::OnceLock<UsedNames> = std::sync::OnceLock::new();
    USED.get_or_init(|| std::sync::Mutex::new(((0, 0, 0), Vec::new())))
}

/// One-word first and second names (up to 10 draws each) and a free common name (nickname) of the nation, when it has
/// 20 or more: like the original's names, 20 draws in the nation's stretch keeping the heaviest accepted; up to 5 rounds.
unsafe fn nickname(p: u32, nation: u32) {
    for field in [4u32, 8] {
        let mut n = 0;
        while !short_name(read_usize(p + field)) && n < 10 {
            write_usize(p + field, if field == 4 { exe::database_pick_first_name_for_nation(nation) } else { exe::database_pick_second_name_for_nation(nation) });
            n += 1;
        }
    }
    let index = read_usize(G_NATION_NAME_INDEX_TABLE).wrapping_add((read_i32(nation) as u32).wrapping_mul(36));
    let (start, count) = (read_i32(index + 8), read_i32(index + 0x20));
    let base = read_usize(G_COMMON_NAME_TABLE);
    let mut used = used_common_names().lock().unwrap();
    let key = (read_usize(G_STAFF_TABLE), read_usize(G_STAFF_COUNT), base);
    if used.0 != key {
        let total = read_i32(G_COMMON_NAME_COUNT).max(0) as u32;
        let mut v = vec![false; total as usize];
        for i in 0..key.1 {
            let c = read_usize(key.0 + staff::SIZE * i + staff::COMMON_NAME);
            if c >= base && (c - base) % 60 == 0 && (c - base) / 60 < total {
                v[((c - base) / 60) as usize] = true;
            }
        }
        *used = (key, v);
    }
    let u = &used.1;
    if count < 20 || start < 0 || (start + count) as u32 > (u.len() as u32) {
        return;
    }
    for _ in 0..5 {
        let mut best: Option<(i8, u32)> = None;
        for _ in 0..20 {
            let i = (exe::utils_random(count) + start) as u32;
            let row = base + 60 * i;
            let weight = read_i8(row + 0x3b);
            if !u[i as usize] && read_i32(row + 0x37) == read_i32(nation) && short_name(row) && best.is_none_or(|(m, _)| weight > m) {
                best = Some((weight, row));
            }
        }
        if let Some((_, row)) = best {
            write_usize(p + staff::COMMON_NAME, row);
            fixed!("option grey_players_names", "grey player {} nicknamed", read_i32(p));
            return;
        }
    }
}

// ---- manage_any_team (Tweaks src/jogo/assumir.rs, the grey players part) ----

/// Option manage_any_team: the human manager's senior national team gets grey players to fill its squad like a club
/// (`top_up_club_squad` leaves a national team with a human manager alone). True = treat it as a computer's.
pub(crate) unsafe fn human_national_team_gets_greys(club: Club) -> bool {
    if !option_on!("manage_any_team") {
        return false;
    }
    let (nations, total, id) = (read_i32(G_NATION_COUNT), read_i32(G_CLUB_COUNT), read_i32(club.addr()));
    let senior = id >= total - 2 * nations && id < total - nations;
    if senior {
        fixed!("option manage_any_team", "national team {} of a human manager gets grey players", id);
    }
    senior
}

// ---- manager_offers (Tweaks src/jogo/ofertas.rs) ----

/// A human manager (one of the last 16 staff records, classification 1).
unsafe fn human(p: u32) -> bool {
    let n = read_u32(G_STAFF_COUNT);
    p != 0 && read_u32(p) < n && read_u32(p) + 16 >= n && read_u8(p + staff::CLASSIFICATION) == 1
}

/// Option manager_offers: for a human manager and a club vacancy, the suitability is only "a step up" (unemployed, or a
/// club of higher reputation than his). `None` keeps the original.
pub(crate) unsafe fn human_suitable(p: u32, club: Club) -> Option<u8> {
    if !option_on!("manager_offers") || !human(p) || club.addr() == 0 || exe::database_is_national_team(club) != 0 {
        return None;
    }
    let mine = read_usize(p + staff::CLUB_JOB);
    let step_up = mine == 0 || (mine != club.addr() && club.reputation() > Club(mine).reputation());
    fixed!("option manager_offers", "human manager {} for the vacancy at club {}: a step up {}", read_i32(p), read_i32(club.addr()), step_up);
    Some(step_up as u8)
}

/// Option manager_offers: the human's score for a club vacancy gets a merit part, 0 to 6000: 0.5 board confidence (the
/// average of the four, 2000 to 10000; unemployed 0.4), 0.3 win rate (20% to 60%, with 10 games or more; else 0.4), 0.2
/// titles (two league titles, or one and two cups, fill it).
pub(crate) unsafe fn human_score(this: u32, p: u32, club: Club, score: i32) -> i32 {
    if !option_on!("manager_offers") || score <= -10000 || !human(p) || club.addr() == 0 || exe::database_is_national_team(club) != 0 {
        return score;
    }
    let mine = read_usize(p + staff::CLUB_JOB);
    let confidence = if read_usize(this) != 0 && mine != 0 && exe::database_is_national_team(mine) == 0 {
        let r = board_row(this, Club(mine));
        let o = [board_record::CONFIDENCE, board_record::SUPPORTERS_CONFIDENCE, board_record::STAFF_CONFIDENCE, board_record::CONFIDENCE_4];
        let average = o.iter().map(|&o| read_i16(r + o) as f64).sum::<f64>() / 4.0;
        ((average - 2000.0) / 8000.0).clamp(0.0, 1.0)
    } else {
        0.4
    };
    let records = read_usize(G_STAFF_RECORDS);
    let rec = if records != 0 { exe::staff_records_get_manager_record(records, p, 0) } else { 0 };
    let (win_rate, titles) = if rec != 0 {
        let (games, wins) = (read_i16(rec + manager_record::GAMES) as f64, read_i16(rec + manager_record::WINS) as f64);
        let a = if games >= 10.0 { ((wins / games - 0.2) / 0.4).clamp(0.0, 1.0) } else { 0.4 };
        let t = ((2.0 * read_i16(rec + manager_record::LEAGUES_WON) as f64 + read_i16(rec + manager_record::CUPS_WON) as f64) / 4.0).clamp(0.0, 1.0);
        (a, t)
    } else {
        (0.4, 0.0)
    };
    // ponytail: the scale (6000) and the weights are the Tweaks' study of 23/11; options if a measurement asks
    let merit = (6000.0 * (0.5 * confidence + 0.3 * win_rate + 0.2 * titles)) as i32;
    fixed!("option manager_offers", "human manager {} for club {}: score {} + merit {}", read_i32(p), read_i32(club.addr()), score, merit);
    score + merit
}

// ---- match_text_guard (Tweaks src/jogo/narracao.rs) ----

/// The Tweaks' match_text_guard, always on (a fix, not an option; Lucas, 20/12/2026): a commentary event whose text
/// pointer is null is shown as an empty line instead of closing the game (0x6d79a0 reads it without a test).
pub(crate) unsafe fn match_text(text: *const u8, event: i32) -> *const u8 {
    if !text.is_null() {
        return text;
    }
    fixed!("0x6d79a0", "match event {} has no text: an empty line", event);
    c"".as_ptr() as *const u8
}

// ---- manage_any_team (the team choice of a new career, Setup.cpp 0x822260) ----

/// The "nation" of the National teams item, in English and in Portuguese: the menu writes the name at +4 and the screen
/// keeps the pointer as the nation shown.
static NATIONAL_TEAMS_ITEM: [[u8; 0x40]; 2] = [item_named(b"National teams"), item_named(b"Sele\xe7\xf5es")];

const fn item_named(name: &[u8]) -> [u8; 0x40] {
    let mut b = [0u8; 0x40];
    let mut i = 0;
    while i < name.len() {
        b[4 + i] = name[i];
        i += 1;
    }
    b
}

/// Option manage_any_team: the National teams item at the end of the nation chooser of Select Team (shown even with one
/// nation), or 0.
pub(crate) unsafe fn national_teams_choice() -> u32 {
    if option_on!("manage_any_team") { NATIONAL_TEAMS_ITEM[central_gate::language() as u32 as usize].as_ptr() as u32 } else { 0 }
}

/// Select Team with the National teams item chosen: every senior national team is listed (`Some(true)`), nothing else;
/// `None` keeps the original filter.
pub(crate) unsafe fn select_team_national(club: Club, shown: u32) -> Option<bool> {
    if shown == 0 || shown != national_teams_choice() {
        return None;
    }
    let (nations, total, id) = (read_i32(G_NATION_COUNT), read_i32(G_CLUB_COUNT), read_i32(club.addr()));
    Some(club.nation().addr() != 0 && id >= total - 2 * nations && id < total - nations)
}

// ---- national_team_jobs (Tweaks src/jogo/assumir.rs, `instalar_vagas`) ----

/// Option national_team_jobs: a national team that is not a senior one (our fix 0x69bafb already opens every senior
/// team's vacancy) opens its vacancy whatever its nation's head count (the original: more than 1000).
pub(crate) unsafe fn every_national_team_job(club: Club) -> bool {
    if !option_on!("national_team_jobs") {
        return false;
    }
    fixed!("option national_team_jobs", "national team {} of a nation with {} people opens its vacancy", read_i32(club.addr()), club.nation().number_staff());
    true
}
