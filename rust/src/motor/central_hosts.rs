//! The hosts of a competition as its file says them (`hosts.editions`, docs/COMPETITION_FILES.md, 3.7). They are
//! entries of the game's own table (`G_HOST_COUNTRY`), which opens the bids eight years before, draws one of them five years
//! before, moves an edition that is past on and goes into the save; the grounds of the matches, the history and the news ask it.

use super::central_play::Play;
use super::*;
use cm0102_central::calendar::every;
use cm0102_central::json::Json;
use cm0102_central::rounds::Day;
use std::sync::Arc;

/// The day of the decision of an entry that does not say it, the most common one of the game's own.
const JULY_10: (i32, i32) = (10, 7);

/// What an entry says of its bids while none is drawn (`host_entry::CHOSEN_BID`): not open yet, open, and never drawn, for the first
/// one hosts.
const CLOSED: i8 = -2;
const OPEN: i8 = -1;
const FIXED: i8 = -3;

/// An entry of the table.
type Entry = [u8; HOST_ENTRY_SIZE as usize];

/// An entry of the table, by the names of the file (`nation`: the row of one in the database): its bids, up to three, a missing
/// one or one of a nation the database does not have being another's again, so that the draw always finds a host. `None`
/// without any.
fn entry(row: u32, edition: &Json, nation: &dyn Fn(&str) -> Option<u32>) -> Option<Entry> {
    let hosts = |bid: &Json| {
        let mut of = bid.arr().iter().filter_map(|n| nation(n.str()?));
        [of.next(), of.next()].map(|n| n.unwrap_or(u32::MAX))
    };
    let bids: Vec<[u32; 2]> = edition.get("bids").arr().iter().map(hosts).collect();
    let chosen: i8 = match edition.get("status").str() {
        Some("closed") => CLOSED,
        Some("open") => OPEN,
        Some(status) => status.strip_prefix("chosen:").and_then(|k| k.parse().ok()).filter(|k| (0..3).contains(k)).unwrap_or(FIXED),
        None => FIXED,
    };
    let (day, month) = edition.get("decision").str().and_then(|d| d.split_once('/')).and_then(|(d, m)| Some((d.parse().ok()?, m.parse().ok()?))).unwrap_or(JULY_10);
    let mut out = [0u8; HOST_ENTRY_SIZE as usize];
    let mut put = |at: u32, bytes: &[u8]| out[at as usize..(at + (bytes.len() as u32)) as usize].copy_from_slice(bytes);
    put(host_entry::COMP, &row.to_le_bytes());
    put(host_entry::YEAR, &(edition.get("year").int().unwrap_or(0) as u16).to_le_bytes()); // (0: every year)
    for k in 0..3 {
        let bid = (0..bids.len()).map(|j| bids[(k + j) % bids.len()]).find(|bid| bid[0] != u32::MAX)?;
        put(host_entry::HOST + ((8 * k) as u32), &bid[0].to_le_bytes());
        put(host_entry::CO_HOST + ((8 * k) as u32), &bid[1].to_le_bytes());
    }
    put(host_entry::CHOSEN_BID, &chosen.to_le_bytes());
    put(host_entry::DECISION_DAY, &((Day::new(day, month, 2001) - Day::new(1, 1, 2001)) as u16).to_le_bytes());
    Some(out)
}

/// The hosts of a competition from the year the career starts in, an entry for each edition in as many years as a byte holds: when
/// one is past, the game gives it those years more, opens its bids eight years before it and draws one of them five years before.
/// The file's (`own`, of its `listed` editions) take turns; a year they leave out has the game's own (`was`) or, where the game has
/// none, the file's next. One for every year is alone, and without a nation of the database in the file's the game's stay.
fn turns(mut own: Vec<Entry>, was: Vec<Entry>, listed: u32, every: i32, start: i32) -> Vec<Entry> {
    let year = |e: &Entry| u16::from_le_bytes([e[host_entry::YEAR as usize], e[(host_entry::YEAR + 1) as usize]]) as i32;
    if own.is_empty() || own.iter().any(|e| year(e) == 0) {
        return if own.is_empty() { was } else { own };
    }
    own.sort_by_key(year);
    let (first, long) = (year(&own[0]), 127 / every * every);
    let comes = |e: &Entry, y: i32, again: i32| y == year(e) || again > 0 && y > year(e) && (y - year(e)) % again == 0;
    let of = |y: i32| own.iter().rev().find(|e| comes(e, y, every * listed as i32))
        .or_else(|| was.iter().rev().find(|e| year(e) == 0 || comes(e, y, e[host_entry::EDITION_INTERVAL as usize] as i32)))
        .or_else(|| (y > first && (y - first) % every == 0).then(|| &own[(((y - first) / every) as u32 % (own.len() as u32)) as usize]));
    (start..start + long).filter_map(|y| {
        let mut e = *of(y)?;
        let bid = match e[host_entry::CHOSEN_BID as usize] as i8 {
            FIXED => FIXED,
            _ if y - start >= 5 && y != year(&e) => CLOSED,
            CLOSED if y - start < 5 => OPEN, // too late for a draw: the first one hosts
            bid => bid,
        };
        e[host_entry::YEAR as usize..(host_entry::YEAR + 2) as usize].copy_from_slice(&(y as u16).to_le_bytes());
        e[host_entry::CHOSEN_BID as usize] = bid as u8;
        e[host_entry::EDITION_INTERVAL as usize] = long as u8;
        Some(e)
    }).collect()
}

