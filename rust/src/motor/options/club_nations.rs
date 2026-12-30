//! The friendlies of a national team arranged by the human who manages it (option `national_team_friendlies`): at home or
//! away, on the dates the game keeps for the national teams, with whom he invites. The other nation says yes when it is
//! near his in the FIFA ranking. The game no longer arranges any for him: an invitation of the others waits for his answer.
use super::opt_club::today;
use super::*;
use cm0102_central::rounds::Day;

pub(crate) static OPTIONS: &[GameOption] = &[
    GameOption { key: "national_team_friendlies", label: "Friendlies of your nation", choices: OFF_ON },
    GameOption { key: "continental_cups_always", label: "Every continent's club cups", choices: OFF_ON },
    GameOption { key: "friendly_rank_window", label: "Friendlies: who accepts", choices: &["10/30", "5/15", "20/50", "Any"] },
];

/// How many places above his nation in the ranking, and how many below, the others may be to accept.
const WINDOWS: [[i32; 2]; 4] = [[10, 30], [5, 15], [20, 50], [i32::MAX / 2; 2]];

/// Whether the friendlies of a team go by the option: a nation's first team, not its under-21 nor its "B".
pub(crate) unsafe fn arranges(team: Club) -> bool {
    option_on!("national_team_friendlies") && !team.is_null() && !team.nation().is_null() && exe::database_is_national_team(team) != 0
        && exe::database_get_national_team(team.nation()) == team.addr()
}

/// Whether a human who is not on holiday arranges those of a nation.
pub(crate) unsafe fn by_hand(nation: Nation) -> bool {
    option_on!("national_team_friendlies") && {
        let team = exe::database_get_national_team(nation);
        team != 0 && exe::human_manager_is_human_club(team, 0, 1, 0, 0) != 0
    }
}

/// The dates of the national teams, of the whole world or of a team's continent: each the address of its day and year.
unsafe fn dates(friendly: Friendly, team: Club) -> impl Iterator<Item = u32> {
    let own = team.nation().continent();
    let entries = (0..friendly.intl_date_count().max(0) as u32).map(move |k| friendly.intl_date_table() + k * 0x14);
    entries.filter(move |entry| {
        let continent = read_i32(entry + intl_date_entry::CONTINENT_ID);
        continent == -1 || own != 0 && continent == read_i32(own)
    }).map(|entry| entry + intl_date_entry::DATE)
}

/// Whether a team may have a friendly on a date: one of those, for a nation's team. (Clubs have every date.)
pub(crate) unsafe fn date_allowed(friendly: Friendly, team: Club, date: u32) -> bool {
    !arranges(team) || dates(friendly, team).any(|day| read_u32(day) == read_u32(date))
}

/// The calendar of friendlies of a nation's team, which has only those dates, in days from today.
unsafe fn calendar(team: Club) -> Vec<i32> {
    let now = today();
    let days = dates(Friendly(read_usize(G_FRIENDLY)), team).map(|day| Day::new(1, 1, read_u16(day + 2) as i32).plus(read_i16(day) as i32) - now);
    from_today(days.collect())
}

/// The days from today on, each once, in their order.
fn from_today(mut days: Vec<i32>) -> Vec<i32> {
    days.retain(|day| *day >= 0);
    days.sort_unstable();
    days.dedup();
    days
}

/// How many days from today a line of the calendar is (a club has every day). `None`: there are no more.
pub(crate) unsafe fn calendar_line(team: Club, line: i32) -> Option<i32> {
    if arranges(team) { calendar(team).get(line as u32 as usize).copied() } else { Some(line) }
}

/// Its pages, with so many lines in each (those of a club: `own`).
pub(crate) unsafe fn calendar_pages(team: Club, lines: i32, own: u8) -> u8 {
    if arranges(team) { calendar(team).len().div_ceil(lines as u32 as usize).max(1) as u8 } else { own }
}

/// The year after the date in the game's text: that calendar goes over some years.
pub(crate) unsafe fn add_year(team: Club, date: u32) {
    if arranges(team) {
        append_c_string(JOB_TEXT, cm0102_central::database::bytes(&format!(" {:02}", read_u16(date + 2) % 100)).as_ptr() as u32);
    }
}

/// The answer of a nation to another that invites it, by their places in the ranking.
fn accepts(inviter: i32, invited: i32, [above, below]: [i32; 2]) -> bool {
    (-above..=below).contains(&(invited - inviter))
}

/// In the answer to a request (3 yes, 4 no): that of a nation to a human's; `None` for the game's own rule.
pub(crate) unsafe fn reply(inviter: Club, invited: Club) -> Option<u8> {
    if !arranges(inviter) || !arranges(invited) || !by_hand(inviter.nation()) {
        return None;
    }
    let rankings = read_usize(read_usize(G_NATIONAL_TEAMS) + national_teams_fields::FIFA_RANKING);
    let place = |team: Club| read_u16(ranking_entry(rankings, team.nation().addr()) + fifa_ranking_entry::POSITION) as i32;
    let yes = accepts(place(inviter), place(invited), WINDOWS[option_value!("friendly_rank_window") as u32 as usize]);
    linha(&format!("national friendlies: {} (place {}) asked by {} (place {}): {}", read_u32(invited.addr()), place(invited), read_u32(inviter.addr()), place(inviter), if yes { "yes" } else { "no" }));
    Some(if yes { 3 } else { 4 })
}

/// In what the current human still has to invite somebody to: a friendly of his national team comes before one of his club.
pub(crate) unsafe fn team_first(manager: Staff) -> [Club; 2] {
    let team = manager.national_job();
    [if arranges(team) { team } else { Club(0) }, manager.club_job()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_accepts() {
        let yes = |window: u32| (1..=200).filter(|place| accepts(50, *place, WINDOWS[window as usize])).collect::<Vec<_>>();
        assert_eq!([0, 1, 2].map(|w| (yes(w)[0], *yes(w).last().unwrap())), [(40, 80), (45, 65), (30, 100)]);
        assert_eq!(yes(3).len(), 200);
        assert!(accepts(1, 1, WINDOWS[0]) && accepts(1, 31, WINDOWS[0]) && !accepts(1, 32, WINDOWS[0]));
    }

    #[test]
    fn the_calendar_has_each_date_once() {
        assert_eq!(from_today(vec![40, -3, 116, 40, 0, 158]), [0, 40, 116, 158]);
    }
}