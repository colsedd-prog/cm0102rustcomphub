//! What a file says of the screen of its competition and changes nothing of what is played, whoever plays it (docs/
//! improvements/central/FORMATO.en.md §3.8): the stage the screen opens on (`table.screen`), the competitions that share a
//! chooser of stages (`table.stage_menu`) and the day of the draw (`dates.draw`); the tables themselves are in
//! `central_table`. Without a file of the player's of the competition the screens are the game's.

use super::central_play::Play;
use super::*;
use cm0102_central::json::Json;

/// What the file in force says, for a competition with a file of the player's.
unsafe fn play(comp: League) -> Option<Play> {
    if !central::any() || comp.is_null() {
        return None;
    }
    Play::at(comp.addr()).filter(|play| central::edited(play.id))
}

/// Whether the chooser of stages leaves the season's own table out: the file opens the screen on the stage being played
/// ("stages"; the older files say "fases"), and the table is not the first of its groups; or on the groups inside it.
pub(crate) unsafe fn without_the_table(comp: u32) -> bool {
    let comp = League(comp);
    comp.current_stage() as i32 >= 0 && (play(comp).is_some_and(|play| matches!(play.value("table.screen").str(), Some("stages" | "fases"))) && central_stages::tables(comp).len() < 2
        || central_table::stands_for(comp).is_some())
}

/// The choosers of stages several competitions share (`table.stage_menu`), by the records: the ones the file lists, of
/// those of the career, and last the one of the file.
unsafe fn choosers() -> Vec<Vec<u32>> {
    if !central::any() {
        return Vec::new();
    }
    let played = |of: &Json| central::row_of_ref(of).filter(|row| central_stages::comp_object(*row) != 0).map(|row| club_comp_record(row as u32));
    central_store::edited_keys().into_iter().filter_map(|key| {
        let file = central::file(key)?;
        let list = file.at("table.stage_menu").arr();
        let own = played(&key.into()).filter(|_| !list.is_empty())?;
        Some(list.iter().filter_map(played).filter(|record| *record != own).chain([own]).collect::<Vec<u32>>())
    }).filter(|all| all.len() > 1).collect()
}

/// The competitions that share the chooser of stages of one; none for a competition in no chooser.
pub(crate) unsafe fn stage_menu(record: u32) -> Vec<u32> {
    choosers().into_iter().find(|all| all.contains(&record)).unwrap_or_default()
}

/// The competitions the menus leave out: another one's chooser of stages has them. Of two files that list each other, the
/// first one's stays.
pub(crate) unsafe fn in_anothers_menu() -> Vec<u32> {
    left_out(choosers())
}

fn left_out(choosers: Vec<Vec<u32>>) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    for mut all in choosers {
        if all.pop().is_some_and(|own| !out.contains(&own)) {
            out.extend(all);
        }
    }
    out
}

/// The day (of the year) and the year the next edition of a cup is drawn on (`dates.draw`), from the day its season is set
/// up (`dates.setup`, or the turnover of its nation) to that day, while the edition shown is the last one's.
pub(crate) unsafe fn draw_ahead(comp: u32) -> Option<(u16, u16)> {
    let play = play(League(comp)).filter(|play| !play.value("dates.draw").is_null())?;
    let draw = central_cup::day_of(play.value("dates.draw"))?;
    central_cup::waits_for_draw(comp, &play).then(|| central_cup::next_time(draw))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_choosers_that_list_each_other() {
        assert_eq!(left_out(vec![vec![1, 2, 9], vec![5, 6]]), [1, 2, 5]);
        assert_eq!(left_out(vec![vec![1, 2], vec![2, 1]]), [1], "the first one's file keeps its place in the menus");
    }
}