/// The competitions whose hosts the player's files say, each with its row and its file.
unsafe fn given() -> Vec<(&'static str, u32, Arc<Json>)> {
    let own = |id: &str, file: &Json| { let editions = file.at("hosts.editions"); !editions.arr().is_empty() && central::original(id).is_none_or(|was| was.at("hosts.editions") != editions) };
    central::comp_ids().into_iter().filter(|id| central::edited(id)).filter_map(|id| Some((id, central::row_of(id)?, central::file(id)?))).filter(|(id, _, file)| own(id, file)).collect()
}

/// Whether the hosts of the competition of a row are the player's: the game's routines that change them after an edition leave
/// those alone.
pub(crate) unsafe fn by_file(row: u32) -> bool {
    central::any() && given().iter().any(|g| g.1 == row)
}

/// Puts the hosts of the player's files in the place of the game's for their competitions, when a new career makes its table.
pub(crate) unsafe fn into_table(this: u32) {
    if !central::any() || read_usize(this) == 0 {
        return;
    }
    let given = given();
    if given.is_empty() {
        return;
    }
    let mut rows: Vec<Entry> = host_entries(this).map(|e| core::ptr::read_unaligned(e as *const Entry)).collect();
    for (id, row, file) in given {
        let editions = file.at("hosts.editions").arr();
        let own: Vec<Entry> = editions.iter().filter_map(|e| entry(row, e, &central::nation_row)).collect();
        central::announce(format!("central: {}: the hosts of {} editions", id, own.len()));
        let (was, others) = rows.into_iter().partition(|e| e[..4] == row.to_le_bytes());
        rows = others;
        rows.extend(turns(own, was, editions.len() as u32, every(&file), read_u16(G_CURRENT_DATE_YEAR) as i32));
    }
    let table = exe::crt_malloc((rows.len() * (HOST_ENTRY_SIZE as usize)) as u32);
    if table == 0 {
        return show_error_at(central_play::source_file(), 61);
    }
    for (k, row) in rows.iter().enumerate() {
        core::ptr::write_unaligned((table + ((k * (HOST_ENTRY_SIZE as usize)) as u32)) as *mut Entry, *row);
    }
    exe::crt_free(read_usize(this));
    write_usize(this, table);
    write_i16(this + 4, rows.len() as i16);
    exe::crt_qsort(table, rows.len() as u32, HOST_ENTRY_SIZE as u32, host_country_compare_entries as *const () as u32);
}

/// The nations that host an edition: of the competition `id` in its year `year`, or of another one so many years from it
/// (`{"of": "fifa_world_cup", "years": 2}`).
pub(crate) unsafe fn of(id: &str, year: i32, source: &Json) -> Vec<u32> {
    let Some(row) = central::row_of(source.get("of").str().unwrap_or(id)) else { return Vec::new() };
    let (mut first, mut second) = (-1i32, -1i32);
    let year = year + source.get("years").int().unwrap_or(0) as i32;
    let n = exe::hostcountry_find_hosts(read_usize(G_HOST_COUNTRY), row as u32, year as u16 as u32, &mut first, &mut second, 1);
    [first, second].into_iter().take(n as i8 as u32 as usize).filter(|n| (0..read_i32(G_NATION_COUNT)).contains(n)).map(|n| n as u32).collect()
}

/// The original's two tournaments of clubs change their hosts after each edition, as their code does.
pub(crate) unsafe fn turn(record: u32) {
    match central::id_of(record) {
        Some("ofc_club_championship") => alternate_oceania_club_champ_host(read_usize(G_HOST_COUNTRY)),
        Some("fifa_club_world_championship") => redraw_world_club_and_confed_hosts(read_usize(G_HOST_COUNTRY)),
        _ => {}
    }
}

/// Whether the history of the competition has the host of each edition.
pub(crate) unsafe extern "thiscall" fn has_hosts(this: u32) -> u32 {
    Play::at(this).is_some_and(|play| !play.value("hosts.editions").arr().is_empty()) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_of_the_table() {
        let rows = ["Mexico", "United States", "Canada", "Cuba"];
        let nation = |name: &str| rows.iter().position(|n| *n == name).map(|k| k as u32);
        let of = |text: &str| entry(7, &Json::parse(text).unwrap(), &nation);
        let word = |e: &[u8], at: u32| u32::from_le_bytes([e[at as usize], e[(at + 1) as usize], e[(at + 2) as usize], e[(at + 3) as usize]]);
        let bids = |e: &[u8]| (0..3).map(|k| [word(e, 6 + 8 * k), word(e, 10 + 8 * k)]).collect::<Vec<_>>();
        let e = of(r#"{"year": 2003, "bids": [["Mexico", "United States"]], "status": "fixed", "decision": null}"#).unwrap();
        assert_eq!((word(&e, 0), u16::from_le_bytes([e[4], e[5]]), bids(&e)), (7, 2003, vec![[0, 1]; 3]));
        assert_eq!((e[0x1e] as i8, u16::from_le_bytes([e[0x1f], e[0x20]])), (-3, 190));
        // a nation the database does not have, and a bid more than there are: another one takes the place
        let e = of(r#"{"year": 2007, "bids": [["Atlantis"], ["Canada"], ["Cuba", "Atlantis"]], "status": "chosen:0", "decision": "02/01"}"#).unwrap();
        assert_eq!((bids(&e), e[0x1e] as i8, e[0x1f]), (vec![[2, u32::MAX], [2, u32::MAX], [3, u32::MAX]], 0, 1));
        let e = of(r#"{"year": null, "bids": [["Canada"], ["Cuba"]], "status": "open"}"#).unwrap();
        assert_eq!((u16::from_le_bytes([e[4], e[5]]), bids(&e), e[0x1e] as i8), (0, vec![[2, u32::MAX], [3, u32::MAX], [2, u32::MAX]], -1));
        assert!(of(r#"{"year": 2003, "bids": [["Atlantis"]], "status": "fixed"}"#).is_none() && of(r#"{"year": 2003, "bids": []}"#).is_none());
    }

    /// The years, the hosts and what is said of the bids, of the entries up to `until`.
    #[test]
    fn the_editions_take_turns() {
        let of = |year: u16, host: u8, bid: i8, years: u8| {
            let mut e = [0u8; HOST_ENTRY_SIZE as usize];
            e[4..6].copy_from_slice(&year.to_le_bytes());
            [e[6], e[0x1e], e[0x21]] = [host, bid as u8, years];
            e
        };
        let seen = |t: Vec<Entry>, until: u16| t.iter().map(|e| (u16::from_le_bytes([e[4], e[5]]), e[6], e[0x1e] as i8)).filter(|e| e.0 <= until).collect::<Vec<_>>();
        // Euro: the game's of 2000, 2004 and 2008, one after the other; a file that gives 2012 alone
        let was = || vec![of(2000, 1, 0, 12), of(2004, 2, 1, 12), of(2008, 3, CLOSED, 12)];
        let t = turns(vec![of(2012, 9, FIXED, 0)], was(), 1, 4, 2001);
        assert_eq!((t.len(), t.iter().all(|e| e[0x21] == 124)), (31, true));
        assert_eq!(seen(t, 2020), [(2004, 2, 1), (2008, 3, CLOSED), (2012, 9, FIXED), (2016, 9, FIXED), (2020, 9, FIXED)]);
        // a year the file leaves out between two of its own, and one the game has none for
        assert_eq!(seen(turns(vec![of(2012, 9, CLOSED, 0), of(2004, 8, 2, 0)], was(), 2, 4, 2001), 2024), [(2004, 8, 2), (2008, 3, CLOSED), (2012, 9, CLOSED), (2016, 2, CLOSED), (2020, 9, CLOSED), (2024, 1, CLOSED)]);
        assert_eq!(seen(turns(vec![of(2003, 8, FIXED, 0), of(2007, 9, FIXED, 0)], vec![], 2, 2, 2001), 2011), [(2003, 8, FIXED), (2005, 9, FIXED), (2007, 9, FIXED), (2009, 9, FIXED), (2011, 9, FIXED)]);
        // a career long after the file's editions; the draw of a near one is behind
        assert_eq!(seen(turns(vec![of(2003, 8, CLOSED, 0), of(2005, 9, 1, 0)], vec![], 2, 2, 2026), 2033), [(2027, 8, OPEN), (2029, 9, 1), (2031, 8, CLOSED), (2033, 9, CLOSED)]);
        assert_eq!((seen(turns(vec![], was(), 1, 4, 2001), 2008).len(), seen(turns(vec![of(0, 7, FIXED, 0)], was(), 1, 4, 2001), 2099)), (3, vec![(0, 7, FIXED)]));
    }
}
