//! The stages of a league the hub plays (docs/COMPETITION_FILES.md, 3.2): the play-offs, the groups and the
//! tables of a stretch of the season. The objects are the game's own `Cup_Stage` and `League_Stage`, which the game saves,
//! shows and plays; what the classes of the original decide about them (who comes in, when, what a result changes) the
//! file says.

use super::central_cup::CUP_OBJECT_SIZE;
use super::central_play::{source_file, Play};
use super::central_ties::STORED_ORDER;
use super::central_world::Career;
use super::*;
use cm0102_central::json::{object, Json};
use cm0102_central::mend::{self, legs_held};
use cm0102_central::pairs;
use cm0102_central::rounds::{self, CUP_RECORD, LEAGUE_RECORD};
use cm0102_central::rules::{of_nations, RULES};
use cm0102_central::season::{is_made, phases, stage_at, stage_numbers, stage_value};
use cm0102_central::sides::{self, List, Side};

/// One stage of a competition in its season: its place in the game's object (`k`), its number in the file (`in_file`: the same, but in a
/// season without one of the stages before it: `Season::stages`), its item in the file's `stages` and which of the item's groups it is.
pub(crate) struct Stage<'p> {
    play: &'p Play,
    k: u32,
    in_file: u32,
    item: u32,
    group: u32,
}

impl Play {
    /// How many stages the competition has, its own table left out.
    pub(crate) fn stage_count(&self) -> u32 {
        if self.season.stages.is_empty() && self.stage(0).is_some_and(|s| s.is_ties()) {
            return 0; // `ties`: a stage of only some seasons
        }
        if !self.season.stages.is_empty() {
            return self.season.stages.len() as u32;
        }
        (stage_numbers(&self.file).filter(|k| *k >= 0 && self.stage(*k as u32).is_some()).max().unwrap_or(-1) + 1) as u32
    }

    /// The stages that say how far a club went, as the file lists them but for the one that decides the title: it comes before the
    /// others, for its phase may have the match for the third place too, listed (and played) before it.
    fn by_how_far(&self) -> Vec<Stage<'_>> {
        let (title, others): (Vec<_>, Vec<_>) = (0..self.stage_count()).filter_map(|k| self.stage(k)).filter(Stage::goes_further).partition(Stage::for_the_title);
        title.into_iter().chain(others).collect()
    }

    /// How many clubs the season's parallel tables take in all.
    pub(crate) fn clubs(&self) -> u32 {
        let groups = (0..self.stage_count()).filter_map(|k| self.stage(k)).filter(|s| s.is_group());
        self.season.clubs.max(0) as u32 + groups.map(|s| s.size()).sum::<u32>()
    }

    /// The name of the season's own table: the first of `table.labels`, `table.label` (a number of the game's or words of the
    /// file), or the one of the group it is (`labels` of the item of stage −1).
    pub(crate) fn table_label(&self) -> u32 {
        let said = self.value("table.label");
        let group = stage_at(&self.file, -1, true).and_then(|(item, group)| Some((stage_value(&self.file, item, "labels", &self.season)?, group)));
        let own = central_labels::of(self.value("table.labels"), said, 0).or_else(|| group.and_then(|(labels, group)| central_labels::of(labels, &NONE, group as u32)));
        own.unwrap_or(said.int().unwrap_or(0) as u32)
    }

    /// How many each of the parallel tables takes, the league's own first.
    pub(crate) fn group_sizes(&self) -> Vec<u32> {
        let groups = (0..self.stage_count()).filter_map(|k| self.stage(k)).filter(|s| s.is_group());
        core::iter::once(self.season.clubs.max(0) as u32).chain(groups.map(|s| s.size())).collect()
    }

    /// The competitions whose matches the season's own table counts (`table.sum_of`: the two tournaments of a year): it has
    /// none of its own, and is over when they are.
    pub(crate) fn sum_of(&self) -> Vec<&str> {
        self.value("table.sum_of").arr().iter().filter_map(Json::str).collect()
    }

    /// The seasons of those competitions.
    unsafe fn summed(&self) -> Vec<Play> {
        self.sum_of().into_iter().filter_map(|id| Play::of(club_comp_record(central::row_of(id)? as u32), self.season.year)).collect()
    }

    /// How many matches a club has in the season's own table when it only sums others.
    pub(crate) unsafe fn matches_summed(&self) -> i64 {
        self.summed().iter().map(|p| p.value("rules.games_per_club").int().filter(|n| *n > 0).unwrap_or((p.season.clubs - 1).max(0) * p.season.legs)).sum()
    }

    /// The rounds of the season's own table: the ones of the competitions it sums, in the order of their days.
    pub(crate) unsafe fn own_rounds(&self) -> Option<Vec<u8>> {
        if self.sum_of().is_empty() {
            return self.rounds(true);
        }
        let mut all: Vec<Vec<u8>> = self.summed().iter().filter_map(|p| p.rounds(true)).flat_map(|t| t.chunks_exact(LEAGUE_RECORD).map(<[u8]>::to_vec).collect::<Vec<_>>()).collect();
        let word = |round: &[u8], at: u32| i16::from_le_bytes([round[at as usize], round[(at + 1) as usize]]);
        all.sort_by_key(|round| (word(round, league_round_date::YEAR_OFFSET), word(round, league_round_date::DAY)));
        (!all.is_empty()).then(|| all.concat())
    }

    /// How many clubs its division has: the ones of the parallel tables, or everyone who enters a cup with groups.
    pub(crate) fn wants(&self) -> u32 {
        let entered = self.value("table.clubs").int().filter(|n| self.group_cup() && *n > 0);
        entered.map_or_else(|| self.clubs(), |n| n as u32)
    }

    /// The matches between clubs level on points at the end of the table of a league without other stages, when the rules ask for them
    /// (`central_ties`).
    pub(crate) fn ties(&self) -> Option<Stage<'_>> {
        self.stage(0).filter(|s| !self.season.ties && s.is_ties() && self.value("rules.tiebreak_matches").int().unwrap_or(0) != 0)
    }

    /// Whether the clubs start the season in parallel tables, the league's own being the first of them.
    pub(crate) fn in_groups(&self) -> bool {
        self.stage(0).is_some_and(|s| s.is_group())
    }

    /// Whether the season ends in tables whose places are its own (`"decides": "places"`): a championship and a relegation
    /// group, or the sum of two halves. The bands of the league are theirs then: the ones of the top the first one's, the
    /// ones of the bottom the last one's.
    pub(crate) fn last_tables(&self) -> Vec<u32> {
        (0..self.stage_count()).filter(|k| self.stage(*k).is_some_and(|s| s.settles() && !s.is_group())).collect()
    }

    /// The groups that a cup which begins with a knockout goes on to, the last ones it has: its places are counted in them (`tables`).
    fn last_groups(&self) -> Vec<u32> {
        let groups: Vec<Stage> = (0..self.stage_count()).filter_map(|k| self.stage(k)).filter(|s| !s.knockout() && !s.shown_only()).collect();
        let last = groups.last().map(|s| s.item);
        groups.iter().filter(|s| Some(s.item) == last).map(|s| s.k).collect()
    }

    /// Whether the season has two champions: the first of its table and the one of a later table that decides a title too
    /// (Argentina's two halves).
    fn two_titles(&self) -> bool {
        let title = |s: Stage| !s.knockout() && s.window().is_none() && s.value("decides").str() == Some("title");
        self.value("rules.bits").int().is_some_and(|bits| bits & 1 != 0) && (0..self.stage_count()).filter_map(|k| self.stage(k)).any(title)
    }

    /// Whether the first places of the table only qualify for what comes after (`rules.bits`: 8 without 2).
    fn only_qualifies(&self) -> bool {
        self.value("rules.bits").int().is_some_and(|bits| bits & 10 == 8)
    }

    /// The Brazilian Serie C (whose table is drawn) and the Finnish First Division draw their matches before the table is
    /// put in order, and their groups come after the league's own; in the other leagues in groups the tables come first.
    pub(crate) fn matches_first(&self) -> bool {
        self.in_groups() && (self.value("table.order").str() == Some("drawn") || self.value("class.modes.format").str() == Some("split_by_latitude"))
    }

    /// Whether each group of the season keeps its number of clubs, whoever comes to it from above (`rules.keeps_size`).
    pub(crate) fn keeps_size(&self) -> bool {
        self.value("rules.keeps_size").bool() == Some(true)
    }

    /// A band of a table of the season by the file: of a group's or a last table's own places, or of the league's.
    pub(crate) fn band_of(&self, stage: Option<&Stage>, band: &str) -> i64 {
        let own = stage.map_or(&NONE, |s| s.value("places"));
        if own.is_null() { self.value(&format!("rules.promotion.{band}")) } else { own.get(band) }.int().unwrap_or(0).max(0)
    }

    /// How many go down from a table of a group that keeps its size whatever comes from above: what the file says less the most that may
    /// go up from the group (from all of its last tables, when the season ends in several). `central_turnover::keep_sizes` has the others.
    pub(crate) fn sure_to_go_down(&self, stage: Option<&Stage>) -> i64 {
        let up = |s: Option<&Stage>| self.band_of(s, "direct") + self.band_of(s, "playoff_up");
        let most = match stage {
            Some(s) if !s.is_group() => self.last_tables().into_iter().filter_map(|k| self.stage(k)).map(|s| up(Some(&s))).sum(),
            s => up(s),
        };
        (self.band_of(stage, "relegated") - most).max(0)
    }

    /// The stretches of the season whose winner takes a place of the promotion play-off (`winner`), as in the Netherlands
    /// and in the Belgian Second Division.
    fn stretches_won(&self) -> Vec<u32> {
        let gives = |s: &Stage| s.window().is_some() && s.value("winner").get("qualifies").str() == Some("playoff_up");
        (0..self.stage_count()).filter(|k| self.stage(*k).as_ref().is_some_and(gives)).collect()
    }

    /// The stage in place `k`; `None` past the last one the season has (`"made": false` leaves one out).
    pub(crate) fn stage(&self, k: u32) -> Option<Stage<'_>> {
        let number = self.season.number(i32::try_from(k).ok()?)?;
        stage_at(&self.file, number, true).filter(|(item, _)| is_made(&self.file, *item, &self.season)).map(|(item, group)| Stage { play: self, k, in_file: number as u32, item: item as u32, group: group as u32 })
    }
}

impl Play {
    /// The item of the file's stages that a table of the competition is; `None` for a league's own table, which is none of them
    /// (its members are the file's).
    pub(crate) unsafe fn item_of(&self, league: League, table: League) -> Option<u32> {
        if table.addr() == league.addr() {
            return stage_at(&self.file, -1, true).map(|(item, _)| item).map(|x| x as u32);
        }
        self.stage(u32::try_from(table.stage_index() as i8).ok()?).map(|s| s.item)
    }
}

/// What puts clubs in the order of the season so far (`seeds`, `cross`).
enum Campaign {
    /// By the last table each played in.
    Places,
    /// By the points of the whole competition, without the stages of these numbers.
    Points(Vec<i64>),
    /// By the ranking of clubs (`ranking`).
    Ranking,
    /// By the place in the group and then by its points: every winner before every runner-up.
    PlacesPoints,
}

impl Campaign {
    /// `None` for a list of numbers, or nothing.
    fn read(said: &Json) -> Option<Campaign> {
        match said.str().or(said.get("by").str())? {
            "ranking" => Some(Campaign::Ranking),
            "places_campaign" => Some(Campaign::PlacesPoints),
            "campaign" => Some(Campaign::Points(said.get("without").arr().iter().filter_map(Json::int).collect())),
            _ => Some(Campaign::Places),
        }
    }
}

/// The place in a competition's object of the stage its file gives this number; `None` for one the season does not have.
pub(crate) unsafe fn place_of_stage(league: League, number: u32) -> Option<u32> {
    Play::at(league.addr()).map_or(Some(number as i32), |play| play.season.place(number as i32)).map(|k| k as u32)
}

/// The object of the stage its file gives this number, when it is made.
unsafe fn stage_numbered(league: League, number: u32) -> Option<u32> {
    stage_object(league, place_of_stage(league, number)?)
}

static NONE: Json = Json::Null;

/// The clubs that come into a round of a cup's own knockout from other competitions (`sides` of the round) take the places
/// kept for them, one round after the other, as soon as those are known. Until then the game puts the draw of the round off,
/// a day at a time, as it does with the original's UEFA Cup, which waits for the Champions League.
pub(crate) unsafe fn take_late(cup: Cup, play: &Play) {
    let league = League(cup.addr());
    let entry = |k: u32| cup.team_table() + 6 * k;
    let all: Vec<(u32, &str)> = play.value("stages.0.rounds").arr().iter().enumerate().flat_map(|(r, round)| round.get("sides").arr().iter().map(move |s| (r, s.str().unwrap_or("")))).map(|x| (x.0 as u32, x.1)).collect();
    let own = Stage { play, k: u32::MAX, in_file: u32::MAX, item: 0, group: 0 };
    loop {
        let clubs: Vec<u32> = (0..if cup.team_table() == 0 { 0 } else { cup.team_count().max(0) as u32 }).map(|k| read_usize(entry(k) + cup_team_entry::CLUB)).collect();
        let empty: Vec<u32> = (0..clubs.len()).filter(|k| clubs[*k] == 0).map(|x| x as u32).collect();
        let left = &all[all.len().saturating_sub(empty.len())..];
        let Some(round) = left.first().map(|s| s.0) else { return };
        let names: Vec<&str> = left.iter().take_while(|s| s.0 == round).map(|s| s.1).collect();
        // (the season of another cup may not have turned yet: its places are the ones of the last, unless it has none this year)
        let is_cup = |other: League| other.comp_type() != comp_type::LEAGUE || Play::at(other.addr()).is_some_and(|p| p.group_cup() && !p.is_division());
        let of_last = |other: League| other.active() != 0 && is_cup(other) && other.year() + central_cup::years(other.addr()) <= league.year();
        if names.iter().filter_map(|name| known(name)).any(|(other, known)| of_last(other) || !known && central_watch::waits(league, Some(other))) {
            return;
        }
        let mut list: Vec<u32> = clubs.into_iter().filter(|c| *c != 0).collect();
        let had = list.len();
        list.extend(names.iter().map(|name| own.list_of(league, name, true).and_then(|(list, nth)| list.get(nth as usize).copied()).unwrap_or(0)));
        own.fill(league, &mut list, &[vec![""; had], names.clone()].concat());
        let came = &list[had..];
        for (at, club) in empty.iter().zip(came) {
            write_usize(entry(*at) + cup_team_entry::CLUB, *club);
            write_u8(entry(*at) + cup_team_entry::SEED_LEVEL, 0);
            write_u8(entry(*at) + cup_team_entry::STATUS, 0);
        }
        central_continental::arrived(league, play, came, [&NONE; 3]);
        central_teams::begin(league.addr(), came);
        bra_nat_first_call_virtual_no_args(cup.addr(), comp_vtable::SET_PREDICTED_POSITIONS);
        play.log(&format!("round {}: came from other competitions: {}", round + 1, central_mend::names(came)));
        if came.len() < names.len() {
            return;
        }
    }
}

/// Two places in the tables of virtual routines that `vtables.rs` has no name for.
pub(crate) const BUILD_FATE_NEWS_TEXT: u32 = 0x48;
pub(crate) const GET_CLUB_ARRAY: u32 = 0xa0;

impl Stage<'_> {
    /// A member of the stage; null when the file leaves it out or says "parent" (as in the competition's own table).
    pub(crate) fn value(&self, member: &str) -> &Json {
        stage_value(&self.play.file, self.item as usize, member, &self.play.season).filter(|v| v.str() != Some("parent")).unwrap_or(&NONE)
    }

    fn number(&self, member: &str, own: impl Into<i64>) -> u32 {
        self.value(member).int().unwrap_or(own.into()) as u32
    }

    /// What its sides are: the clubs of the competition's own type, unless the file says another.
    fn club_sides(&self) -> u32 {
        self.number("club_sides", self.play.value("rules.club_type").int().unwrap_or(1))
    }

    /// A number the tables have from the competition: a league's object holds it (`own`); a cup's holds other things there,
    /// and its file says it (`path`; `none` when it does not).
    unsafe fn of_comp(&self, comp: League, path: &str, own: impl FnOnce() -> i64, none: i64) -> i64 {
        if comp.comp_type() == comp_type::LEAGUE { own() } else { self.play.value(path).int().unwrap_or(none) }
    }

    /// The name of the stage: the file's own words (`labels`, and of a parallel table the ones of `table.labels` after the
    /// first, the league's own), or a number of the game's; the groups that count from `label_base` have one each.
    pub(crate) fn label(&self) -> u32 {
        let before = || (0..self.k).filter(|k| self.play.stage(*k).is_some_and(|s| s.is_group())).count();
        let of_table = || if self.is_group() { central_labels::of(self.play.value("table.labels"), &NONE, (1 + before()) as u32) } else { None };
        central_labels::of(self.value("labels"), self.value("label"), self.group).or_else(of_table)
            .unwrap_or_else(|| self.value("label_base").int().map_or_else(|| self.number("label", 0), |base| (base + self.in_file as i64) as u32))
    }

    pub(crate) fn knockout(&self) -> bool {
        self.value("type").str() == Some("knockout")
    }

    pub(crate) fn is_ties(&self) -> bool {
        self.value("tie_matches").has("between")
    }

    /// One of the parallel tables the clubs start the season in: its places are final, as the ones of the league's own.
    fn is_group(&self) -> bool {
        !self.knockout() && self.window().is_none() && !self.shown_only() && self.phase() == Some(0)
    }

    /// A group inside a table, shown as a table of its own (`display_only`): its matches are the other's.
    pub(crate) fn shown_only(&self) -> bool {
        self.value("display_only").int() == Some(1)
    }

    /// Whether it is played after the tables whose places are the season's: not a stretch of it, nor a group only shown.
    fn goes_further(&self) -> bool {
        self.window().is_none() && !self.settles() && !self.shown_only() && !self.is_ties()
    }

    /// The table a group only shown is inside: the last one before it with groups of its own, or the competition's (−1).
    pub(crate) fn inside(&self) -> i32 {
        let has_groups = |k: &u32| self.play.stage(*k).is_some_and(|s| !s.shown_only() && s.value("opponents").has("groups"));
        (0..self.k).rev().find(has_groups).map_or(-1, |k| k as i32)
    }

    unsafe fn shown(&self, league: League) -> Option<League> {
        match self.inside() {
            -1 => Some(league),
            k => stage_object(league, k as u32).map(League),
        }
    }

    /// Brings the rows of a group only shown up to the ones its clubs have in the table it is inside.
    unsafe fn show(&self, league: League) {
        let (Some(group), Some(table)) = (stage_object(league, self.k).map(League), self.shown(league)) else { return };
        for to in (0..group.club_count().max(0) as u32).map(|k| group.table() + k * league_table_row::SIZE) {
            if let Some(from) = table_row_of_club(table.table(), table.club_count(), read_usize(to)) {
                let of = league_table_row::TOTALS; // in all, at home and away, up to the mark
                core::ptr::copy_nonoverlapping((from + of) as *const u8, (to + of) as *mut u8, (league_table_row::STATUS - of) as usize);
            }
        }
        // the day of the last result: on it the game marks who goes through
        core::ptr::copy_nonoverlapping((table.addr() + league::LAST_RESULT_DATE) as *const u8, (group.addr() + league::LAST_RESULT_DATE) as *mut u8, 8);
        exe::league_sort_table(group, 0u32);
    }

    pub(crate) fn number_in_game(&self) -> u32 {
        self.k
    }

    /// How many of its first places go through, by their place or to a play-off (`qualify`, or its bands).
    pub(crate) fn through(&self) -> u32 {
        let places = self.value("places");
        let of = |band: &str| places.get(band).int().unwrap_or(0) as u32;
        if places.is_null() { self.number("qualify", 0) } else { of("direct") + of("playoff_up") }
    }

    /// How many clubs a parallel table has: as many as the league's own unless the file says it (a list: one for each group).
    pub(crate) fn size(&self) -> u32 {
        let size = self.value("size");
        size.arr().get(self.group as usize).unwrap_or(size).int().unwrap_or(self.play.season.clubs).max(0) as u32
    }

    /// The same of any table: a later one may only list the places its clubs come from, one each, or the pots its groups take one of each.
    pub(crate) fn clubs_listed(&self) -> u32 {
        let sides = self.sides();
        let listed = if sides.has("drawn") { sides.get("drawn") } else { sides }.arr().len();
        if self.value("size").is_null() && listed > 0 { listed as u32 } else { self.size() }
    }

    /// Whether its places are the season's (`"decides": "places"`, and every parallel table's): the turnover, the honours
    /// and the last positions read them.
    fn settles(&self) -> bool {
        self.is_group() || self.value("decides").str() == Some("places")
    }

    /// Its bands: the file's, or the league's own, which a last table has by its place (`Play::last_tables`). The ones that go down for
    /// sure alone, in a group that keeps its size.
    unsafe fn bands(&self, league: League) -> [u8; 4] {
        let mut bands = self.said_bands(league);
        if bands[3] > 0 && self.play.keeps_size() {
            bands[3] = self.play.sure_to_go_down(Some(self)) as u8;
        }
        bands
    }

    unsafe fn said_bands(&self, league: League) -> [u8; 4] {
        let said = self.value("places");
        if !said.is_null() || self.shown_only() {
            return ["direct", "playoff_up", "playoff_down", "relegated"].map(|band| said.get(band).int().unwrap_or(0) as u8);
        }
        let last = self.play.last_tables();
        if league.comp_type() != comp_type::LEAGUE {
            let [direct, up, down, out] = ["direct", "playoff_up", "playoff_down", "relegated"].map(|band| self.play.value(&format!("rules.promotion.{band}")).int().unwrap_or(0) as u8);
            return [self.number("qualify", direct) as u8, up, down, out];
        }
        if !last.contains(&self.k) {
            return read_u32(league.addr() + league::PROMOTED_COUNT).to_le_bytes();
        }
        let own = |band: &str, is: bool| if is { self.play.value(&format!("rules.promotion.{band}")).int().unwrap_or(0) as u8 } else { 0 };
        let (top, bottom) = (last.first() == Some(&self.k) && !self.play.only_qualifies(), last.last() == Some(&self.k));
        [own("direct", top), own("playoff_up", top), if bottom { self.play.play_offs_by_table() as u8 } else { 0 }, if bottom { self.play.relegated_by_table() as u8 } else { 0 }]
    }

    /// Whether it decides the title: its winner is the champion, or the first of it when it is a table.
    fn for_the_title(&self) -> bool {
        self.value("decides").str() == Some("title")
    }

    /// Whether who wins it may win the title: it decides it, or a stage on the way there takes clubs of it.
    fn toward_the_title(&self) -> bool {
        let of_this = |list: List| matches!(list, List::Stage(n) | List::StageBand(n, _) | List::StageGroup(n, _) if n == (self.in_file as usize));
        let takes = |s: &Stage| s.words().into_iter().filter_map(Side::read).any(|side| side.of.is_none() && of_this(side.list));
        self.for_the_title() || (self.k + 1..self.play.stage_count()).filter_map(|k| self.play.stage(k)).any(|s| takes(&s) && s.toward_the_title())
    }

    /// Whether its leader is the season's champion: the one of the first table after the season's own ones whose places are the
    /// season's (`Play::last_tables`), when no other stage decides the title and the first place is not one of a play-off, whose mark
    /// it needs.
    unsafe fn crowns(&self, league: League) -> bool {
        let [up, play_off, ..] = self.bands(league);
        self.play.last_tables().first() == Some(&self.k) && (up > 0 || play_off == 0) && !(0..self.play.stage_count()).filter_map(|k| self.play.stage(k)).any(|s| s.for_the_title())
    }

    /// The rounds of the competition's own table whose matches count in this one too, from 1 (`rounds_from_main`).
    pub(crate) fn window(&self) -> Option<(i64, i64)> {
        match self.value("rounds_from_main").arr() {
            [first, last] => Some((first.int()?, last.int()?)),
            _ => None,
        }
    }

    /// Whether it is a table without matches of its own: a stretch of the season, the sum of the tables before it, or a group
    /// only shown.
    pub(crate) fn no_matches(&self) -> bool {
        self.window().is_some() || self.sums() || self.shown_only()
    }

    /// When the stage is made (`season::phases`).
    pub(crate) fn phase(&self) -> Option<i64> {
        phases(&self.play.file, &self.play.season).get(self.item as usize).copied().flatten()
    }

    /// How many go up from a stage that decides the title (`places.direct`): of a final 1, the champion, or 2, both; of a table
    /// its first ones.
    pub(crate) fn goes_up(&self) -> u32 {
        self.value("places").get("direct").int().unwrap_or(0).clamp(0, if self.knockout() { 2 } else { 127 }) as u32
    }

    /// The pots of a knockout whose ties are drawn: a club of the first one, at home first, against one of the second, or
    /// the clubs of the only one among themselves.
    fn tie_pots(&self) -> &[Json] {
        if self.knockout() { self.value("pots").arr() } else { &[] }
    }

    fn sides(&self) -> &Json {
        let sides = self.value("sides");
        // the groups of one item have a list each
        if matches!(sides.arr().first(), Some(Json::Arr(_))) { sides.arr().get(self.group as usize).unwrap_or(&NONE) } else { sides }
    }

    /// The round table, a league's or a cup's; a parallel table without rounds of its own has the days of the season's.
    pub(crate) fn rounds(&self) -> Result<Vec<u8>, String> {
        let own = rounds::table(&self.play.file, self.in_file as i32, &self.play.season, !self.knockout())?;
        own.or_else(|| self.is_group().then(|| self.play.rounds(true)).flatten()).ok_or_else(|| "no rounds".to_string())
    }

    /// The rounds as they are played once the stage is made: the one of the ties has as many as there were pairs.
    pub(crate) unsafe fn rounds_of(&self, league: League) -> Result<Vec<u8>, String> {
        let mut table = self.rounds()?;
        if let Some(stage) = stage_object(league, self.k).filter(|_| self.is_ties()) {
            rounds::fit_ties(&mut table, Cup(stage).team_count().max(0) as u32 as usize);
        }
        Ok(table)
    }

    /// The clubs it is made with: the ones the file lists, with another in each place that has none or a club twice
    /// (`fill`).
    unsafe fn clubs(&self, league: League) -> Vec<u32> {
        let mut clubs = self.listed(league, true).unwrap_or_else(|why| {
            self.play.log(&format!("stage {}: {}", self.in_file, why));
            Vec::new()
        });
        if clubs.len() > 1 && central_guard::broken("twice", self.play.id) == Some(self.k as i64) {
            clubs[1] = clubs[0];
        }
        self.fill(league, &mut clubs, &[]);
        if !self.value("thirds").is_null() {
            let from = |k: usize| self.thirds(league).get(k as usize).and_then(|c| self.groups_of(league, core::slice::from_ref(c))).map_or('?', |g| (b'A' + g[0] as u8) as char);
            self.play.log(&format!("stage {}: the best thirds by the table: {}", self.in_file, (0..self.thirds(league).len()).map(from).collect::<String>()));
        }
        if let Some(by) = Campaign::read(self.value("cross")).filter(|_| self.knockout()) {
            let mut seeded: Vec<(u8, u32)> = self.seeds(league, &clubs, &by).into_iter().zip(clubs).collect();
            seeded.sort_by_key(|c| c.0); // level ones as the sides list them
            clubs = pairs::crossed(seeded.len()).into_iter().map(|k| seeded[k].1).collect();
        }
        if self.value("first_home").str() == Some("drawn") { // (in every round: `make_knockout`)
            clubs.chunks_exact_mut(2).filter(|_| exe::utils_random(2) != 0).for_each(|pair| pair.swap(0, 1));
        }
        clubs
    }

    /// The clubs, in the order the file lists them; with `mend`, a place nobody has is another's (`fill`).
    unsafe fn listed(&self, league: League, mend: bool) -> Result<Vec<u32>, String> {
        let sides = self.sides();
        if self.shown_only() {
            let groups = self.shown(league).map_or(Vec::new(), |table| central_pairs::groups(table));
            return groups.into_iter().nth(self.group as usize).ok_or_else(|| "no table with such a group before it".to_string());
        }
        if !self.tie_pots().is_empty() {
            return self.drawn_ties(league, mend);
        }
        if sides.has("division") {
            // (a section with no row in this database is nobody's: the group has the next clubs of the division, not all of them)
            let section = sides.get("section");
            if !section.is_null() && central::row_of_ref(section).is_none() {
                return Ok(central_league::next_table(self.size()));
            }
            return Ok(central_turnover::clubs_of(sides).into_iter().map(|c| c.addr()).collect());
        }
        if sides.is_null() && self.window().is_some() {
            return Ok(ranked(league));
        }
        if sides.is_null() && self.is_group() {
            return Ok(central_league::next_table(self.size()));
        }
        if sides.has("drawn") {
            return self.drawn(league, sides.get("drawn").arr(), mend);
        }
        match sides.get("one_of").arr() {
            [] => self.named(league, sides.arr(), mend),
            lists => {
                let list = self.play.list_drawn.get_or_init(|| exe::utils_random(lists.len() as i32) as u32);
                self.named(league, lists.get(*list as usize).unwrap_or(&NONE).arr(), mend)
            }
        }
    }

    /// The clubs `sides` names: a text, a source of entrants (`{"from": ...}`, as a cup's) for the clubs of a division that
    /// is not played, `{"drawn": [...]}` for some of them in the order of a draw, or `{"first_of": [...], "without": [...]}` for the
    /// first of some that has no place yet: not in the stage by another side, nor one of `without`.
    unsafe fn named(&self, league: League, sides: &[Json], mend: bool) -> Result<Vec<u32>, String> {
        let repeated = self.value("repeated").str() == Some("next");
        let mut out: Vec<u32> = Vec::new();
        let mut names: Vec<&str> = Vec::new(); // the side of each place, empty for the ones of a source
        let mut kept: Vec<(u32, &Json)> = Vec::new();
        for side in sides {
            names.resize(out.len(), "");
            if side.has("first_of") {
                kept.push((out.len() as u32, side));
                names.push(side.get("first_of").arr().last().and_then(Json::str).unwrap_or(""));
                out.push(0);
                continue;
            }
            if side.has("from") {
                let mut all = side.clone();
                all.remove("count");
                // (of a competition of one country as its file says: the clubs of a suspended one play at home)
                let (list, notes) = central_world::found(self.play, &object([("identity", self.play.value("identity").clone()), ("entrants", Json::Arr(vec![all]))]), |_| false);
                notes.iter().for_each(|why| self.play.log(why));
                let new: Vec<u32> = list.iter().map(|e| club_at(e.club as i32).addr()).filter(|c| !out.contains(c)).collect();
                let count = side.get("count").int().map(|n| n.clamp(0, 127) as u32);
                out.extend(new.iter().take(count.unwrap_or(u32::MAX) as usize));
                if let Some(count) = count.filter(|_| mend) {
                    out.resize(out.len() + (count.saturating_sub(new.len() as u32) as usize), 0);
                }
                continue;
            }
            if side.has("drawn") {
                let mut clubs = self.named(league, side.get("drawn").arr(), mend)?;
                exe::comp_util_shuffle_pointer_array(clubs.as_mut_ptr() as u32, clubs.len() as u32);
                out.extend(clubs);
                continue;
            }
            let name = side.str().unwrap_or("");
            let list = self.list_of(league, name, mend);
            let club = list.and_then(|(list, nth)| list.get(nth as usize..)?.iter().find(|c| **c != 0 && !(repeated && out.contains(c))).copied());
            names.push(name);
            out.push(club.or(mend.then_some(0)).ok_or_else(|| format!("no club for \"{}\"", name))?);
        }
        for (at, side) in kept {
            let of = |names: &Json| names.arr().iter().filter_map(|n| self.list_of(league, n.str()?, mend).and_then(|(list, nth)| list.get(nth as usize).copied())).filter(|c| *c != 0).collect::<Vec<u32>>();
            let without = of(side.get("without"));
            let first = of(side.get("first_of")).into_iter().find(|c| !out.contains(c) && !without.contains(c));
            out[at as usize] = first.or(mend.then_some(0)).ok_or_else(|| "nobody without a place for one of its sides".to_string())?;
        }
        if mend {
            self.fill(league, &mut out, &names);
        }
        Ok(out)
    }

    /// What compares the clubs of the groups its sides take the best of (`best_by`: "points", "average"; empty for the whole record).
    fn best_by(&self) -> &str {
        self.value("best_by").str().unwrap_or("")
    }

    /// The clubs a side counts in and its place among them (`place`); nobody when a test breaks the stage.
    unsafe fn list_of(&self, league: League, name: &str, mend: bool) -> Option<(Vec<u32>, u32)> {
        let found = match Side::read(name)? {
            Side { list: List::Thirds, nth, .. } => Some((self.thirds(league), nth - 1)),
            _ => place(league, name, self.best_by()).map(|(mut list, nth)| {
                // a second team that may not go up has nothing to play a promotion knockout for
                let to_go_up = self.knockout() && !matches!(self.value("decides").str(), Some("relegation" | "title"));
                // (its own table is this play's: nothing of the game is asked for it). The lists of the tables a season starts in, the league's
                // own and the groups beside it: Venezuela's second group named its places by the stage, and a barred team played on (29/12/2026)
                let barred = |p: &Play, list: &List| p.value("table.b_teams").str() == Some("barred") && match list {
                    List::Table | List::Group(_) | List::Best(..) => true,
                    List::Stage(k) | List::StageGroup(k, _) => (0..p.stage_count()).filter_map(|at| p.stage(at)).any(|s| s.in_file as usize == *k && s.is_group()),
                    _ => false,
                };
                let bars = match Side::read(name).filter(|_| to_go_up) {
                    Some(Side { of: None, list, .. }) => barred(self.play, &list),
                    Some(Side { of: Some(id), list, .. }) => league_of(id).and_then(|of| Play::at(of.addr())).is_some_and(|p| barred(&p, &list)),
                    None => false,
                };
                if bars {
                    list.retain(|club| *club == 0 || !central_b_teams::is_second(Club(*club)));
                }
                (list, nth as usize)
            }),
        };
        (found.filter(|_| !mend || central_guard::broken("stage", self.play.id) != Some(self.k as i64))).map(|x| (x.0, x.1 as u32))
    }

    /// The groups (from 0) some clubs were in; `None` when one of them was in none.
    unsafe fn groups_of(&self, league: League, clubs: &[u32]) -> Option<Vec<u32>> {
        let groups = tables(league);
        clubs.iter().map(|club| groups.iter().position(|t| table_row_of_club(t.table(), t.club_count(), *club).is_some()).map(|x| x as u32)).collect()
    }

    /// The best thirds in the places the file's table gives them for the groups they come from (`thirds`), or by their results when it has
    /// no row for these (a database with fewer teams).
    unsafe fn thirds(&self, league: League) -> Vec<u32> {
        let rows = self.value("thirds");
        let mut best = best_placed(league, 2..3, self.best_by());
        best.truncate(rows.arr().first().and_then(Json::str).map_or(0, str::len));
        let order = self.groups_of(league, &best).and_then(|groups| sides::by_the_table(rows, &groups.iter().map(|x| *x as usize).collect::<Vec<_>>()));
        order.map_or(best.clone(), |order| order.into_iter().map(|k| best[k]).collect())
    }

    /// Puts another club in each place that has none (0) or a club an earlier one has: the next one of the list its side
    /// counts in (`names`), then of the table, then the best of the country; a place nobody can take goes out. So does, in a league,
    /// one for a club from outside (`{"from": ...}`) when there is none left: the ones of the league have nothing to play for there.
    unsafe fn fill(&self, league: League, clubs: &mut Vec<u32>, names: &[&str]) {
        let title = central_mend::title(self.play);
        let mut into_empty: Vec<u32> = Vec::new();
        let outside = |name: &str| name.is_empty() && league.comp_type() == comp_type::LEAGUE;
        let mut places = clubs.iter().map(|c| *c as usize).collect::<Vec<_>>();
        let mended = mend::places(&mut places, |k| Some(names.get(k).copied().unwrap_or("")).filter(|name| !outside(name)).map_or_else(Vec::new, |name| self.next_ones(league, name)).into_iter().map(|x| x as usize).collect::<Vec<_>>());
        *clubs = places.iter().map(|c| *c as u32).collect();
        for (k, was, came) in mended {
            let (who, club) = (central_mend::names(&[came as u32]), central_mend::names(&[was as u32]));
            match (was, came) {
                (_, 0) => self.play.log(&format!("stage {}: nobody for the place {}", self.in_file as i32, k + 1)),
                (0, _) => into_empty.push(came as u32),
                _ => central_mend::tell(self.play, format!("{} (stage {}) had {} twice; {} came in", title, self.in_file as i32, club, who),
                    format!("{} (fase {}) tinha {} duas vezes; entrou {}", title, self.in_file as i32, club, who)),
            }
        }
        if !into_empty.is_empty() {
            let (who, k) = (central_mend::names(&into_empty), self.in_file as i32);
            let (en, pt) = match into_empty.len() {
                1 => (format!("{title} (stage {k}) had a place without a club; {who} came in"), format!("{title} (fase {k}) tinha uma vaga sem clube; entrou {who}")),
                n => (format!("{title} (stage {k}) had {n} places without a club; came in: {who}"), format!("{title} (fase {k}) tinha {n} vagas sem clube; entraram: {who}")),
            };
            central_mend::tell(self.play, en, pt);
        }
        clubs.retain(|c| *c != 0);
    }

    /// Who may take the place of a side, in order: the ones with a place in a stage made beside this one come last.
    unsafe fn next_ones(&self, league: League, name: &str) -> Vec<u32> {
        let nations = of_nations(&self.play.file);
        if nations && self.phase() == Some(0) {
            return Vec::new(); // every team that may enter has (one the file leaves out may not): the groups are smaller
        }
        let mut out: Vec<u32> = Vec::new();
        let side = Side::read(name);
        if let Some((list, nth)) = self.list_of(league, name, true) {
            // (from the last one up when the list ends before the place: the 18th of a table of 15 is its last one)
            let nth = nth.min(list.len() as u32);
            out.extend(&list[nth as usize..]);
            if nth == (list.len() as u32) { out.extend(list.iter().rev()) } else { out.extend(&list[..nth as usize]) }
        }
        let of = match side.and_then(|s| s.of) { Some(id) => league_of(id), None => Some(league) };
        let mut has_a_fate: Vec<u32> = Vec::new(); // the ones that go up, or down, already: the best of the country are not to bring them back
        if let Some(of) = of.filter(|l| l.comp_type() == comp_type::LEAGUE) {
            has_a_fate = tables(of).iter().flat_map(|t| (0..t.club_count().max(0) as u32).map(|k| t.table() + k * league_table_row::SIZE).filter(|r| matches!(read_u8(r + league_table_row::STATUS), 0 | 3 | 5 | 0xfc)).map(|r| read_u32(r)).collect::<Vec<_>>()).collect();
            let mut rest = by_table(of, self.best_by());
            rest.retain(|c| !has_a_fate.contains(c));
            if side.is_some_and(|s| matches!(s.list, List::Band(2 | 3) | List::StageBand(_, 2 | 3))) {
                rest.reverse(); // the ones who may go down
            }
            out.extend(rest);
        }
        // (not one of a league above it, which plays there)
        let (record, own) = (league.competition().addr(), if self.play.by_state() { club::RESERVE_DIVISION } else { club::DIVISION });
        let (_, levels) = central_turnover::ladder_of(record, self.play);
        let above = &levels[..levels.iter().position(|l| l.has(record)).unwrap_or(0)];
        out.extend(central_mend::best_of(self.play).into_iter().filter(|c| central_continental::free(self.play, *c) && !has_a_fate.contains(c) && !above.iter().any(|l| l.has(read_usize(c + own)))));
        let beside = self.named_beside(league);
        if nations {
            // a team is in one of them, and one with a place in another competition already, as the winner of a group, plays for none
            out.retain(|c| !beside.contains(c) && !central_teams::has_a_place(league.addr(), self.play, *c));
        } else if !self.knockout() {
            out.retain(|c| !beside.contains(c)); // the two halves of a table that splits: with too few clubs the second is smaller
        }
        out.sort_by_key(|c| beside.contains(c)); // (as they are, the ones with a place already last)
        out
    }

    /// The clubs of one of the groups drawn from the same list, which is drawn once for all of them: a list shuffled and
    /// dealt group after group, or a list of pots, each shuffled and dealt one club a group.
    unsafe fn drawn(&self, league: League, pots: &[Json], mend: bool) -> Result<Vec<u32>, String> {
        let one_list = pots.iter().all(|p| p.arr().is_empty());
        let same = |s: &Stage| s.sides().get("drawn").arr() == pots;
        let groups: Vec<u32> = (0..self.play.stage_count()).filter(|k| self.play.stage(*k).is_some_and(|s| same(&s))).collect();
        let group = groups.iter().position(|k| *k == self.k).unwrap_or(0);
        let mut drawn = self.play.pots_drawn.borrow_mut();
        if group == 0 {
            drawn.clear();
            let legends = opt_legends::alone().then(|| pots.iter().flat_map(Json::arr).cloned().collect::<Vec<Json>>());
            *drawn = if let Some(all) = legends { opt_legends::in_pots(self.named(league, &all, mend)?, groups.len() as u32) } else { self.shuffled(league, if one_list { vec![pots] } else { pots.iter().map(Json::arr).collect() }, mend)? };
            // the clubs of a group, or of a tie, in one list
            let each = if self.knockout() { 2 } else { (drawn[0].len() / groups.len().max(1)).max(1) };
            self.keep_apart(self.sides(), &mut drawn, |place| if one_list { place / (each as u32) } else { place });
        }
        if !one_list {
            return Ok(drawn.iter().filter_map(|pot| pot.get(group)).copied().collect());
        }
        let all = drawn.first().map_or(&[][..], |list| &list[..]);
        let size = all.len() / groups.len().max(1);
        Ok(all.iter().skip(size * group).take(size).copied().collect())
    }

    /// The clubs of some lists, each shuffled.
    unsafe fn shuffled(&self, league: League, pots: Vec<&[Json]>, mend: bool) -> Result<Vec<Vec<u32>>, String> {
        pots.into_iter().map(|pot| {
            let mut clubs = self.named(league, pot, mend)?;
            exe::comp_util_shuffle_pointer_array(clubs.as_mut_ptr() as u32, clubs.len() as u32);
            Ok(clubs)
        }).collect()
    }

    /// The clubs of the pots two by two, as they are drawn.
    unsafe fn drawn_ties(&self, league: League, mend: bool) -> Result<Vec<u32>, String> {
        let mut drawn = self.shuffled(league, self.tie_pots().iter().map(Json::arr).collect(), mend)?;
        let two = drawn.len() == 2;
        if drawn.len() > 2 || two && drawn[0].len() != drawn[1].len() || !two && drawn[0].len() % 2 != 0 {
            return Err(format!("pots of {:?} clubs", drawn.iter().map(Vec::len).collect::<Vec<_>>()));
        }
        let said = object(["apart", "halves", "most"].map(|member| (member, self.value(member).clone())));
        self.keep_apart(&said, &mut drawn, |place| if two { place } else { place / 2 });
        Ok(if two { drawn[0].iter().zip(&drawn[1]).flat_map(|(a, b)| [*a, *b]).collect() } else { drawn.concat() })
    }

    /// The clubs that `said` keeps apart (`apart`, `halves`, `most`) change places with others of their pot until no two are together
    /// (`cm0102_central::pairs::separate`): `together` is the group, or the tie, of a place of a pot.
    unsafe fn keep_apart(&self, said: &Json, pots: &mut [Vec<u32>], together: impl Fn(u32) -> u32) {
        if ["apart", "halves"].iter().all(|member| said.get(member).arr().is_empty()) {
            return;
        }
        let row = |club: &u32| ((club - read_usize(G_CLUB_TABLE)) / club::SIZE) as usize;
        let mut rows: Vec<Vec<usize>> = pots.iter().map(|pot| pot.iter().map(row).collect()).collect();
        let left = pairs::separate(&mut rows, said, &|k| together(k as u32) as usize, &Career, &|k| last_group(self.play, club_at(k as i32).addr()));
        if left > 0 {
            self.play.log(&format!("stage {}: the clubs could not all be kept apart ({})", self.in_file, left));
        }
        pots.iter_mut().flatten().zip(rows.iter().flatten()).for_each(|(club, k)| *club = club_at(*k as i32).addr());
    }

    /// Every side it names, in all of its lists.
    fn words(&self) -> Vec<&str> {
        let lists = [self.sides().arr(), self.sides().get("drawn").arr(), self.sides().get("one_of").arr(), self.tie_pots()];
        lists.into_iter().flatten().flat_map(sides::names).collect()
    }

    /// The club on every one of its sides, which wins a stage that is skipped then (`skip_if_same_winner`).
    unsafe fn same_winner(&self, league: League) -> Option<u32> {
        let skips = self.value("skip_if_same_winner").bool() == Some(true);
        let clubs = Some(()).filter(|_| skips).and_then(|_| self.listed(league, false).ok())?;
        clubs.first().copied().filter(|club| clubs.iter().all(|c| c == club))
    }

    /// The clubs with a place in the stages made together with it (the two semi-finals, the groups drawn from the same
    /// pots): the ones already made and the ones the sides name. When a cup with groups begins, everyone who entered it: the first
    /// group is its own table, and some wait for a later stage.
    unsafe fn named_beside(&self, league: League) -> Vec<u32> {
        let mut out: Vec<u32> = if self.phase() == Some(0) && self.play.group_cup() { central_groups::book(league) } else { Vec::new() };
        for s in (0..self.play.stage_count()).filter_map(|k| self.play.stage(k)).filter(|s| s.phase() == self.phase() && s.window().is_none() && !s.shown_only()) {
            match stage_object(league, s.k).filter(|_| s.k != self.k).map(League) {
                Some(made) => out.extend(clubs_in(made)),
                None => out.extend(s.named_by(league)),
            }
        }
        out
    }

    /// The clubs its sides name, by what is decided so far.
    unsafe fn named_by(&self, league: League) -> Vec<u32> {
        self.words().into_iter().filter_map(|name| self.list_of(league, name, true).and_then(|(list, nth)| list.get(nth as usize).copied())).collect()
    }

    /// Whether it still waits for another competition, one its clubs come from whose places are not known yet.
    unsafe fn waits(&self, league: League) -> bool {
        self.words().into_iter().filter_map(|name| known(name)).any(|(other, known)| !known && central_watch::waits(league, Some(other)))
    }

    /// The other competitions its clubs come from, each with the table they are counted in.
    unsafe fn others(&self) -> Vec<(League, League)> {
        let mut out: Vec<(League, League)> = Vec::new();
        for name in self.words() {
            let Some((league, table)) = source(name) else { continue };
            if !out.iter().any(|(_, t)| t.addr() == table.addr()) {
                out.push((league, table));
            }
        }
        out
    }

    /// The same for the clubs of the stages before it too: one of the league above goes on from a round of a play-off to the next.
    unsafe fn sources(&self) -> Vec<(League, League)> {
        let mut out = self.others();
        for (of, table) in (0..self.k).filter_map(|k| self.play.stage(k)).flat_map(|s| s.others()).collect::<Vec<_>>() {
            if !out.iter().any(|(_, t)| t.addr() == table.addr()) {
                out.push((of, table));
            }
        }
        out
    }

    /// What a club that loses here loses: what the stage decides or, of a knockout played a stage a round, what the stage its
    /// winners go on to does, unless the losers go on too.
    fn at_stake(&self) -> Option<String> {
        if !self.value("decides").is_null() || !self.knockout() {
            return self.value("decides").str().map(str::to_string);
        }
        let places = |s: &Stage| s.words().into_iter().filter_map(Side::read).filter(|side| side.of.is_none() && side.list == List::Stage(self.in_file as usize)).map(|side| side.nth).max();
        let next: Vec<(u32, Stage)> = (self.k + 1..self.play.stage_count()).filter_map(|k| self.play.stage(k)).filter_map(|s| Some((places(&s)?, s))).map(|x| (x.0 as u32, x.1)).collect();
        if next.iter().any(|(nth, _)| *nth > self.winners()) { None } else { next.first()?.1.at_stake() }
    }

    /// Makes the stage with these clubs and puts it in its place.
    pub(crate) unsafe fn make(&self, league: League, clubs: &[u32]) -> Result<(), String> {
        if clubs.len() < 2 {
            return Err(format!("{} clubs", clubs.len()));
        }
        if central_guard::broken("unmade", self.play.id) == Some(self.k as i64) {
            return Err("a test's break".to_string());
        }
        let stage = if self.knockout() { self.make_knockout(league, clubs)? } else { self.make_table(league, clubs)? };
        if stage == 0 {
            return Err("no memory".to_string());
        }
        write_usize(league.stages() + 4 * self.k, stage);
        league.set_current_stage(self.k);
        central_continental::arrived(league, self.play, clubs, ["coefficient", "prize_on_entry", "label"].map(|member| self.value(member)));
        // (a cup made as the game's own with groups tells it itself: `central_groups::make_groups`)
        let of_a_cup = league.comp_type() != comp_type::LEAGUE && !self.play.group_cup() && !of_nations(&self.play.file);
        if of_a_cup && !self.knockout() && !self.no_matches() && !self.shown_only() {
            exe::league_send_group_draw_news(stage); // to each manager his group, the opponents and the first day
        }
        if !self.is_group() && !self.sums() && !self.shown_only() {
            central_teams::begin(league.addr(), clubs); // some may come from another competition
        }
        if [self.value("wipe_bookings"), self.value("rounds").at("0.wipe_bookings")].iter().any(|said| said.bool() == Some(true)) {
            central_discipline::wipe(league, (!of_nations(&self.play.file)).then_some(clubs));
        }
        if self.sums() {
            self.give_marks(league, League(stage), self.bands(league), false);
            central_points::relegate_early(league, self.play);
        }
        if self.shown_only() {
            self.show(league);
        }
        Ok(())
    }

    /// How many win a knockout: one, or one of each tie of a last round of several.
    fn winners(&self) -> u32 {
        let table = self.rounds().unwrap_or_default();
        let word = |round: &[u8], at: u32| u16::from_le_bytes([round[at as usize], round[(at + 1) as usize]]);
        let last = table.chunks_exact(CUP_RECORD).rfind(|r| word(r, cup_round::ROUND_CODE) as i64 != rounds::THIRD_PLACE);
        last.map_or(1, |r| word(r, cup_round::TIES).max(1) as u32)
    }

    /// The table of the one stage where all of these sides count their places: a stretch of the season, a group.
    unsafe fn table_of(&self, league: League, names: &[&str]) -> Option<League> {
        let stage = |name: &str| match Side::read(name)? { Side { of: None, list: List::Stage(k), .. } => Some(k), _ => None };
        let k = stage(names.first()?).filter(|k| names.iter().all(|name| stage(name) == Some(*k)))?;
        stage_object(league, self.play.season.place(k as i32)? as u32).map(League).filter(|t| t.comp_type() == comp_type::LEAGUE)
    }

    /// The sides whose points it goes by: the two of the season the file says (`between`), or its own.
    fn compared(&self) -> Vec<&str> {
        let between: Vec<&str> = self.value("within_points").get("between").arr().iter().filter_map(Json::str).collect();
        if between.is_empty() { self.words() } else { between }
    }

    /// The points of a club in the table its sides count their places in, when it is one alone, or in the one the turnover reads.
    unsafe fn points(&self, league: League, club: u32) -> Option<i32> {
        let table = self.table_of(league, &self.compared());
        let row = table.and_then(|t| table_row_of_club(t.table(), t.club_count(), club)).or_else(|| row_of_club(league, self, club).map(|r| r.1))?;
        Some(read_i16(row + league_table_row::POINTS) as i32)
    }

    /// Why its two clubs, or the two of the season the file says (`between`), do not play it: they are more points apart than it
    /// takes (`within_points`; 0: only clubs level on points do), or the tie-breaks tell them apart (`level`). `None` for a stage that is
    /// played.
    unsafe fn too_far_apart(&self, league: League, clubs: &[u32]) -> Option<String> {
        let (said, level) = (self.value("within_points"), self.value("level").str());
        let most = level.map(|_| 0).or(said.int()).or(said.get("points").int())?;
        let two = match said.get("between").arr() {
            [] => clubs.to_vec(),
            sides => self.named(league, sides, false).unwrap_or_default(),
        };
        let points: Vec<i32> = two.iter().filter_map(|c| self.points(league, *c)).collect();
        let [a, b] = points[..] else {
            self.play.log(&format!("stage {}: \"within_points\" is between two clubs of the season, and here are {}", self.in_file, points.len()));
            return None;
        };
        let apart = (a - b).abs();
        if apart as i64 > most {
            return Some(format!("{} are {} points apart, and {} at the most play it", central_mend::names(&two), apart, most));
        }
        // (in the table of their points: that one, or one of the season's that has both)
        let has = |t: &League| two.iter().all(|c| table_row_of_club(t.table(), t.club_count(), *c).is_some());
        let table = self.table_of(league, &self.compared()).or_else(|| settled(league).into_iter().chain(tables(league)).find(has))?;
        let of = central_order::level(self.play, table, level?);
        let place = |club: u32| of.iter().find(|l| l.0 == club).map(|l| l.2);
        (place(two[0]) != place(two[1])).then(|| format!("{} are level on points, and the tie-breaks tell them apart", central_mend::names(&two)))
    }

    /// A stage that is not played is decided by the table: a table of its clubs without matches, over when it is made,
    /// in the order of the one they come from, or of the season's (the ones of a league above first: they keep their place).
    /// The leader wins what a knockout is for, the bands of a table have as many as they would, and what counts on the stage
    /// reads it as if it had been played. `mended`: it should have been played. False without any club, or when it is there
    /// already.
    pub(crate) unsafe fn decide_by_table(&self, league: League, clubs: &[u32], why: &str, mended: bool) -> bool {
        if clubs.is_empty() || stage_object(league, self.k).is_some() || league.stages() == 0 {
            return false;
        }
        let own = [self.table_of(league, &self.words()).into_iter().chain(settled(league)).flat_map(|t| ranked(t)).collect(), by_table(league, self.best_by())].concat();
        let of_others = |c: u32| self.sources().iter().find(|(_, t)| t.comp_type() == comp_type::LEAGUE && table_row_of_club(t.table(), t.club_count(), c).is_some()).map(|(of, _)| *of);
        let mut order: Vec<((u32, u32), u32)> = clubs.iter().enumerate().map(|(k, c)| (match (own.iter().position(|o| o == c), of_others(*c)) {
            (Some(at), _) => (1, at),
            (None, Some(of)) if is_above(of, league) => (0, k),
            _ => (2, k),
        }, *c)).map(|x| ((x.0.0 as u32, x.0.1 as u32), x.1)).collect();
        order.sort();
        let list: Vec<u32> = order.iter().map(|o| o.1).collect();
        let bands = if self.knockout() { let up = self.winners().min(list.len().saturating_sub(1).max(1) as u32); [up as u8, 0, 0, 0] } else { self.bands(league) };
        let object = exe::crt_operator_new(LEAGUE_OBJECT_SIZE as u32);
        if object == 0 {
            return false;
        }
        let tiebreaks = STORED_ORDER as u32;
        let construct: LeagueStageCtorFn = core::mem::transmute(FN_LEAGUE_STAGE_LEAGUE_STAGE as usize);
        let stage = construct(object, league.addr(), list.len() as u32, list.as_ptr() as u32, 0, league.competition().addr(), 0, 0, 0, 0, self.of_comp(league, "rules.match_category", || league.match_category() as i64, 8) as u32,
            (&tiebreaks) as *const u32 as u32, bands.as_ptr() as u32, league.year() as u16 as u32, self.k as u32, self.label(), 0, self.club_sides(), 0, 0, 0, 0, 2);
        if stage == 0 {
            return false;
        }
        let rows = |k: u32| League(stage).table() + k * league_table_row::SIZE;
        for (k, club) in list.iter().enumerate() { // as they come: without matches the game's sort had them by their ids
            write_usize(rows(k as u32), *club);
            write_u8(rows(k as u32) + league_table_row::POSITION, k as u8);
            write_u8(rows(k as u32) + league_table_row::PLAYED, 1); // and it would again
        }
        League(stage).set_complete(1);
        write_usize(league.stages() + 4 * self.k, stage);
        league.set_current_stage(self.k);
        if !self.play.group_cup() && league.comp_type() == comp_type::LEAGUE && !self.is_ties() { // (the honours of a cup read the first of it alone)
            self.give_marks(league, League(stage), bands, self.knockout());
        }
        let (title, first) = (central_mend::title(self.play), central_mend::names(&list[..1]));
        self.play.log(&format!("stage {} is not held: {}: {} first by the table", self.in_file, why, first));
        if !mended {
            return true;
        }
        central_mend::tell(self.play, format!("{} (stage {}) could not be played; the table decides it, with {} first", title, self.in_file, first),
            format!("{} (fase {}) não pôde ser jogada; a tabela decide, com {} em primeiro", title, self.in_file, first));
        true
    }

    /// Whether it only sums the tables of the season before it (`"carry": "sum"`): it has no matches of its own.
    fn sums(&self) -> bool {
        self.value("carry").str() == Some("sum")
    }

    /// The marks of a table that is over when it is made: its bands, from the top and from the bottom, each one told; of a
    /// knockout decided by the table (`decided`), the title, and for the others what it leaves them with (`leave_fate`). The ones
    /// of a table made with the season are told to nobody: it has not begun, and at the start of a career the game does not have
    /// the league yet.
    unsafe fn give_marks(&self, league: League, stage: League, bands: [u8; 4], decided: bool) {
        let champion = self.for_the_title() || !decided && self.crowns(league);
        let told = self.phase() != Some(0) && comp_object(read_u32(league.competition().addr())) == league.addr();
        let [up, play_up, play_down, down] = bands.map(|n| n as u32);
        let announce: unsafe extern "thiscall" fn(u32, u32, u32, u32, u32, u32) -> u32 = core::mem::transmute((read_usize(read_usize(stage.addr()) + comp_vtable::ANNOUNCE_TEAM_STATUS)) as usize);
        let clubs = ranked(stage);
        for (k, club) in clubs.iter().enumerate() {
            let (above, below) = (k, clubs.len() - 1 - k);
            let status = match () {
                _ if above == 0 && champion => table_status::CHAMPIONS,
                _ if above < (up as usize) => 0,
                _ if above < ((up + play_up) as usize) => 1,
                _ if below < (down as usize) => 3,
                _ if below < ((down + play_down) as usize) => 2,
                _ => 0xfe,
            };
            write_u8(stage.table() + ((k * (league_table_row::SIZE as usize)) as u32) + league_table_row::STATUS, status);
            if !told {
                continue;
            }
            if decided && status != table_status::CHAMPIONS {
                self.leave_fate(league, *club, status);
            } else if status != 0xfe {
                announce(stage.addr(), *club, status as u32, self.k as u32, 0, 0);
            }
            set_club_progress(league.addr(), *club, self.k as u32, k as u32 + 1, k as u32 + 1, k as u32 + 1);
        }
    }

    /// Whether the clubs come two by two as they meet, the first one at home first: drawn by the hub (`pots`, `apart`, `halves`), the best
    /// against the worst (`cross`), or as the player's file lists them, when it does not ask for a draw (`first_round`). Some
    /// stages of the original that are drawn have a list too: one the player leaves as it is there is played as there.
    fn ties_made(&self) -> bool {
        let sides = self.sides();
        let listed = !sides.arr().is_empty() || sides.has("one_of");
        let draws = matches!(self.value("first_round").str(), Some("draw" | "draw_day"));
        let at = format!("stages.{}", self.item);
        let as_it_was = || !central_store::of_the_player(self.play.id) || central::original(self.play.id).is_some_and(|was| was.at(&at) == self.play.file.at(&at) && was.at(&at).get("sides") == self.value("sides"));
        let drawn = !self.tie_pots().is_empty() || ["apart", "halves"].iter().any(|m| !sides.get(m).arr().is_empty()) || !self.value("cross").is_null();
        drawn || listed && !draws && !as_it_was()
    }

    /// What a knockout without a match leaves a club with, the winner (0) or not (0xfe): the records of its people and its mark in the
    /// table the turnover reads, as if it had been played, and the news of that mark, in the club's own league: it goes up, it goes
    /// down, or it stays, when the table had put it in the relegation play-off. Who only has a place in another stage, or is where it
    /// was, is told nothing.
    unsafe fn leave_fate(&self, league: League, club: u32, status: u8) {
        let mark = || row_of_club(league, self, club).map(|(of, row)| (of, read_u8(row + league_table_row::STATUS)));
        let before = mark().map(|m| m.1);
        let mut scope = 0xffu32;
        let division = update_staff_records_for_status(league.addr(), club, status as u32, self.k as u32, (&mut scope) as *mut u32 as u32, 0, 0);
        let tell = |of: League, news: u8, scope: u32| send_status_news(of, Club(club), news as u32, 0xff, division as i32, scope);
        match (before, mark().filter(|_| division != u32::MAX)) {
            (was, Some((of, now @ (table_status::PROMOTED | table_status::RELEGATED)))) if was != Some(now) => { tell(of, now, scope); }
            (Some(table_status::RELEGATION_PLAYOFF), Some((of, 0xfe))) if status == table_status::PROMOTED => { tell(of, STAYS, 0); } // (to its manager alone)
            _ => {}
        }
    }

    unsafe fn make_knockout(&self, league: League, clubs: &[u32]) -> Result<u32, String> {
        let mut table = self.rounds()?;
        if self.is_ties() {
            rounds::fit_ties(&mut table, clubs.len());
        } else {
            rounds::fit(&mut table, clubs.len(), &[]).map_err(|most| format!("{} clubs, its rounds hold {}", clubs.len(), most))?;
        }
        let made = self.ties_made();
        if made {
            table[(cup_round::TIE_RULES + 1) as usize] |= (tie_rules::FIXED_BRACKET >> 8) as u8; // or the game draws them again
        }
        let seeds: Vec<u8> = match Campaign::read(self.value("seeds")) {
            Some(by) => self.seeds(league, clubs, &by),
            None => self.value("seeds").arr().iter().filter_map(|s| s.int().map(|n| n as u8)).collect(),
        };
        if !seeds.is_empty() && seeds.len() != clubs.len() {
            return Err(format!("{} seeds for {} clubs", seeds.len(), clubs.len()));
        }
        let object = exe::crt_operator_new(CUP_OBJECT_SIZE as u32);
        if object == 0 {
            return Ok(0);
        }
        #[allow(clippy::type_complexity)]
        let construct: unsafe extern "thiscall" fn(u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32, u32) -> u32 =
            core::mem::transmute(FN_CUP_STAGE_CUP_STAGE as usize);
        let yes = |member: &str| (self.value(member).bool() == Some(true)) as u32;
        // (without the tree, the ties made are the same and a coin says who is at home first in each, in every round)
        let tree = if self.value("first_home").str() == Some("every_round") { 0 } else { yes("tree") | made as u32 };
        let stage = construct(object, league.addr(), clubs.len() as u32, clubs.as_ptr() as u32, (table.len() / CUP_RECORD) as u32, league.competition().addr(), table.as_ptr() as u32,
            league.year() as u16 as u32, self.k as u32, self.club_sides(), self.label(), self.number("importance", 0x14), tree, yes("by_order"),
            self.fund(league), if seeds.is_empty() { 0 } else { seeds.as_ptr() as u32 });
        match self.value("first_round").str() {
            _ if self.phase() == Some(0) => {} // made with the season: drawn on its day as the cup's own (a career that begins can hold no match yet)
            Some("draw") => { exe::cup_draw_round(stage, 0); }
            Some("draw_day") => {} // the game draws it on the day of the round
            _ => { exe::cup_set_up_round(stage, 0); }
        }
        Ok(stage)
    }

    /// The seeds of the season so far, the best the lowest: the clubs of the league above, in the order of its table, and then
    /// the others by the place in the last table each played in (or in the one of the competition it comes from), or by the
    /// `campaign`: the points of the whole competition, but for the stages it leaves out, then the goal difference and the goals; or all of
    /// them by the "ranking".
    unsafe fn seeds(&self, league: League, clubs: &[u32], by: &Campaign) -> Vec<u8> {
        if let Campaign::Ranking = by {
            return central_ranking::seeds(self.play, clubs);
        }
        let others: Vec<(League, League)> = self.sources().into_iter().filter(|(_, t)| t.comp_type() == comp_type::LEAGUE).collect();
        let above: Vec<u32> = others.iter().filter(|(of, _)| is_above(*of, league)).flat_map(|(_, t)| ranked(*t)).filter(|c| clubs.contains(c)).collect();
        let first = |club: &u32| above.iter().position(|c| c == club);
        if let Campaign::PlacesPoints = by {
            let tables = made_tables(league);
            let place = |club: &u32| tables.iter().rev().find_map(|t| ranked(*t).iter().position(|c| c == club)).unwrap_or(u32::MAX as usize);
            let marks: Vec<_> = clubs.iter().map(|c| (core::cmp::Reverse(place(c)), self.record(league, *c, &[-1]))).collect();
            return marks.iter().enumerate().map(|(k, m)| 1 + marks.iter().enumerate().filter(|(j, other)| *other > m || *other == m && *j < k).count() as u8).collect();
        }
        let Campaign::Points(without) = by else {
            let tables: Vec<League> = made_tables(league).into_iter().rev().chain(others.iter().map(|(_, t)| *t)).collect();
            let place = |club: &u32| tables.iter().find_map(|t| ranked(*t).iter().position(|c| c == club)).map(|k| above.len() + k);
            return clubs.iter().map(|c| first(c).or_else(|| place(c)).map_or(127, |k| (k + 1).min(127) as u8)).collect();
        };
        let records: Vec<[i32; 3]> = clubs.iter().map(|c| first(c).map_or_else(|| self.record(league, *c, without), |k| [i32::MAX, -(k as i32), 0])).collect();
        if !without.is_empty() {
            let of = |k: usize| format!("{} {}", central_mend::names(&clubs[k as usize..(k + 1) as usize]), if first(&clubs[k as usize]).is_some() { "of the league above".to_string() } else { records[k as usize][0].to_string() });
            self.play.log(&format!("stage {}: the campaign without {:?}: {}", self.in_file, without, (0..clubs.len()).map(of).collect::<Vec<_>>().join(", ")));
        }
        records.iter().enumerate().map(|(k, r)| 1 + records.iter().enumerate().filter(|(j, other)| *other > r || *other == r && *j < k).count() as u8).collect()
    }

    /// The points, the goal difference and the goals of a club in the season so far: its tables, back to the one that
    /// brings the ones before it (`carry`), and its matches in the knockouts (90 minutes; the points of the league's rules). `without`: the
    /// numbers of the stages that do not count, -1 the competition's own.
    unsafe fn record(&self, league: League, club: u32, without: &[i64]) -> [i32; 3] {
        let mut sum = [0; 3];
        let (win, draw) = (self.of_comp(league, "rules.points_win", || league.win_points() as i64, 3) as i32, self.of_comp(league, "rules.points_draw", || league.draw_points() as i64, 1) as i32);
        let mut add = |points: i32, scored: i32, taken: i32| [points, scored - taken, scored].iter().zip(&mut sum).for_each(|(n, all)| *all += n);
        let made = (0..self.k).rev().filter_map(|k| Some((self.play.stage(k)?, stage_object(league, k)?)));
        let mut before = true; // whether the tables before still count
        let counts = |(stage, _): &(Option<Stage>, u32)| !without.contains(&stage.as_ref().map_or(-1, |s| s.in_file as i64));
        for (stage, object) in made.map(|(s, o)| (Some(s), o)).chain([(None, league.addr())]).filter(counts) {
            if League(object).comp_type() != comp_type::LEAGUE {
                let cup = Cup(object);
                for (r, k) in (0..cup.round_count() as i32).flat_map(|r| (0..read_i16(round_record(cup, r) + cup_round::TIES) as i32).map(move |k| (r, k))) {
                    let tie = round_tie(cup, r, k);
                    let teams = [cup_tie::HOME_TEAM, cup_tie::AWAY_TEAM].map(|at| read_i16(tie + at));
                    let Some(side) = teams.iter().position(|t| *t >= 0 && read_usize(team_entry(cup, *t as i32)) == club) else { continue };
                    let side = if turned(cup, r, teams) { 1 - side } else { side };
                    // the goals are by who hosts: the other side in the second match, and in a third one of a series by points
                    let by_points = read_u16(round_record(cup, r) + cup_round::TWO_LEG_TIE_RULES) & 0x2000 != 0;
                    for (n, block) in cup_fixture_fields::TIE_RESULT_BLOCKS.iter().enumerate() {
                        let at = if n == 1 || n == 2 && by_points { 1 - side } else { side };
                        let [own, other] = [at, 1 - at].map(|s| read_i8(tie + block + (s as u32)) as i32);
                        if own >= 0 {
                            add(if own > other { win } else if own == other { draw } else { 0 }, own, other);
                        }
                    }
                }
                continue;
            }
            if !before || stage.as_ref().is_some_and(|s| s.window().is_some() || s.shown_only()) {
                continue;
            }
            if let Some(row) = table_row_of_club(League(object).table(), League(object).club_count(), club) {
                let word = |at: u32| read_i16(row + at) as i32;
                add(word(league_table_row::POINTS), word(league_table_row::GOALS_FOR), word(league_table_row::GOALS_AGAINST));
                before = stage.is_none_or(|s| s.value("carry").is_null());
            }
        }
        sum
    }

    unsafe fn make_table(&self, league: League, clubs: &[u32]) -> Result<u32, String> {
        let (window, no_matches) = (self.window(), self.no_matches());
        let table = if no_matches { Vec::new() } else { self.rounds()? };
        let own = league.addr();
        let asked = self.number("legs", if no_matches { 1 } else { self.of_comp(league, "rules.legs", || league.legs() as i64, 2) });
        // the game reads the date of a round without asking how many there are: a round robin less when they are too few
        // ponytail: the days of a stage are its file's; the generator makes the league's own table alone (`central_mend::rounds`)
        let dates = table.len() / LEAGUE_RECORD;
        let each = central_pairs::games(self.play, self.k as i32, clubs.len() as u32)?; // of clubs that do not all meet
        let legs = if no_matches { asked } else { legs_held(dates as i64, asked as i64, clubs.len() as i64, each).max(0) as u32 };
        if legs < asked {
            if legs == 0 {
                return Err(format!("{} rounds in its calendar for {} clubs", dates, clubs.len()));
            }
            let title = central_mend::title(self.play);
            central_mend::tell(self.play, format!("{} (stage {}) has {} rounds for {} clubs: {} round robins, not {}", title, self.in_file, dates, clubs.len(), legs, asked),
                format!("{} (fase {}) tem {} rodadas para {} clubes: {} turnos, não {}", title, self.in_file, dates, clubs.len(), legs, asked));
        }
        let of_cup = league.comp_type() != comp_type::LEAGUE;
        let ours = central_order::codes(self.play, self.k as i32); // a list longer than the game's table
        let tiebreaks = match self.value("tiebreaks") {
            _ if ours.is_some() => ours.unwrap_or_default(),
            Json::Null if !of_cup => read_u32(own + league::TIEBREAKS),
            Json::Null if self.play.value("rules.tiebreaks").is_null() => 0x30201, // goal difference, goals, wins
            Json::Null => RULES.iter().find(|r| r.path == "rules.tiebreaks").and_then(|r| (r.raw)(self.play.value(r.path))).ok_or("its \"tiebreaks\"")?,
            v => RULES.iter().find(|r| r.path == "rules.tiebreaks").and_then(|r| (r.raw)(v)).ok_or("its \"tiebreaks\"")?,
        };
        let places = central_league::that_fit(self.bands(league), clubs.len());
        let shown = if self.shown_only() { self.shown(league).map(|t| t.games_per_club() as i64) } else { None };
        // one that sums the tables before it is over once the clubs have played what the one with the fewest has: a group of
        // another size plays another number, and the game would wait for the rest
        let summed = if self.sums() { let before = made_tables(league); clubs.iter().map(|c| before.iter().filter_map(|t| table_row_of_club(t.table(), t.club_count(), *c)).map(|r| read_u8(r + league_table_row::PLAYED) as i64).sum()).min() } else { None };
        let games = window.map(|(first, last)| last - first + 1).or(each).or(shown).or(summed).unwrap_or(-1);
        // the groups a season splits into: only the one whose leader is the champion marks it (the relegation group does not)
        let mut bits = self.of_comp(league, "rules.bits", || league.league_flags() as i64, 40) as i16;
        if self.settles() && !self.is_group() {
            bits = bits & !league_flags::CHAMPION_STATUS | self.crowns(league) as i16;
        } else if self.for_the_title() {
            bits |= league_flags::CHAMPION_STATUS;
            if self.goes_up() > 0 {
                bits = bits & !0xc | 2; // its first places go up: they do not only qualify, as the ones of the season's table may
            }
        }
        if shown.is_some() {
            bits &= !league_flags::CHAMPION_STATUS;
        }
        let object = exe::crt_operator_new(LEAGUE_OBJECT_SIZE as u32);
        if object == 0 {
            return Ok(0);
        }
        let construct: LeagueStageCtorFn = core::mem::transmute(FN_LEAGUE_STAGE_LEAGUE_STAGE as usize);
        let stage = construct(object, own, clubs.len() as u32, clubs.as_ptr() as u32, legs, league.competition().addr(),
            if table.is_empty() { 0 } else { table.as_ptr() as u32 }, dates as u32, self.number("points_win", self.of_comp(league, "rules.points_win", || league.win_points() as i64, 3)),
            self.number("points_draw", self.of_comp(league, "rules.points_draw", || league.draw_points() as i64, 1)), self.number("match_category", self.of_comp(league, "rules.match_category", || league.match_category() as i64, 8)), (&tiebreaks) as *const u32 as u32, places.as_ptr() as u32,
            league.year() as u16 as u32, self.k as u32, self.label(), self.number("importance", league.importance()), self.club_sides(), self.number("match_rules", 0),
            self.number("bits", bits as u16), self.number("games_per_club", games) as i32, self.fund(league), self.number("prize_mode", if self.value("place_prizes").arr().is_empty() { 2 } else { 3 }));
        if stage != 0 {
            if self.is_group() {
                central_league::bar_b_teams(League(stage), self.play);
            }
            if self.value("winner").get("or_next").bool() == Some(true) {
                let won = of_band(league, 1); // the stretches before: their winners have a place already
                won.iter().for_each(|club| self.out_of(League(stage), *club));
            }
            self.carry(league, League(stage));
            if self.is_group() {
                central_points::begin_season(League(stage), self.play);
            } else {
                central_points::begin_stage(League(stage), self.play, self.value("deductions"), self.value("starting_points"), clubs, &made_tables(league));
            }
        }
        Ok(stage)
    }

    /// A club that cannot win the stretch: the best of the others does.
    unsafe fn out_of(&self, table: League, club: u32) {
        if let Some(row) = table_row_of_club(table.table(), table.club_count(), club) {
            write_u8(row + league_table_row::STATUS, 0xfe);
        }
    }

    /// What the clubs bring to a new table from the last one they played in (`carry`): "all" of it, or "half" of the points
    /// (rounded up; "half_down") and the rest. The count of the matches starts again, as in the original. Or the "sum" of
    /// every table before it, matches and all.
    unsafe fn carry(&self, league: League, stage: League) {
        let Some(how) = self.value("carry").str() else { return };
        let before = made_tables(league);
        if self.sums() {
            let rows: Vec<u32> = (0..stage.club_count().max(0) as u32).map(|k| stage.table() + k * league_table_row::SIZE).collect();
            for to in &rows {
                before.iter().filter_map(|t| table_row_of_club(t.table(), t.club_count(), read_usize(*to))).for_each(|from| add_record(from, *to));
            }
            exe::league_sort_table(stage, 0u32);
            return;
        }
        for k in 0..stage.club_count().max(0) as u32 {
            let to = stage.table() + k * league_table_row::SIZE;
            let Some(from) = before.iter().rev().find_map(|t| table_row_of_club(t.table(), t.club_count(), read_usize(to))) else { continue };
            carry_first_phase_record(from, to);
            if how.starts_with("half") {
                let half = |at: u32| (read_i16(from + at) + (how == "half") as i16) / 2;
                let (points, home) = (half(league_table_row::POINTS), half(league_table_row::HOME_POINTS));
                write_i16(to + league_table_row::POINTS, points);
                write_i16(to + league_table_row::HOME_POINTS, home);
                write_i16(to + league_table_row::AWAY_POINTS, points - home);
            }
        }
        exe::league_sort_table(stage, 0u32);
    }

    /// The prize fund: an amount, or `{"share": n}` for so much a place of the competition's own table.
    unsafe fn fund(&self, league: League) -> u32 {
        match self.value("prize_fund") {
            fund if fund.has("share") => exe::league_calc_prize_fund(league, fund.get("share").int().unwrap_or(0) as i32) as u32,
            fund => fund.int().unwrap_or(0) as u32,
        }
    }
}

/// The rules of the match that decides a tie of clubs with so many points, when extra time is only for the ones that have the same: it
/// has the shoot-out after it. Of two others the one with more goes through a draw: at home (0x800) or away.
fn rules_by_points(rules: u16, home: i32, away: i32) -> u16 {
    rules & !0x1823 | match home.cmp(&away) {
        core::cmp::Ordering::Equal => 2 | (rules & 0x20).max(1),
        core::cmp::Ordering::Greater => 0x800,
        core::cmp::Ordering::Less => 0x1000,
    }
}

/// The extra time of the match that decides a tie, in a competition the hub plays from the player's file; `said`: the rules of its
/// round. A single match whose draw sends the better placed through (0x800) has it first when the round says so (0x2), as in two legs;
/// the game's code drops it. With `"extra_time": "if_level"` it goes by the points of the clubs (`rules_by_points`).
pub(crate) unsafe fn extra_time(cup: Cup, game: Fixture, said: u16) {
    let record = League(cup.addr()).competition().addr();
    if !central::of_the_players_file(record) {
        return;
    }
    let rules = game.tie_rules();
    let by_points = Some(cup.stage_index()).filter(|k| *k != stage_index::MAIN).and_then(|k| {
        let league = Some(comp_object(read_u32(record))).filter(|o| *o != 0).map(League)?;
        let play = Play::at(league.addr())?;
        let stage = play.stage(k as u32).filter(|s| s.value("extra_time").str() == Some("if_level"))?;
        Some(rules_by_points(rules, stage.points(league, game.home_club().addr())?, stage.points(league, game.away_club().addr())?))
    });
    game.set_tie_rules(by_points.unwrap_or(if said & 0x802 == 0x802 { rules | 2 } else { rules }));
}

/// Whether the first match of a tie of two was at the ground of its second club: put off past the other one, it gives its place up
/// (0x522c70), and the tie keeps the goals by who hosts in the order they are played.
unsafe fn turned(cup: Cup, r: i32, teams: [i16; 2]) -> bool {
    let round = CupRound(round_record(cup, r));
    if round.legs() != 2 || teams.contains(&-1) {
        return false;
    }
    let clubs = teams.map(|t| read_usize(team_entry(cup, t as i32)));
    let (row, stage, year) = (read_i32(League(cup.addr()).competition().addr()), cup.stage_index(), cup.year());
    let mut first: Option<([u16; 2], u32)> = None; // the day and the host
    central_watch::each_match(&mut |f| {
        let sides = [f.home_club().addr(), f.away_club().addr()];
        let of_tie = f.comp_id() == row && f.stage_index() == stage && f.season_year() as i16 == year && f.round_number() == round.round_number();
        let day = [f.year(), f.day()];
        if of_tie && (sides == clubs || sides == [clubs[1], clubs[0]]) && first.is_none_or(|(d, _)| day < d) {
            first = Some((day, sides[0]));
        }
    });
    first.is_some_and(|(_, host)| host == clubs[1])
}

/// Adds the results of a row to another's: in all, at home and away, fourteen bytes each (the matches played, won, drawn and
/// lost from the fifth on, then the goals for, the goals against and the points).
unsafe fn add_record(from: u32, to: u32) {
    for block in [0, 14, 28].map(|k| league_table_row::TOTALS + k) {
        for at in block + 4..block + 8 {
            write_u8(to + at, read_u8(to + at).wrapping_add(read_u8(from + at)));
        }
        for at in [8, 10, 12].map(|k| block + k) {
            write_i16(to + at, read_i16(to + at).wrapping_add(read_i16(from + at)));
        }
    }
}

/// The table of a season that ends in others gives nothing by itself (`Play::last_tables`): no champion, unless the
/// season has two, nobody down and, unless its first places qualify for them, nobody up.
pub(crate) unsafe fn leave_to_last_tables(league: League, play: &Play) {
    if play.last_tables().is_empty() {
        return;
    }
    if !play.two_titles() {
        league.set_league_flags(league.league_flags() & !league_flags::CHAMPION_STATUS);
    }
    if !play.only_qualifies() {
        league.set_promoted_count(0);
        league.set_promotion_playoff_count(0);
    }
    league.set_relegation_playoff_count(0);
    league.set_relegated_count(0);
}

/// The rows of a table in its order, which a screen may have left as the one of the matches at home, or away. A cup has none: its
/// object keeps other things there.
pub(crate) unsafe fn rows(table: League) -> Vec<u32> {
    if table.comp_type() != comp_type::LEAGUE || table.table() == 0 {
        return Vec::new();
    }
    if table.table_column() != 0 {
        table.set_table_column(0);
        exe::league_sort_table(table, 0u32);
    }
    (0..table.club_count().max(0) as u32).map(|k| table.table() + k * league_table_row::SIZE).collect()
}

/// The clubs of a table in its order.
pub(crate) unsafe fn ranked(table: League) -> Vec<u32> {
    rows(table).into_iter().map(|row| read_usize(row)).collect()
}

/// Every table of a competition back in its order, before its day: the game closes a season, and writes its champion and its
/// history, by the rows as a screen left them (DEFEITOS_DO_ORIGINAL 0x491380).
pub(crate) unsafe fn back_in_order(league: League) {
    let stages = (0..(league.current_stage() as i32 + 1).max(0) as u32).filter_map(|k| stage_object(league, k)).map(League);
    for table in stages.chain([league]) {
        rows(table);
    }
}

pub(crate) unsafe fn stage_object(league: League, k: u32) -> Option<u32> {
    (k as i32 <= league.current_stage() as i32).then(|| read_usize(league.stages() + 4 * k)).filter(|s| *s != 0)
}

/// Whether a stage is a knockout: as the file says, or, in a season that goes on from another version's save in a shape the file does not
/// have (`central_foreign`), as it was made.
pub(crate) unsafe fn is_knockout(league: League, play: &Play, k: u32) -> bool {
    play.stage(k).map_or_else(|| stage_object(league, k).is_some_and(|s| League(s).comp_type() != comp_type::LEAGUE), |s| s.knockout())
}

/// The stage that decides the title of such a season, whose stages the file knows nothing of: the last one with a final, or the last
/// table that crowns a champion. In a league the final has no name of its own, or the one of a half of the season: another cup may be
/// played after it. A season that goes on with the stages it has may lack them all: the last tables made together stand for it, by the
/// first of them, or the last knockout, in a competition whose own table has no matches; the tables too in a league whose file has the
/// title, or its places, from later ones.
unsafe fn title_of_before(league: League, play: &Play) -> Option<u32> {
    let count = play.stage_count(); // (0 too when the file has only the matches between level clubs, which give no title)
    if (0..count).any(|k| play.stage(k).is_some()) {
        return None;
    }
    let is_table = |s: &u32| League(*s).comp_type() == comp_type::LEAGUE;
    let (made, is_league) = ((0..count).rev().filter_map(|k| stage_object(league, k)).collect::<Vec<u32>>(), league.comp_type() == comp_type::LEAGUE);
    let nameless = |s: &u32| [0, 1076, 1077].contains(&Cup(*s).stage_label()); // (or the play-offs of the Apertura or of the Clausura)
    let has_final = |cup: Cup| (0..cup.round_count() as i32).any(|r| [round_name::FINAL, round_name::GRAND_FINAL].contains(&read_i16(round_record(cup, r) + cup_round::ROUND_CODE)));
    let decides = |s: &u32| match is_table(s) {
        true => League(*s).league_flags() & league_flags::CHAMPION_STATUS != 0,
        false => (!is_league || play.group_cup() || nameless(s)) && has_final(Cup(*s)),
    };
    if let Some(stage) = made.iter().find(|s| decides(s)) {
        return Some(*stage);
    }
    let had_matches = |table: League| rows(table).iter().any(|r| read_u8(r + league_table_row::PLAYED) != 0);
    let own = is_league && had_matches(league);
    // (one of a single round only shows the results of others; the ones made together have no club in common)
    let (mut first, mut clubs) = (None, Vec::new());
    for table in made.iter().take_while(|s| is_table(s)).filter(|s| League(**s).round_count() > 1 && had_matches(League(**s))) {
        let its = ranked(League(*table));
        if its.iter().any(|c| clubs.contains(c)) {
            break;
        }
        clubs.extend(its);
        first = Some(*table);
    }
    if first.is_some() {
        let later = |s: &Json| s.get("type").str() != Some("knockout") && matches!(s.get("decides").str(), Some("title" | "places"));
        return first.filter(|_| !own || play.file.at("stages").arr().iter().any(later));
    }
    let knockouts = || made.iter().filter(|s| !is_table(s));
    knockouts().find(|s| nameless(s)).or_else(|| knockouts().next()).copied().filter(|_| !own)
}

/// The clubs of a table or of a knockout, everyone who began it.
unsafe fn clubs_in(object: League) -> Vec<u32> {
    if object.comp_type() == comp_type::LEAGUE {
        return ranked(object);
    }
    let cup = Cup(object.addr());
    (0..cup.team_count().max(0) as u32).map(|k| read_usize(cup.team_table() + 6 * k + cup_team_entry::CLUB)).collect()
}

/// The clubs still in a competition once some of its stages are made: the ones of a stage that is not over (the ones beaten in it too),
/// the ones a stage to come names, and the ones that wait for one, which were in none.
pub(crate) unsafe fn still_in(league: League, play: &Play) -> Vec<u32> {
    let stages: Vec<Stage> = (0..play.stage_count()).filter_map(|k| play.stage(k)).filter(|s| !s.no_matches()).collect();
    let made: Vec<League> = core::iter::once(league).chain(stages.iter().filter_map(|s| stage_object(league, s.k)).map(League)).collect();
    let mut out: Vec<u32> = made.iter().filter(|o| !is_over(**o)).flat_map(|o| clubs_in(*o)).collect();
    out.extend(stages.iter().filter(|s| stage_object(league, s.k).is_none()).flat_map(|s| s.named_by(league)));
    let been: Vec<u32> = made.iter().flat_map(|o| clubs_in(*o)).collect();
    out.extend(central_groups::book(league).into_iter().filter(|c| !been.contains(c)));
    out
}

/// Whether the matches between level clubs of a season that has them (`Season::ties`) are made.
pub(crate) unsafe fn ties_made(league: League, play: &Play) -> bool {
    (0..play.stage_count()).find(|k| play.stage(*k).is_some_and(|s| s.is_ties())).is_some_and(|k| stage_object(league, k).is_some())
}

/// The clubs of a stage in its order: a table's, or a knockout's winners and then the losers of its last round, each in
/// the order they came in.
pub(crate) unsafe fn of_stage(stage: u32) -> Vec<u32> {
    if League(stage).comp_type() == comp_type::LEAGUE {
        return ranked(League(stage));
    }
    let cup = Cup(stage);
    let entries = || (0..cup.team_count().max(0) as u32).map(|k| cup.team_table() + 6 * k);
    [1, 2].into_iter().flat_map(|status| entries().filter(move |e| read_u8(e + cup_team_entry::STATUS) == status)).map(|e| read_usize(e + cup_team_entry::CLUB)).collect()
}

/// Whether a stage of a competition of the hub's is a table without matches of its own: a stretch of the season, the sum of the tables
/// before it, a group only shown, or a knockout the table decided. The screen of a table of up to eight clubs has the list of its matches
/// under it, between the dates of its rounds, and these have none.
pub(crate) unsafe fn without_matches(comp: u32, stage: u32) -> bool {
    let k = League(stage).stage_index() as i8;
    k >= 0 && central::class_of(League(comp).competition().addr()).is_some()
        && Play::at(comp).is_some_and(|play| play.stage(k as u32).is_some_and(|s| s.knockout() || s.no_matches()))
}

/// The number of the stage whose matches are a group's that is only shown (`display_only`), the season's own table being −1; `None` for a
/// table that is not one.
pub(crate) unsafe fn inside_of(comp: u32, stage: u32) -> Option<i32> {
    let k = u32::try_from(League(stage).stage_index() as i8).ok()?;
    Play::at(comp)?.stage(k).filter(|s| s.shown_only()).map(|s| s.inside())
}

/// Whether `of` is the league above another; a cup has none.
unsafe fn is_above(of: League, league: League) -> bool {
    let above = league.upper_division_id();
    league.comp_type() == comp_type::LEAGUE && above >= 0 && read_u32(of.competition().addr()) == above as u32
}

/// The object of a competition of the career by its id in the hub.
unsafe fn league_of(id: &str) -> Option<League> {
    central::row_of(id).map(|row| comp_object(row)).filter(|o| *o != 0).map(League)
}

/// The object of the competition of a row, 0 when this career does not hold it.
pub(crate) unsafe fn comp_object(row: u32) -> u32 {
    let table = read_usize(G_COMP_OBJECT_TABLE);
    if table == 0 { 0 } else { read_usize(table + 4 * row as u32) }
}

/// The other competition a side comes from and the table that has its place; `None` for the competition's own.
unsafe fn source(name: &str) -> Option<(League, League)> {
    let side = Side::read(name)?;
    let league = league_of(side.of?)?;
    let table = match side.list {
        List::Stage(k) | List::StageBand(k, _) | List::StageGroup(k, _) => League(stage_numbered(league, k as u32)?),
        _ => league,
    };
    Some((league, table))
}

/// The other competition a side comes from and whether its place is known there: its own table is over, and so is the
/// stage the side names, or the tables that settle the places of the season (Argentina's sum of two halves, which is made
/// after the second one) or the best of a cup's groups, which come after the knockout it begins with, and no level clubs have still
/// to play for a place of it. A stage that is not to come is not waited for.
pub(crate) unsafe fn known(name: &str) -> Option<(League, bool)> {
    let side = Side::read(name)?;
    let league = league_of(side.of?)?;
    let over = |k: u32| k as i32 >= league.stage_count() as i32 || stage_object(league, k).is_some_and(|s| is_over(League(s)));
    let settling = || match side.list {
        List::Stage(k) | List::StageBand(k, _) | List::StageGroup(k, _) => place_of_stage(league, k as u32).into_iter().collect(),
        List::Best(..) | List::Band(_) if league.comp_type() != comp_type::LEAGUE => Play::at(league.addr()).map_or(Vec::new(), |play| play.last_groups()),
        _ => Play::at(league.addr()).map_or(Vec::new(), |play| (0..play.stage_count()).filter(|k| play.stage(*k).is_some_and(|s| s.settles())).collect()),
    };
    let level = || Play::at(league.addr()).is_some_and(|play| central_ties::undecided(&play));
    // (who goes down by the averages, and who plays for staying, is said a little after the last match)
    let by_the_averages = || matches!(side.list, List::Band(2 | 3) | List::StageBand(_, 2 | 3)) && Play::at(league.addr()).is_some_and(|play| central_points::undecided(&play));
    Some((league, league.active() == 0 || is_over(league) && settling().into_iter().all(over) && !level() && !by_the_averages()))
}

/// The clubs a side counts in, in their order, and the place in them (from 0).
unsafe fn place(own: League, name: &str, by: &str) -> Option<(Vec<u32>, u32)> {
    let side = Side::read(name)?;
    let league = side.of.map_or(Some(own), |id| league_of(id))?;
    let of_another = league.addr() != own.addr();
    let list = match side.list {
        List::Table if league.comp_type() != comp_type::LEAGUE => of_stage(league.addr()), // the knockout a cup begins with
        List::Table if of_another => final_order(league),
        List::Table => ranked(league),
        List::Stage(k) => of_stage(stage_numbered(league, k as u32)?),
        List::StageBand(k, band) => of_band(League(stage_numbered(league, k as u32)?), band),
        List::Best(first, last) => best_placed(league, ((first - 1) as u32)..(last as u32), by),
        List::Band(band) if of_another => tables(league).into_iter().chain(settled(league)).flat_map(|table| of_band(table, band)).collect(),
        List::Band(band) => of_band(league, band),
        List::Group(g) => central_pairs::groups(league).into_iter().nth(g - 1)?,
        List::StageGroup(k, g) => central_pairs::groups(League(stage_numbered(league, k as u32)?)).into_iter().nth(g - 1)?,
        List::Entrant => central_groups::book(league),
        List::Thirds => return None, // (of a stage's own table: `Stage::thirds`)
    };
    Some((list, (side.nth - 1) as u32))
}

/// The club in a place of another competition, or of the last edition of the one of `id` itself (its object `own`, 0 while it is
/// made), for a source of entrants (`places`). Of its own only a cup with groups has tables to look at.
pub(crate) unsafe fn club_in(id: &str, own: u32, name: &str) -> Option<u32> {
    let of = Side::read(name)?.of;
    if of.is_none() && (own == 0 || League(own).comp_type() != comp_type::LEAGUE) {
        return None;
    }
    if let Some((other, _)) = known(name).filter(|(_, known)| !known) {
        central::announce(format!("central: {}: {} is not over yet: its places are as they stand", id, central::hub_id_of(read_u32(other.competition().addr())).unwrap_or(name)));
    }
    club_at_place(own, name)
}

/// The same for a competition whose places are asked when it is over; `own` is the one of a side without a name.
pub(crate) unsafe fn club_at_place(own: u32, name: &str) -> Option<u32> {
    let (list, nth) = place(League(own), name, "")?;
    list.get(nth as usize).copied().filter(|club| *club != 0)
}

/// The clubs of a league as its season ended: the tables whose places are the season's one after the other (a
/// championship and a relegation group), then the clubs of its own table that are in none.
unsafe fn final_order(league: League) -> Vec<u32> {
    if league.comp_type() != comp_type::LEAGUE {
        return of_stage(league.addr());
    }
    let mut out: Vec<u32> = settled(league).into_iter().flat_map(|t| ranked(t)).collect();
    out.extend(ranked(league).into_iter().filter(|c| !out.contains(c)).collect::<Vec<_>>());
    out
}

/// The clubs of a league by its tables: the season's own in order, or of parallel ones the best placed first.
unsafe fn by_table(league: League, by: &str) -> Vec<u32> {
    match &tables(league)[..] {
        [one] => ranked(*one),
        several => {
            let most = several.iter().map(|t| t.club_count().max(0) as u32).max().unwrap_or(0);
            (0..most).flat_map(|at| best_placed(league, at..at + 1, by)).collect()
        }
    }
}

/// The clubs of a season that ended, the best first: the ones of the stage that decides the title (the last one of a cup),
/// or of its tables.
pub(crate) unsafe fn best(league: League) -> Vec<u32> {
    let title = Play::at(league.addr()).and_then(|play| {
        let cup = play.group_cup() || league.comp_type() != comp_type::LEAGUE;
        let decides = |k: &u32| play.stage(*k).is_some_and(|s| !s.shown_only() && (cup || s.value("decides").str() == Some("title")));
        let title = (0..play.stage_count()).rev().find(decides);
        title.and_then(|k| stage_object(league, k)).or_else(|| title_of_before(league, &play))
    });
    title.map(|s| of_stage(s)).filter(|c| !c.is_empty()).unwrap_or_else(|| final_order(league))
}

/// The clubs of a knockout by how far they went: the winners of the last round and its losers, the ones out in the round
/// before, and so on (a club comes again for each round it played).
unsafe fn by_round(stage: u32) -> Vec<u32> {
    let (cup, mut out) = (Cup(stage), of_stage(stage));
    let teams = cup.team_count() as i32;
    for round in (0..if cup.tie_tables() == 0 || cup.round_table() == 0 { 0 } else { cup.round_count() as i32 }).rev() {
        for tie in (0..read_i16(round_record(cup, round) + cup_round::TIES) as i32).map(|k| round_tie(cup, round, k)) {
            let sides = [cup_tie::HOME_TEAM, cup_tie::AWAY_TEAM].map(|side| read_i16(tie + side) as i32);
            out.extend(sides.into_iter().filter(|t| (0..teams).contains(t)).map(|t| read_usize(team_entry(cup, t))));
        }
    }
    out.extend((0..teams).map(|t| read_usize(team_entry(cup, t))));
    out
}

/// The places of a season that ended, every club by how far it went: the stages from the last one back, the tables whose
/// places are the season's, the season's own (of a cup, the knockout it begins with). The ones who played for staying come after all
/// the others.
pub(crate) unsafe fn final_places(league: League) -> Vec<u32> {
    let of_league = league.comp_type() == comp_type::LEAGUE;
    let Some(play) = Play::at(league.addr()) else {
        // ponytail: of a cup with stages that the game's own code plays, its first knockout alone
        return if of_league { ranked(league) } else { by_round(league.addr()) };
    };
    let later: Vec<(Stage, League)> = play.by_how_far().into_iter().filter_map(|s| stage_object(league, s.k).map(|o| (s, League(o)))).collect();
    let (mut out, mut stays): (Vec<u32>, Vec<u32>) = Default::default();
    for phase in later.iter().map(|(s, _)| s.phase()).collect::<std::collections::BTreeSet<_>>().into_iter().rev() {
        for (staying, to) in [(false, &mut out), (true, &mut stays)] {
            let of = |table: bool| later.iter().filter(move |(s, o)| s.phase() == phase && (o.comp_type() == comp_type::LEAGUE) == table && (s.value("decides").str() == Some("relegation")) == staying);
            of(false).for_each(|(_, o)| to.extend(by_round(o.addr())));
            let tables: Vec<Vec<u32>> = of(true).map(|(_, o)| ranked(*o)).collect();
            let most = tables.iter().map(Vec::len).max().unwrap_or(0);
            to.extend((0..most).flat_map(|at| tables.iter().filter_map(move |t| t.get(at).copied())));
        }
    }
    out.extend(settled(league).into_iter().flat_map(|t| ranked(t)));
    out.extend(if of_league { by_table(league, "") } else { by_round(league.addr()) });
    let own: Vec<u32> = tables(league).into_iter().flat_map(|t| ranked(t)).collect();
    let mut places: Vec<u32> = Vec::new();
    // (a club of another league, in a play-off, has no place in this one)
    for club in out.into_iter().filter(|c| !stays.contains(c)).chain(stays.iter().copied()).filter(|c| *c != 0 && (!of_league || play.group_cup() || own.contains(c))) {
        if !places.contains(&club) {
            places.push(club);
        }
    }
    places
}

/// Who goes up and who goes down from a cup with groups that is a level of a ladder. Up: the winners of the stages that
/// decide the promotion and the first ones of the final, or of the last table, that gives places (`places.direct`). Down: the last ones of its tables
/// (`places.relegated`) and the losers of the ties for staying.
pub(crate) unsafe fn moves(cup: League) -> (Vec<u32>, Vec<u32>) {
    let (mut up, mut down): (Vec<u32>, Vec<u32>) = Default::default();
    let Some(play) = Play::at(cup.addr()) else { return (up, down) };
    for (stage, object) in (0..play.stage_count()).filter_map(|k| Some((play.stage(k)?, League(stage_object(cup, k)?)))) {
        let (decides, clubs) = (stage.value("decides").str(), of_stage(object.addr()));
        if stage.for_the_title() {
            up.extend(clubs.iter().take(stage.goes_up() as usize));
        }
        if object.comp_type() == comp_type::LEAGUE {
            if decides == Some("promotion") {
                up.extend([of_band(object, 0), of_band(object, table_status::CHAMPIONS)].concat());
            }
            down.extend(of_band(object, 3));
            continue;
        }
        let cup = Cup(object.addr());
        let won = (0..cup.team_count() as i32).filter(|t| read_u8(team_entry(cup, *t) + cup_team_entry::STATUS) == 1).count();
        match decides {
            Some("promotion") => up.extend(&clubs[..won]),
            Some("relegation") => down.extend(&clubs[won..]),
            _ => {}
        }
    }
    down.extend(of_band(cup, 3));
    (up, down)
}

/// The clubs of a table with a mark, that of a band (in the groups of a cup the first one says that the club goes on, with two marks
/// of its own); of a knockout, the winners of its last round (`champion`).
unsafe fn of_band(table: League, status: u8) -> Vec<u32> {
    if table.comp_type() != comp_type::LEAGUE {
        let cup = Cup(table.addr());
        let won = |e: &u32| status == table_status::CHAMPIONS && read_u8(e + cup_team_entry::STATUS) == 1;
        return (0..cup.team_count().max(0) as u32).map(|k| cup.team_table() + 6 * k).filter(won).map(|e| read_usize(e + cup_team_entry::CLUB)).collect();
    }
    let marked = |s: u8| s == status || status == table_status::PROMOTED && matches!(s, table_status::QUALIFIED | table_status::QUALIFIED_7);
    rows(table).into_iter().filter(|r| marked(read_u8(r + league_table_row::STATUS))).map(|r| read_usize(r)).collect()
}

/// The points and the goals for and against of the club of a row of one of the tables: of all its matches, or of the ones
/// `against` the first so many of its table (`best_against`), so that a group of more clubs gives nothing more; a table with
/// "head_to_head" among its tie-breaks keeps them.
unsafe fn record_of(tables: &[League], row: u32, against: Option<i64>) -> [i32; 3] {
    let of = |record: u32, fields: [u32; 3]| fields.map(|at| read_i16(record + at) as i32);
    let entries = read_usize(row + league_table_row::H2H_ENTRIES);
    let table = tables.iter().map(|t| rows(*t)).find(|rows| rows.contains(&row));
    let Some((first, table)) = against.filter(|_| entries != 0).zip(table) else {
        return of(row, [league_table_row::POINTS, league_table_row::GOALS_FOR, league_table_row::GOALS_AGAINST]);
    };
    let rivals: Vec<u32> = table.iter().take(first.max(0) as u32 as usize).filter(|r| **r != row).map(|r| read_usize(*r)).collect();
    let met = (1..table.len()).map(|k| entries + ((14 * (k - 1)) as u32)).filter(|e| rivals.contains(&read_usize(*e)));
    met.map(|e| of(e, [h2h_entry::POINTS, h2h_entry::GOALS_FOR, h2h_entry::GOALS_AGAINST])).fold([0; 3], |sum, one| [sum[0] + one[0], sum[1] + one[1], sum[2] + one[2]])
}

/// What a record is worth among others, the best the lowest (`best_by`): the points, then the goal difference and the goals; of
/// "average" each a match, for groups of different sizes; of "points" alone.
fn worth(by: &str, [points, scored, taken]: [i32; 3], matches: u8) -> [f64; 3] {
    let each = if by == "average" { matches.max(1) as f64 } else { 1.0 };
    let of = |n: i32| -(n as f64) / each;
    if by == "points" { [of(points), 0.0, 0.0] } else { [of(points), of(scored - taken), of(scored)] }
}

/// The clubs in some places of each group, the best first (`worth`, or the points and the tie-breaks of the file when the game does
/// not have them all: `central_order`), then in the order of the groups. Of the groups inside the competition's one table, in the
/// order of the table.
unsafe fn best_placed(league: League, places: core::ops::Range<u32>, by: &str) -> Vec<u32> {
    let inside = central_pairs::groups(league);
    if !inside.is_empty() {
        let chosen: Vec<u32> = inside.iter().flat_map(|g| g.iter().enumerate().filter(|(at, _)| places.contains(&(*at as u32))).map(|(_, club)| *club)).collect();
        return ranked(league).into_iter().filter(|c| chosen.contains(c)).collect();
    }
    let all = tables(league);
    let mut chosen: Vec<u32> = all.iter().flat_map(|t| rows(*t).into_iter().skip(places.start as usize).take(places.len())).collect();
    let play = Play::at(league.addr());
    let against = play.as_ref().and_then(|play| stage_value(&play.file, stage_at(&play.file, -1, true)?.0, "best_against", &play.season)?.int());
    let ours = play.as_ref().filter(|_| by.is_empty() && against.is_none()).and_then(|play| central_order::between(play, &all));
    let of = |r: &u32| -> Vec<f64> {
        let record = record_of(&all, *r, against);
        match &ours {
            Some(rest) => core::iter::once(record[0]).chain(rest(*r)).map(|n| -(n as f64)).collect(),
            None => worth(by, record, read_u8(r + league_table_row::PLAYED)).to_vec(),
        }
    };
    chosen.sort_by(|a, b| of(a).partial_cmp(&of(b)).unwrap_or(core::cmp::Ordering::Equal));
    chosen.iter().map(|r| read_usize(*r)).collect()
}

/// The tables the clubs of a competition start the season in: its own and the groups made with it. Of a cup that begins
/// with a knockout, the groups it went on to: the last ones made.
pub(crate) unsafe fn tables(league: League) -> Vec<League> {
    let of_cup = league.comp_type() != comp_type::LEAGUE;
    let mut out = if of_cup { Vec::new() } else { vec![league] };
    if let Some(play) = Play::at(league.addr()) {
        if of_cup {
            let made = |k: &u32| stage_object(league, *k).is_some_and(|s| League(s).comp_type() == comp_type::LEAGUE);
            let last = (0..play.stage_count()).rev().find(made).and_then(|k| play.stage(k)).map(|s| s.item);
            return (0..play.stage_count()).filter(|k| made(k) && play.stage(*k).map(|s| s.item) == last).filter_map(|k| stage_object(league, k)).map(League).collect();
        }
        let groups = (0..play.stage_count()).filter(|k| play.stage(*k).is_some_and(|s| s.is_group()));
        out.extend(groups.filter_map(|k| stage_object(league, k)).map(League));
    }
    out
}

/// The groups inside the season's own table that are only shown (`display_only`), the ones already made.
pub(crate) unsafe fn shown_groups(league: League) -> Vec<League> {
    let Some(play) = Play::at(league.addr()) else { return Vec::new() };
    let inside = |s: Stage| s.shown_only() && s.shown(league).is_some_and(|table| table.addr() == league.addr());
    (0..play.stage_count()).filter(|k| play.stage(*k).is_some_and(inside)).filter_map(|k| stage_object(league, k)).map(League).collect()
}

/// The tables of the stage a table is of, the ones already made: the groups inside the season's own table that are only
/// shown, for it and for each of them; of the ones the clubs start the season in, the ones whose names go under the same one (the
/// leagues A, B and C of a Nations League start together); of a later stage, the groups of its item, and the tables made with it
/// whose names go under the same one (two items may be the two groups of a stage).
pub(crate) unsafe fn group_tables(league: League, table: League) -> Vec<League> {
    let (inside, start) = (shown_groups(league), tables(league));
    let under = |t: League| exe::comp_util_get_parent_stage_id(t.stage_id() as u16 as i32);
    let has = |all: &[League]| all.iter().any(|t| t.addr() == table.addr());
    if !inside.is_empty() && (table.addr() == league.addr() || has(&inside)) {
        return inside;
    }
    if has(&start) {
        let own = under(table); // (one with a name under none goes with any)
        return start.into_iter().filter(|t| under(*t) == own || under(*t) == -1 || own == -1).collect();
    }
    let Some(play) = Play::at(league.addr()) else { return Vec::new() };
    let of = |k: u32| play.stage(k).map(|s| (s.item, s.phase()));
    let Some((item, phase)) = u32::try_from(table.stage_index() as i8).ok().and_then(of) else { return Vec::new() };
    let made = (0..play.stage_count()).filter_map(|k| Some((of(k)?, League(stage_object(league, k)?)))).filter(|(_, t)| t.comp_type() == comp_type::LEAGUE);
    made.filter(|(s, t)| s.0 == item || s.1 == phase && under(*t) != -1 && under(*t) == under(table)).map(|(_, t)| t).collect()
}

/// The later tables whose places are the season's too, the ones already made: a championship and a relegation group.
pub(crate) unsafe fn settled(league: League) -> Vec<League> {
    let Some(play) = Play::at(league.addr()) else { return Vec::new() };
    let later = (0..play.stage_count()).filter(|k| play.stage(*k).is_some_and(|s| s.settles() && !s.is_group()));
    later.filter_map(|k| stage_object(league, k)).map(League).collect()
}

/// The clubs of a league beaten in its matches for staying, the ones the table decided too.
pub(crate) unsafe fn beaten(league: League) -> Vec<u32> {
    let Some(play) = Play::at(league.addr()) else { return Vec::new() };
    let mut out = Vec::new();
    for stage in (0..play.stage_count()).filter_map(|k| play.stage(k)).filter(|s| s.knockout() && s.value("decides").str() == Some("relegation")) {
        let Some(object) = stage_object(league, stage.k) else { continue };
        let won = if League(object).comp_type() == comp_type::LEAGUE { ranked(League(object)).into_iter().take(stage.winners() as usize).collect() } else { of_band(League(object), table_status::CHAMPIONS) };
        out.extend(clubs_in(League(object)).into_iter().filter(|c| *c != 0 && !won.contains(c) && row_of_club(league, &stage, *c).is_some_and(|(of, _)| of.addr() == league.addr())));
    }
    out
}

/// The clubs of below that won a place in a play-off against relegation: they come up.
pub(crate) unsafe fn winners_from_below(league: League) -> Vec<u32> {
    let Some(play) = Play::at(league.addr()) else { return Vec::new() };
    let mut out = Vec::new();
    for k in (0..play.stage_count()).filter(|k| play.stage(*k).is_some_and(|s| s.value("decides").str() == Some("relegation"))) {
        let Some(stage) = stage_object(league, k).filter(|s| League(*s).comp_type() != comp_type::LEAGUE).map(Cup) else { continue };
        let entries = (0..stage.team_count().max(0) as u32).map(|k| stage.team_table() + 6 * k);
        let winners = entries.filter(|e| read_u8(e + cup_team_entry::STATUS) == 1).map(|e| read_usize(e + cup_team_entry::CLUB));
        out.extend(winners.filter(|c| *c != 0 && Club(*c).division().addr() != league.competition().addr()));
    }
    out
}

/// How many clubs its play-offs for a place in the league above, and the final or the last table for the title, send up.
pub(crate) unsafe fn won_promotions(league: League) -> u32 {
    let Some(play) = Play::at(league.addr()) else { return 0 };
    let of = |k: u32| play.stage(k).map_or(0, |s| match s.value("decides").str() {
        Some("promotion") if s.knockout() => s.winners(),
        Some("title") => s.goes_up(),
        _ => 0,
    });
    (0..play.stage_count()).map(of).sum()
}

/// How many clubs go up from a league by its file, but for the play-offs: from its tables, its parallel groups, its last tables and its promotion
/// groups, held or not, for a database with too few clubs for all of them.
pub(crate) unsafe fn promised(league: League) -> u32 {
    let Some(play) = Play::at(league.addr()) else { return 0 };
    let stages: Vec<Stage> = (0..play.stage_count()).filter_map(|k| play.stage(k)).filter(|s| !s.knockout()).collect();
    // the places of a season that ends in later tables are theirs, not the ones of the table before
    let own = if stages.iter().any(|s| s.settles() && !s.is_group()) { 0 } else { play.band_of(None, "direct") };
    let of = |s: &Stage| if s.value("decides").str() == Some("promotion") { s.goes_up() as i64 } else if s.settles() { play.band_of(Some(s), "direct") } else { 0 };
    (own + stages.iter().map(of).sum::<i64>()) as u32
}

/// The last table of the season a club played in, or the group it was in inside it, as a number; `u32::MAX` for none.
pub(crate) unsafe fn last_group(play: &Play, club: u32) -> u32 {
    let league = League(central::row_of(play.id).map_or(0, |row| comp_object(row)));
    if league.is_null() {
        return u32::MAX; // the career begins: the competition is being made
    }
    let tables = made_tables(league);
    let Some(k) = tables.iter().rposition(|t| table_row_of_club(t.table(), t.club_count(), club).is_some()) else { return u32::MAX };
    (k * 256 + central_pairs::groups(tables[k]).iter().position(|g| g.contains(&club)).unwrap_or(0)) as u32
}

/// Every table made so far, the league's own first; not the stretches of the season nor the groups only shown, whose matches are another's,
/// nor the one that stands for a knockout without a match.
unsafe fn made_tables(league: League) -> Vec<League> {
    let play = Play::at(league.addr());
    let own = |k: &u32| play.as_ref().and_then(|p| p.stage(*k)).is_none_or(|s| !s.shown_only() && s.window().is_none() && !s.knockout());
    let stages = (0..(league.current_stage() as i32 + 1).max(0) as u32).filter(own).filter_map(|k| stage_object(league, k)).map(League);
    core::iter::once(league).chain(stages).filter(|s| s.comp_type() == comp_type::LEAGUE).collect()
}

/// What each club of a table has of the last one it played in before it (`rounding` and `place_before` among the tie-breaks): the half point
/// it lost there (1) or got (-1) when its points came halved, and its place, from 0. (The rows as they are: a table is being sorted.)
pub(crate) unsafe fn of_the_table_before(play: &Play, table: League) -> Vec<(u32, [i32; 2])> {
    let league = League(comp_object(read_u32(table.competition().addr())));
    if league.is_null() || table.stage_index() == stage_index::MAIN {
        return Vec::new();
    }
    let before: Vec<League> = made_tables(league).into_iter().take_while(|t| t.addr() != table.addr()).collect();
    let odd = play.stage(table.stage_index() as u32).map_or(0, |s| match s.value("carry").str() { Some("half") => -1, Some("half_down") => 1, _ => 0 });
    let clubs = (0..table.club_count().max(0) as u32).map(|k| read_usize(table.table() + k * league_table_row::SIZE)).filter(|c| *c != 0);
    clubs.filter_map(|club| {
        let row = LeagueTableRow(before.iter().rev().find_map(|t| table_row_of_club(t.table(), t.club_count(), club))?);
        Some((read_u32(club), [odd * (row.points() as i32 & 1), row.position() as i32]))
    }).collect()
}

/// How many matches a club played for the points it has in a table: one that brings them from the table before (`carry`) begins the
/// count of its matches again, as in the original; the sum of all of them has it whole.
pub(crate) unsafe fn matches_of(league: League, play: &Play, table: League, club: u32) -> i64 {
    let mut before: Vec<League> = made_tables(league).into_iter().take_while(|t| t.addr() != table.addr()).collect();
    let mut at = Some(table);
    let mut played = 0;
    while let Some((table, row)) = at.and_then(|t| Some((t, table_row_of_club(t.table(), t.club_count(), club)?))) {
        played += read_u8(row + league_table_row::PLAYED) as i64;
        let brings = play.stage(table.stage_index() as u32).is_some_and(|s| s.value("carry").str().is_some_and(|how| how != "sum"));
        at = None;
        while let Some(last) = before.pop().filter(|_| brings) {
            if table_row_of_club(last.table(), last.club_count(), club).is_some() {
                at = Some(last);
                break;
            }
        }
    }
    played
}

/// The stages' places in the object, for as many as the file has; the ones not made yet are 0. (The save keeps as many
/// as were left to play.)
pub(crate) unsafe fn give_places(league: League, play: &Play) {
    let count = play.stage_count().max(play.ties().is_some() as u32);
    let places = if count == 0 { 0 } else { exe::crt_calloc(count as u32, 4) };
    let made = if places == 0 { 0 } else { (league.current_stage() as i32 + 1).clamp(0, count as i32) as u32 };
    for k in 0..made {
        write_usize(places + 4 * k, read_usize(league.stages() + 4 * k));
    }
    if league.stages() != 0 {
        exe::crt_free(league.stages());
    }
    league.set_stages(places);
}

/// Makes the stages `of` while they are of the phase; one that cannot be played is decided by the table. Only one the file
/// does not have, or that nobody can take part in, is left out with the ones after it (the log says why).
pub(crate) unsafe fn make_phase(league: League, play: &Play, of: core::ops::Range<u32>, phase: Option<i64>) {
    for k in of {
        let Some(stage) = play.stage(k) else { return leave_out(league, play, k, "not in the file") };
        if stage.phase() != phase {
            return;
        }
        if let Some(to) = stage.value("fill_to").int() {
            fill_play_off(league, to);
        }
        // one club has all of its places: it wins this one without a match (the final of the game's own J-League is then not there)
        if let Some(club) = stage.same_winner(league) {
            if k + 1 == play.stage_count() && halves_to_final(play) {
                league.set_stage_count(k);
                return;
            }
            if stage.decide_by_table(league, &[club], "one club has all of its places", false) {
                continue;
            }
        }
        let clubs = stage.clubs(league);
        if clubs.len() == 1 && !stage.knockout() && stage.decide_by_table(league, &clubs, "one team alone", false) {
            continue;
        }
        if stage.too_far_apart(league, &clubs).is_some_and(|why| stage.decide_by_table(league, &clubs, &why, false)) {
            continue;
        }
        if let Err(why) = stage.make(league, &clubs) {
            if !stage.decide_by_table(league, &clubs, &why, true) {
                return leave_out(league, play, k, &why);
            }
        }
    }
}

/// The table completes the clubs of the play-off up to so many (`fill_to`): the best ones with nothing decided. (A cup has no
/// table to complete them from.)
unsafe fn fill_play_off(league: League, to: i64) {
    let mut left = to - of_band(league, 1).len() as i64;
    for row in rows(league) {
        if left > 0 && read_u8(row + league_table_row::STATUS) == table_status::UNDECIDED {
            write_u8(row + league_table_row::STATUS, 1);
            let announce: unsafe extern "thiscall" fn(u32, u32, u32, u32, u32, u32) -> u32 = core::mem::transmute((read_usize(read_usize(league.addr()) + comp_vtable::ANNOUNCE_TEAM_STATUS)) as usize);
            announce(league.addr(), read_usize(row), 1, league.stage_index() as u32, 0, 0);
            left -= 1;
        }
    }
}

/// The places of the table, then the stretches of the season won: until the play-off is made, the winner of one that gives
/// a place in it (`winner`) is marked for it in the league's own table, and the division hears of it. One won by a club
/// that has its fate already gives nothing: the table fills the place (`fill_to`).
pub(crate) unsafe extern "thiscall" fn update_positions_and_status(this: u32) {
    exe::league_update_positions_and_status(this);
    let league = League(this);
    let Some(play) = Play::at(this) else { return };
    let stretches = play.stretches_won();
    if stretches.last().is_none_or(|last| league.current_stage() as i32 > *last as i32) {
        return;
    }
    for (n, k) in stretches.iter().enumerate() {
        // the next ones wait for one still open
        let Some(club) = stage_object(league, *k).and_then(|s| of_band(League(s), 1).first().copied()) else { return };
        let Some(row) = table_row_of_club(league.table(), league.club_count(), club) else { continue };
        if read_u8(row + league_table_row::STATUS) != table_status::UNDECIDED {
            continue;
        }
        write_u8(row + league_table_row::STATUS, 1);
        for stage in stretches[n + 1..].iter().filter_map(|k| play.stage(*k)).filter(|s| s.value("winner").get("or_next").bool() == Some(true)) {
            if let Some(object) = stage_object(league, stage.k) {
                stage.out_of(League(object), club);
            }
        }
        // the game has the words for a third and for a quarter of the season
        let news = match stretches.len() {
            3 => FN_BELSECOND_SEND_PERIOD_WINNER_NEWS,
            4 => FN_HOLFIRST_ADD_PERIOD_WINNER_NEWS,
            _ => continue,
        };
        let news: unsafe extern "thiscall" fn(u32, u32, u32) = core::mem::transmute(news as usize);
        news(this, club, n as u32 + 1);
    }
}

unsafe fn leave_out(league: League, play: &Play, k: u32, why: &str) {
    play.log(&format!("stage {} is not held: {}", k, why));
    league.set_stage_count(k);
}

/// The other parallel tables of a league in groups, once its own is made (thiscall(this, k): the first call makes all).
pub(crate) unsafe extern "thiscall" fn make_groups(this: u32, _k: u32) {
    if let Some(play) = Play::at(this).filter(|_| League(this).active() != 0) {
        make_phase(League(this), &play, 0..play.stage_count(), Some(0));
    }
}

/// The stages the season starts with, once its table is made.
pub(crate) unsafe fn start(league: League, play: &Play) {
    if league.active() != 0 && league.current_stage() as i32 == -1 && play.stage_count() > 0 {
        make_phase(league, play, 0..play.stage_count(), Some(0));
        if league.current_stage() as i32 >= 0 || play.in_groups() {
            bra_nat_first_call_virtual_no_args(league.addr(), comp_vtable::SET_PREDICTED_POSITIONS);
        }
    }
}

/// Takes the stages of the season that ends out of the object.
pub(crate) unsafe fn drop_stages(league: League) {
    for k in 0..(league.current_stage() as i32 + 1).max(0) as u32 {
        if let Some(stage) = stage_object(league, k) {
            let delete: unsafe extern "thiscall" fn(u32, u32) -> u32 = core::mem::transmute(read_usize(read_usize(stage)) as usize);
            delete(stage, 1);
            write_usize(league.stages() + 4 * k, 0);
        }
    }
    league.set_current_stage(u32::MAX);
}

pub(crate) unsafe fn is_over(comp: League) -> bool {
    if comp.active() == 0 {
        return true; // it rests this season
    }
    let complete: unsafe extern "thiscall" fn(u32, u32, u32) -> u8 = core::mem::transmute((read_usize(read_usize(comp.addr()) + comp_vtable::CHECK_COMPLETE)) as usize);
    complete(comp.addr(), 0, 1) != 0
}

/// A stage that waits only for some of the ones before it (`after`: their numbers) is made as soon as they are over,
/// before the day of the league.
pub(crate) unsafe fn make_early(league: League, play: &Play) {
    let next = (league.current_stage() as i32 + 1).max(0) as u32;
    let Some(stage) = play.stage(next) else { return };
    let after: Vec<i32> = stage.value("after").arr().iter().filter_map(|number| play.season.place(number.int()? as i32)).collect();
    if !after.is_empty() && after.iter().all(|k| stage_object(league, *k as u32).is_some_and(|s| is_over(League(s)))) {
        advance_stage(league.addr());
    }
}

/// The next stages, when all made before is over: they wait for the other competitions their clubs come from (the game
/// asks again the next day).
pub(crate) unsafe extern "thiscall" fn advance_stage(this: u32) {
    let league = League(this);
    let next = (league.current_stage() as i32 + 1).max(0) as u32;
    let Some(play) = Play::at(this) else { return };
    let Some(stage) = play.stage(next) else { return leave_out(league, &play, next, "not in the file") };
    if stage.is_ties() {
        return central_ties::make(league, &play, &stage);
    }
    let phase = stage.phase();
    central_points::relegate_early(league, &play);
    let together = || (next..play.stage_count()).map_while(|k| play.stage(k).filter(|s| s.phase() == phase));
    let others: Vec<(League, League)> = together().flat_map(|s| s.others()).collect();
    let never = central_guard::broken("wait", play.id).is_some(); // a test: for a competition that does not end
    if together().any(|s| s.waits(league)) || never && central_watch::waits(league, None) {
        return;
    }
    for (_, table) in others.iter().filter(|(_, t)| t.comp_type() == comp_type::LEAGUE) { // (a cup has no such routine)
        bra_nat_first_call_virtual_no_args(table.addr(), league_vtable::UPDATE_POSITIONS_AND_STATUS);
    }
    make_phase(league, &play, next..play.stage_count(), phase);
    leave_the_rest(league, &play, next);
    central_continental::went_on(league, &play);
}

/// The national teams the tables just over left for a place among the best of them, or in a play-off, that the stages made after them
/// (from `first` on) did not take: they are out, and their players go back to the clubs. Not one with a place in a stage to come or
/// in another competition.
unsafe fn leave_the_rest(league: League, play: &Play, first: u32) {
    let made = (league.current_stage() as i32 + 1).max(0) as u32;
    if !of_nations(&play.file) || (first..made).filter_map(|k| play.stage(k)).all(|s| s.no_matches()) {
        return;
    }
    let of_cup = |cup: Cup| (0..cup.team_count().max(0) as i32).map(|t| read_usize(team_entry(cup, t))).collect::<Vec<_>>();
    let teams = |stage: u32| if League(stage).comp_type() == comp_type::LEAGUE { ranked(League(stage)) } else { of_cup(Cup(stage)) };
    let mut inside: Vec<u32> = (first..made).filter_map(|k| stage_object(league, k)).flat_map(teams).collect();
    for stage in (made..play.stage_count()).filter_map(|k| play.stage(k)) {
        inside.extend(stage.words().into_iter().filter_map(|name| club_at_place(league.addr(), name)));
    }
    let phase = |k: i32| if k < 0 { Some(0) } else { play.stage(k as u32).and_then(|s| s.phase()) };
    for k in (-1..first as i32).filter(|k| phase(*k) == phase(first as i32 - 1)) {
        let table = if k < 0 { Some(league) } else { stage_object(league, k as u32).map(League) };
        for (i, row) in table.map_or(Vec::new(), |t| rows(t)).into_iter().enumerate() {
            let team = read_usize(row);
            if read_u8(row + league_table_row::STATUS) == table_status::PROMOTION_PLAYOFF && !inside.contains(&team) && !central_teams::has_a_place(league.addr(), play, team) {
                set_row_status(table.unwrap_or(league), i as i32, table_status::OUT_OF_CONTENTION, 0);
            }
        }
    }
}

/// The competitions of the career's files whose table sums others (`table.sum_of`), each with the ones it sums.
fn sums() -> std::sync::Arc<Vec<(&'static str, Vec<String>)>> {
    type Sums = std::sync::Arc<Vec<(&'static str, Vec<String>)>>;
    static SUMS: std::sync::Mutex<Option<(u32, Sums)>> = std::sync::Mutex::new(None);
    let now = central_store::generation();
    let mut held = SUMS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, sums)) = held.as_ref().filter(|(of, _)| *of == now) {
        return sums.clone();
    }
    let of = |id: &'static str| Some((id, central::file(id)?.at("table.sum_of").arr().iter().filter_map(|v| v.str().map(str::to_string)).collect::<Vec<_>>()));
    let sums = std::sync::Arc::new(central_store::edited_keys().into_iter().filter_map(of).filter(|(_, ids)| !ids.is_empty()).collect::<Vec<_>>());
    *held = Some((now, sums.clone()));
    sums
}

/// A result of a competition counts in the tables that sum it too: the one of its season's table, or of a group beside it.
unsafe fn add_to_sums(league: League, fixture: Fixture, game: u32) {
    let sums = sums();
    if sums.is_empty() || fixture.is_null() {
        return;
    }
    let (Some(id), stage) = (central::id_of(league.competition().addr()), fixture.stage_index()) else { return };
    if stage != stage_index::MAIN && !Play::at(league.addr()).is_some_and(|play| play.stage(stage as u32).is_some_and(|s| s.is_group())) {
        return;
    }
    for (host, _) in sums.iter().filter(|(_, ids)| ids.iter().any(|x| x == id)) {
        let Some(host) = league_of(host).filter(|h| h.active() != 0 && h.complete() == 0 && h.year() == league.year()) else { continue };
        if [fixture.home_club(), fixture.away_club()].iter().all(|c| table_row_of_club(host.table(), host.club_count(), c.addr()).is_some()) {
            fixture.set_stage_index(stage_index::MAIN);
            central_order::count(host, -1, fixture, game);
            exe::league_add_result(host, fixture, 0u32); // (the match is in the statistics of its own competition)
            fixture.set_stage_index(stage);
        }
    }
}

/// A result of the league counts in its table, in the groups shown from it and in the tables of the stretches of the season
/// its round is in.
pub(crate) unsafe extern "thiscall" fn add_result(this: u32, fixture: u32, stats: u32) -> u32 {
    let (league, fixture) = (League(this), Fixture(fixture));
    if !fixture.is_null() {
        central_order::count(league, fixture.stage_index() as i8 as i32, fixture, stats as u32);
    }
    let result = exe::league_add_result(league, fixture, stats);
    add_to_sums(league, fixture, stats as u32);
    let play = Play::at(this).filter(|p| p.stage_count() > 0 && !fixture.is_null());
    for stage in play.iter().flat_map(|p| (0..p.stage_count()).filter_map(|k| p.stage(k))).filter(|s| s.shown_only()) {
        stage.show(league);
    }
    let Some(play) = play.filter(|_| fixture.stage_index() == stage_index::MAIN) else { return result as u32 };
    let round = fixture.round_number() as i64 + 1;
    for k in 0..play.stage_count() {
        let Some((first, last)) = play.stage(k).and_then(|s| s.window()) else { continue };
        if !(first..=last).contains(&round) {
            continue;
        }
        let current = (league.current_stage() as i32 + 1).max(0) as u32;
        make_phase(league, &play, current..k + 1, None); // each stretch by its own first result
        let Some(stage) = stage_object(league, k) else { continue };
        let kept = league.comp_stats();
        league.set_comp_stats(0); // the match is in the statistics already
        fixture.set_stage_index(k as u8);
        central_order::count(league, k as i32, fixture, stats as u32);
        let add: unsafe extern "thiscall" fn(u32, u32, u32) -> u32 = core::mem::transmute((read_usize(read_usize(stage) + comp_vtable::ADD_RESULT)) as usize);
        add(stage, fixture.addr(), stats);
        fixture.set_stage_index(stage_index::MAIN);
        league.set_comp_stats(kept);
    }
    result as u32
}

/// What a stage's status means for a club: it won what was at stake, lost it, or neither yet.
unsafe fn outcome(stage: u32, status: u8) -> Option<bool> {
    let table = League(stage).comp_type() == comp_type::LEAGUE;
    match (table, status) {
        (true, 0 | 5) | (false, 1) => Some(true),
        (true, 3 | 0xfe) | (false, 2 | 0xff) => Some(false),
        _ => None,
    }
}

/// The row of a club of a stage in the table the turnover reads, and the competition it is of.
unsafe fn row_of_club(league: League, stage: &Stage, club: u32) -> Option<(League, u32)> {
    let mut homes: Vec<(League, League)> = Vec::new();
    for (of, table) in stage.sources().into_iter().chain([(league, league)]) {
        // the table a side names first; not the season's own, where later ones have its places
        homes.extend((table.addr() != of.addr()).then_some((of, table)));
        homes.extend(settled(of).into_iter().chain(tables(of)).map(|t| (of, t)));
    }
    let division = Club(club).division().addr();
    // (a side may come from another competition's knockout, which has no rows)
    let found = |own: bool| homes.iter().filter(|(of, table)| table.comp_type() == comp_type::LEAGUE && (!own || of.competition().addr() == division))
        .find_map(|(of, table)| table_row_of_club(table.table(), table.club_count(), club).map(|row| (*of, row)));
    found(true).or_else(|| found(false))
}

/// Whether two leagues are side by side in their ladder: the clubs of both go up to the same one.
unsafe fn beside(a: League, b: League) -> bool {
    (a.upper_division_id() as i32) >= 0 && a.upper_division_id() == b.upper_division_id()
}

/// Two halves of the season whose winners meet in a final (`"decides": "final"` in both), as in the J-League: a half won is a
/// place in the final, and both won, the title. The records, the news and the honours are the ones of the game's J-League.
fn halves_to_final(play: &Play) -> bool {
    let half = |s: Stage| s.window().is_some() && s.value("decides").str() == Some("final");
    play.stage_count() == 3 && (0..2).all(|k| play.stage(k).is_some_and(half)) && play.stage(2).is_some_and(|s| s.knockout())
}

/// The records of the people of a club when its situation is decided, in the league's table or in a stage; what a stage
/// decides goes into the table the turnover reads. The club's division, which the news tell by.
pub(crate) unsafe extern "thiscall" fn update_staff_records_for_status(this: u32, club: u32, status: u32, stage: u32, left: u32, a5: u32, a6: u32) -> u32 {
    let league = League(this);
    let (status, k, records) = (status as u8, stage as u8 as i8 as i32, read_usize(G_STAFF_RECORDS));
    let play = Play::at(this);
    if let Some(ties) = play.as_ref().filter(|_| k >= 0).and_then(|p| p.ties()) {
        return central_ties::decided(league, &ties, club, status, Fixture(a5 as u32));
    }
    if let Some(play) = play.as_ref().filter(|p| k >= 0 && p.stage(k as u32).is_some_and(|s| s.is_ties())) {
        return central_ties::won(league, play, club, status);
    }
    let Some(play) = play.filter(|p| p.stage_count() > 0) else {
        return exe::league_update_staff_records_for_status(league, club, status as u32, stage, left as u32, a5 as u32, a6);
    };
    let comp = league.competition().addr();
    // (the J-League of the game leaves the people of the relegated without a record)
    if halves_to_final(&play) && (k >= 0 || read_u32(comp) == read_u32(KEY_CLUB_COMP_JAPANESE_J_LEAGUE_1)) {
        // (its final decided by the table: the winner and the loser as the game's knockout says them)
        let by_table = k == 2 && stage_object(league, 2).is_some_and(|s| League(s).comp_type() == comp_type::LEAGUE);
        let status = if !by_table { status } else if outcome(stage_object(league, 2).unwrap_or(0), status) == Some(true) { 1 } else { 2 };
        return jap_j1_update_staff_records_for_status(this, club, status as u32, stage, left, a5, a6);
    }
    let play_off = (0..play.stage_count()).filter_map(|k| play.stage(k)).find(|s| s.knockout() && s.phase() != Some(0) && !s.is_ties());
    // through to the next stage, as the file says it (`records`: the names of the stage and of the round, and the weight)
    let through = |said: &Json| {
        let [label, round, weight] = said.arr() else { return false };
        let [label, round, weight] = [label, round, weight].map(|n| n.int().unwrap_or(0) as u32);
        exe::staff_records_add_qualified_for_round_record(records, club, comp, label, round, weight);
        true
    };
    if k < 0 || play.stage(k as u32).is_some_and(|s| s.settles() || s.shown_only()) {
        if (status == table_status::QUALIFIED || status == 1 && play_off.is_none()) && through(play.value("records.qualified")) {
            return 0;
        }
        if status == 1 {
            // through to the play-off: the name of the stage, of its first round, and what it is worth
            let round = play_off.as_ref().and_then(|s| s.rounds().ok()).map_or(0, |t| u16::from_le_bytes([t[7], t[8]]) as u32);
            let (label, two_rounds) = play_off.as_ref().map_or((0, false), |s| (s.label(), s.rounds().is_ok_and(|t| t.len() > CUP_RECORD)));
            exe::staff_records_add_qualified_for_round_record(records, club, comp, label, round, if two_rounds { 0x1e } else { 0x28 });
            return 0;
        }
        if status == 3 && play.value("records.relegated").bool() == Some(false) {
            return 0;
        }
        return exe::league_update_staff_records_for_status(league, club, status as u32, stage, left as u32, a5 as u32, a6);
    }
    let (Some(item), Some(object)) = (play.stage(k as u32), stage_object(league, k as u32)) else { return 0 };
    // (beaten in the final of the first half, a club still plays the table of the whole season, and may go up by it: Uruguay's Divisional C)
    let plays_on = || (0..play.stage_count()).filter_map(|n| stage_object(league, n)).map(League)
        .any(|t| t.addr() != object && t.comp_type() == comp_type::LEAGUE && !is_over(t) && table_row_of_club(t.table(), t.club_count(), club).is_some());
    let lost = if outcome(object, status) == Some(false) && !plays_on() { item.at_stake() } else { None };
    let decides = item.value("decides").str().or(lost.as_deref());
    let Some((home, row)) = row_of_club(league, &item, club) else { return 0 };
    let division = read_u32(home.competition().addr());
    let said = item.value("records");
    let Some(won) = outcome(object, status) else {
        if status == 1 {
            through(said.get("qualified")); // a stretch of the season won
        }
        if status == 0 && item.knockout() {
            let next = if a5 == 0 { 1 } else { Fixture(a5 as u32).round_number().max(0) as u32 + 1 };
            let next = item.rounds().ok().and_then(|t| t.chunks_exact(CUP_RECORD).nth(next as usize).map(|r| u16::from_le_bytes([r[7], r[8]]) as u32)).unwrap_or(0);
            exe::staff_records_add_qualified_for_round_record(records, club, comp, item.label(), next, 0xf);
        }
        // a stretch of the season with nothing at stake of its own is no news
        return if item.window().is_some() && decides.is_none() { u32::MAX } else { division };
    };
    // (one of a league beside this one, whose file has the play-off of both, plays for the same places as those of this)
    let above = home.addr() != league.addr() && !beside(league, home);
    if !won && !above && said.get("losers").bool() == Some(false) {
        if read_u8(row + league_table_row::STATUS) == 1 {
            write_u8(row + league_table_row::STATUS, 0xfe); // out of the play-off
        }
        return u32::MAX;
    }
    let new = match (decides, won) {
        (Some("promotion"), true) if !above => {
            exe::staff_records_add_promotion_record(records, club, home.competition().addr(), 0x32);
            through(said.get("qualified"));
            if left != 0 {
                write_u8(left, 1);
            }
            0
        }
        (Some("promotion"), false) if above => 3,
        // (one that another stage sends down goes, beaten on the way up or not: Argentina's Federal A counts the last ones while they still play)
        (Some("promotion"), false) if read_u8(row + league_table_row::STATUS) == table_status::RELEGATED => return division,
        (Some("relegation"), false) => 3,
        (Some("promotion" | "relegation"), _) => 0xfe,
        // of a table the title is the first one's alone, and the others of its first places go up
        (Some("title"), true) if status == table_status::PROMOTED && !item.knockout() => {
            exe::staff_records_add_promotion_record(records, club, comp, 0x32);
            0
        }
        (Some("title"), true) => {
            exe::staff_records_add_league_champions_record(records, club, comp);
            if left != 0 && opt_legends::alone() {
                write_u8(left, 1); // (told to every manager of the division, as he does)
            }
            if item.goes_up() > 0 {
                if read_u8(row + league_table_row::STATUS) != table_status::PROMOTED { // (of a table: it was up before it was the champion)
                    exe::staff_records_add_promotion_record(records, club, comp, 0x32);
                }
            } else if !item.knockout() && league.upper_division_id() >= 0 {
                return division; // the mark of the champion would send it up, and this table sends nobody
            }
            5
        }
        (Some("title"), false) if item.knockout() && item.goes_up() > 1 => {
            exe::staff_records_add_promotion_record(records, club, comp, 0x32);
            0
        }
        (Some("title"), false) => {
            if a5 != 0 && play.value("records.knocked_out").bool() != Some(false) { // (none: the table decided it)
                let (game, rounds) = (Fixture(a5 as u32), item.rounds().map_or(1, |t| t.len() / CUP_RECORD));
                let weight = exe::comp_util_scale_by_round(0x1e, 0x32, game.round_number() as u16 as u32, rounds as u32); // the later, the more
                exe::staff_records_add_knocked_out_record(records, club, comp, game.round_prefix() as u16 as u32, game.round_name() as u16 as u32, weight as u32);
            }
            if ![table_status::QUALIFIED, table_status::PROMOTION_PLAYOFF].contains(&read_u8(row + league_table_row::STATUS)) {
                return division; // its place gave it something else
            }
            0xfe
        }
        _ => {
            if won {
                through(said.get("qualified"));
            }
            return division;
        }
    };
    if new == 3 {
        // (the original's play-offs of Northern Ireland and Holland name another league, and the packs have it in
        // `relegation_record`: the division he goes down from is this one)
        exe::staff_records_add_relegation_record(records, club, home.competition().addr());
    }
    write_u8(row + league_table_row::STATUS, new);
    division
}

/// The status in the news of a club that stays in its division without the play-off it was to have: ours, for the game has no word for it
/// without a match.
const STAYS: u8 = 0x10;

/// What the news say of a club in a stage that decides a place in a division.
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe extern "thiscall" fn build_fate_news_text(this: u32, club_id: u32, status: u32, stage: u32, a4: u32, fixture: u32, a6: u32, division: u32, a8: u32, news: u32, text: u32) {
    if Play::at(this).is_some_and(|p| halves_to_final(&p)) {
        return jap_j1_build_fate_news_text(this, club_id, status, stage, a4, fixture, a6, division, a8, news, text);
    }
    if status as u8 == STAYS {
        return play_off_club_text(club_id, PLAY_OFF_AVOID_RELEGATION_TEXT, text);
    }
    let (league, k) = (League(this), stage as u8 as i8 as i32);
    if status as u8 == 3 && k == -1 && news != 0 && central_points::relegates(this) && league.relegated_count() == 0 {
        return relegated_by_average_text(this, club_id, 0x987420, text); // as the game's Argentine leagues
    }
    let of_stage = Play::at(this).filter(|_| k >= 0 && news == 0).and_then(|play| {
        let decides = play.stage(k as u32)?.value("decides").str().map(str::to_string)?;
        Some((decides, outcome(stage_object(league, k as u32)?, status as u8)?))
    });
    let of_beside = || (division as i32) >= 0 && Some(League(comp_object(division))).filter(|l| !l.is_null()).is_some_and(|l| beside(league, l));
    let own = division == read_u32(league.competition().addr()) || of_beside();
    let format = match of_stage.as_ref().map(|(decides, won)| (decides.as_str(), *won)) {
        Some(("promotion", true)) if own => PLAY_OFF_WIN_PROMOTION_TEXT,
        Some(("promotion", false)) if own => 0,
        Some(("promotion" | "relegation", true)) => PLAY_OFF_AVOID_RELEGATION_TEXT,
        Some(("promotion" | "relegation", false)) => PLAY_OFF_RELEGATED_TEXT,
        _ => 0,
    };
    if format != 0 {
        return play_off_club_text(club_id, format, text);
    }
    // the first places only qualify: from the group, by its name, or for the play-off of a table without one
    let named = a4 as u16 != 0;
    let status = match status as u8 {
        s @ (6 | 7 | 0xfe) if fixture == 0 && (named || s == 0xfe) =>
            return exe::comp_util_write_group_qualify_news(club_id, a4, league.competition().addr(), s as i8 as i32, if named { news } else { 0 }, text),
        6 | 7 if fixture == 0 => 1,
        _ => status,
    };
    exe::comp_build_fate_news_text(this, club_id, status, stage as i32, a4, fixture, a6, 0, a8, news, text)
}

/// A place as `progress_codes` changes it: the ones it does not name stay.
fn coded(codes: &Json, place: u8) -> u8 {
    codes.get(&place.to_string()).int().map_or(place, |n| n as u8)
}

/// The place in the league a club may still take, as the board and the screens read it: in the play-off places both ends
/// of them while the table runs, then the place the play-off gives; or what the file's `progress_codes` say. The places
/// of parallel tables count together: the second ones come after all the first. In a file of the player's, a stage for promotion or for
/// staying without a band in the table gives as many places as it has clubs, and one for something else than the title, a place in Europe
/// say, none: the club is where the table left it. (The game's code tells the winner of any of them as the 1st.)
pub(crate) unsafe extern "thiscall" fn set_club_progress(this: u32, club: u32, stage: u32, current: u32, best: u32, worst: u32) {
    let (league, k) = (League(this), stage as u8 as i8 as i32);
    let (mut now, mut best, mut worst) = (current as u8, best as u8, worst as u8);
    let mut stats = league.comp_stats();
    let Some(play) = Play::at(this) else { return };
    if k >= 0 && play.stage(k as u32).is_some_and(|s| s.shown_only() || s.is_ties()) {
        return; // the table it is inside, or that waits for the match, says it
    }
    let mut up = league.promotion_playoff_count();
    if up == 0 && !play.stretches_won().is_empty() {
        let row = table_row_of_club(league.table(), league.club_count(), club).filter(|_| k < 0);
        if row.is_some_and(|r| read_u8(r + league_table_row::STATUS) == 1) {
            return; // the winner of a stretch keeps the place it had, as in the game
        }
        let filled = (0..play.stage_count()).find_map(|k| play.stage(k)?.value("fill_to").int());
        up = filled.unwrap_or(0) as u8;
    }
    let down = league.relegation_playoff_count();
    let first_up = league.promoted_count().wrapping_add(1);
    let last_down = (league.club_count() as u8).wrapping_sub(league.relegated_count());
    let bands = [(first_up, first_up.wrapping_add(up).wrapping_sub(1), up), (last_down.wrapping_sub(down).wrapping_add(1), last_down, down)];
    if k < 0 || play.stage(k as u32).is_some_and(|s| s.is_group()) {
        let codes = play.value("modes_params.progress_codes");
        if !codes.is_null() {
            (now, best, worst) = (coded(codes.get("current"), now), coded(codes.get("best"), best), coded(codes.get("worst"), worst));
        } else {
            for (first, last, _) in bands.into_iter().filter(|b| b.2 != 0) {
                if (first..=last).contains(&best) {
                    best = first;
                }
                if (first..=last).contains(&worst) {
                    worst = last;
                }
            }
        }
        let groups = tables(league).len() as u8;
        (now, best, worst) = [now, best, worst].map(|place| place.wrapping_mul(groups).wrapping_sub(groups - 1)).into();
    } else if let Some(stage) = play.stage(k as u32).filter(|s| s.settles()) {
        // after the clubs of the tables before it: the first of the relegation group is 7th
        let codes = stage.value("progress_codes").get("own");
        let before: i16 = settled(league).iter().take_while(|t| Some(t.addr()) != stage_object(league, k as u32)).map(|t| t.club_count()).sum();
        (now, best, worst) = [now, best, worst].map(|place| coded(codes, place.wrapping_add(before as u8))).into();
    } else if let Some(stage) = play.stage(k as u32) {
        let home = row_of_club(league, &stage, club).map_or(league, |(home, _)| home);
        let decides = stage.value("decides").str();
        let (mut first, mut last, mut count) = bands[(decides == Some("relegation")) as u32 as usize];
        let ours = || home.addr() == league.addr() && stage.value("progress_codes").is_null() && central::of_the_players_file(league.competition().addr());
        if count == 0 && ours() && !stage.toward_the_title() {
            count = central_continental::size(&stage) as u8;
            match decides {
                Some("promotion") => last = first.wrapping_add(count).wrapping_sub(1),
                Some("relegation") => first = last.wrapping_sub(count).wrapping_add(1),
                _ => return,
            }
        }
        let of_code = |code: u8| -> u8 {
            let codes = stage.value("progress_codes");
            if !codes.is_null() {
                return coded(codes.get(if home.addr() == league.addr() { "own" } else { "upper" }), code);
            }
            if home.addr() != league.addr() {
                // of the league above: it stays (1) or goes down
                let stays = (home.club_count() as u8).wrapping_sub(home.relegated_count());
                return if code == 1 { stays } else { stays.wrapping_add(1) };
            }
            if count == 0 || code == 0 { code } else { first.wrapping_add(code - 1).min(last) }
        };
        stats = home.comp_stats();
        (now, best, worst) = (of_code(now), of_code(best), of_code(worst));
    }
    let entry = exe::comp_stats_find_club_entry(stats, club);
    if entry != 0 {
        let entry = CompStatsClub(entry);
        entry.set_current_position(now);
        entry.set_best_position(best);
        entry.set_worst_position(worst);
    }
}

/// The name the final table of a competition is kept under in the career (`central_store::state`).
pub(crate) fn final_table_of(id: &str) -> String {
    format!("{}:final_table", id)
}

/// Whether the final table of a competition is kept: its file asks for it, or another file takes places of it that the
/// clubs' own last ones, which are of their division, do not say.
fn keeps_final_table(id: &str) -> bool {
    /// The competitions something of a file takes places from (`{"from": ID, "positions": ..}`).
    fn asked(v: &Json, out: &mut Vec<String>) {
        if !v.get("positions").is_null() {
            out.extend(v.get("from").str().map(str::to_string));
        }
        v.members().iter().map(|m| &m.1).chain(v.arr()).for_each(|x| asked(x, out));
    }
    static ASKED: std::sync::Mutex<Option<(u32, Vec<String>)>> = std::sync::Mutex::new(None);
    let Some(file) = central::file(id) else { return false };
    if file.get("keep_final_table").bool() == Some(true) {
        return true;
    }
    if file.at("class.type").str() == Some("league") && file.at("table.club_field").str() != Some("reserve_division") {
        return false;
    }
    let now = central_store::generation();
    let mut held = ASKED.lock().unwrap_or_else(|e| e.into_inner());
    if held.as_ref().is_none_or(|(of, _)| *of != now) {
        let mut all = Vec::new();
        central_store::edited_keys().into_iter().filter_map(|key| central::file(key)).for_each(|file| asked(&file, &mut all));
        *held = Some((now, all));
    }
    held.as_ref().is_some_and(|(_, all)| all.iter().any(|x| x == id))
}

/// The clubs of a competition whose season ends, from the champion down (`honours`: a final may say other than the table),
/// kept in the career for the places others take from it.
pub(crate) unsafe fn keep_final_table(comp: u32, honours: [u32; 3]) {
    if !central::any() {
        return;
    }
    let record = League(comp).competition().addr();
    let Some(id) = central::id_of(record).filter(|id| keeps_final_table(id)) else { return };
    let league = League(Some(comp_object(read_u32(record))).filter(|o| *o != 0).unwrap_or(comp));
    // (of a cup with groups too who went further comes first: the Série D gives places to the ones that got to its third round)
    let of_cup = league.comp_type() != comp_type::LEAGUE || Play::at(league.addr()).is_some_and(|play| play.group_cup());
    let rest = if of_cup { final_places(league) } else { [best(league), by_table(league, "")].concat() };
    let mut clubs: Vec<u32> = Vec::new();
    for club in honours.into_iter().chain(rest).filter(|c| *c != 0) {
        if !clubs.contains(&club) {
            clubs.push(club);
        }
    }
    let rows: Vec<Json> = clubs.iter().map(|c| (read_u32(*c) as i64).into()).collect();
    linha(&format!("central: {} in {}: the final table is kept: {}", id, league.year(), central_mend::names(&clubs[..clubs.len().min(5)])));
    central_store::set_state(&final_table_of(id), object([("year", (league.year() as i64).into()), ("clubs", rows.into())]));
}

/// The honours of the season; then, as the game's own state leagues, the clubs of the Brazilian Champions Cup, which it
/// fills when the last of the twelve is over.
pub(crate) unsafe extern "thiscall" fn record_season_honours(this: u32) -> u32 {
    central_points::relegate(League(this));
    let done = honours(League(this));
    fill_champions_cup(League(this));
    done
}

/// The clubs of the Brazilian Champions Cup, after the honours of one of the twelve state leagues.
pub(crate) unsafe fn fill_champions_cup(league: League) {
    let row = read_u32(league.competition().addr());
    if CHAMPIONS_CUP_STATE_LEAGUES.iter().any(|key| read_u32(*key) == row) {
        exe::bra_nat_first_fill_champions_cup_entrants();
    }
}

/// The final's honours, when a stage decides the title, or the table's.
unsafe fn honours(league: League) -> u32 {
    let made = |k| stage_object(league, k).is_some();
    if Play::at(league.addr()).is_some_and(|p| halves_to_final(&p)) && made(0) && made(1) && (league.stage_count() == 2 || made(2)) {
        return jap_j1_record_season_honours(league.addr());
    }
    let title = Play::at(league.addr()).and_then(|play| {
        if let Some(stage) = title_of_before(league, &play) {
            return Some(of_stage(stage));
        }
        let k = (0..play.stage_count()).rev().find(|k| play.stage(*k).is_some_and(|s| s.value("decides").str() == Some("title")))?;
        // the same club won both halves: there was no final, or there is a table of that club alone in its place
        let halves = || Some([place(league, play.stage(k)?.sides().arr().first()?.str()?, "")?.0, ranked(league)].concat());
        match stage_object(league, k).map(|s| of_stage(s)) {
            Some(clubs) if clubs.len() == 1 => Some([clubs, ranked(league)].concat()),
            None => halves(),
            made => made,
        }
    });
    let Some(clubs) = title.filter(|c| !c.is_empty()) else {
        exe::league_record_season_honours(settled(league).first().copied().unwrap_or(league));
        return 0;
    };
    if Play::at(league.addr()).is_some_and(|play| play.two_titles()) {
        exe::league_record_season_honours(league); // the champion of the first half
    }
    let runner_up = clubs.iter().find(|c| **c != clubs[0]).copied().unwrap_or(0);
    // (the legends keep the third too: the best of the table but for those two)
    let third = if opt_legends::alone() { ranked(league).into_iter().find(|c| ![clubs[0], runner_up].contains(c)).unwrap_or(0) } else { 0 };
    exe::comp_util_add_history_record(league, clubs[0], runner_up, third, 0u32)
}

/// The places the press expects, group by group; or the ones the file gives (`table.predicted`) to the clubs of all the
/// groups together.
pub(crate) unsafe extern "thiscall" fn set_predicted_positions(this: u32) {
    let league = League(this);
    let play = Play::at(this);
    if league.current_stage() as i32 == -1 && league.stage_count() > 0 && play.as_ref().is_some_and(Play::matches_first) {
        return; // the groups are still to be made: `start` asks again
    }
    let tables = tables(league);
    if tables.len() < 2 || league.comp_stats() == 0 {
        return exe::league_set_predicted_positions(league);
    }
    let places: Vec<i64> = play.map_or(Vec::new(), |p| p.value("table.predicted").arr().iter().filter_map(Json::int).collect());
    if let Some(last) = places.last() {
        // clubs of one reputation stay as the sort leaves the order they were drawn in, as in the game
        let mut clubs: Vec<u32> = tables.iter().flat_map(|t| ranked(*t)).collect();
        let drawn = central_league::DRAWN.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if drawn.len() == clubs.len() && drawn.iter().all(|c| clubs.contains(c)) {
            clubs = drawn;
        }
        exe::crt_qsort(clubs.as_mut_ptr() as u32, clubs.len() as u32, 4, FN_COMPARE_CLUBS_BY_REPUTATION_DESC_NULLS_LAST);
        for (k, club) in clubs.iter().enumerate() {
            exe::comp_stats_set_club_final_position(league.comp_stats(), *club, *places.get(k).unwrap_or(last) as u32);
        }
        return;
    }
    for table in &tables {
        let mut clubs = ranked(*table);
        exe::crt_qsort(clubs.as_mut_ptr() as u32, clubs.len() as u32, 4, FN_COMPARE_CLUBS_BY_REPUTATION_DESC_NULLS_LAST);
        for (k, club) in clubs.iter().enumerate() {
            exe::comp_stats_set_club_final_position(league.comp_stats(), *club, (k * tables.len() + 1) as u32);
        }
    }
}

/// The last season's division and place of each club, group by group.
pub(crate) unsafe extern "thiscall" fn record_final_positions(this: u32) {
    let league = League(this);
    let division = league.competition().addr();
    let mut lists: Vec<Vec<u32>> = tables(league).into_iter().map(|t| ranked(t)).collect();
    lists.push(settled(league).into_iter().flat_map(|t| ranked(t)).collect());
    for list in lists {
        for (k, club) in list.into_iter().map(Club).enumerate() {
            if !club.is_null() && club.division().addr() == division {
                write_usize(club.addr() + club::LAST_DIVISION, division);
                club.set_last_position((k + 1) as u8);
            }
        }
    }
}

/// The clubs of the league, of all its groups.
pub(crate) unsafe extern "thiscall" fn club_array(this: u32, out: *mut u32, count: *mut i16) {
    let clubs: Vec<u32> = tables(League(this)).into_iter().flat_map(|t| ranked(t)).collect();
    let list = exe::crt_malloc((clubs.len() * 4) as u32);
    *out = list;
    *count = 0;
    if list == 0 {
        return show_error_at(source_file(), 23);
    }
    for (k, club) in clubs.iter().enumerate() {
        write_usize(list + ((4 * k) as u32), *club);
    }
    *count = clubs.len() as i16;
}

/// Whether clubs go up from it by their place (slot 0x98) and down from it (0x9c): the boards, the contracts and the news
/// ask the division, whose own table may send nobody because the places of a stage do (a championship group).
pub(crate) unsafe extern "thiscall" fn goes_up(this: u32) -> u32 {
    (competition_flagged(this) != 0 || by_a_stage(this, 0)) as u32
}

pub(crate) unsafe extern "thiscall" fn goes_down(this: u32) -> u32 {
    (has_relegation(this) != 0 || by_a_stage(this, 3) || central_points::relegates(this)) as u32
}

/// Whether a stage whose places are the season's, or the one for the title, has places of a band (up, play-off up, play-off down, down).
unsafe fn by_a_stage(this: u32, band: u32) -> bool {
    Play::at(this).is_some_and(|play| (0..play.stage_count()).filter_map(|k| play.stage(k)).any(|s| (s.settles() || s.for_the_title() && s.goes_up() > 0) && s.bands(League(this))[band as usize] > 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Who loses a round of a play-off that is a stage a round loses what its last stage decides, unless the losers play on.
    #[test]
    fn what_a_round_is_for() {
        let stake = |stages: &[&str]| {
            let mut play = play(&stages.iter().enumerate().map(|(k, s)| format!(r#"{{"type": "knockout", "stage": {k}, {s}}}"#)).collect::<Vec<_>>());
            play.season.year = 2001;
            let stake = play.stage(0).unwrap().at_stake();
            stake
        };
        let round = |ties: u32| format!(r#""rounds": [{{"draw": {{"date": "01/05", "year": 1}}, "match": {{"date": "08/05", "year": 1, "weekday": "sun", "slot": "evening"}}, "home": 0, "name": 130,
            "bits": [0, 513, 0], "match_category": 8, "teams": [{0}, {ties}, {0}, 0], "pairing": [0, 1, 0], "prizes": [0, 0, 0]}}]"#, 2 * ties);
        let semis = format!(r#""sides": ["y:17", "table:4", "table:2", "table:3"], {}"#, round(2));
        let last = |sides: &str, decides: &str| format!(r#""sides": [{sides}], "decides": "{decides}", {}"#, round(1));
        let (first, third) = (last(r#""stage:0:1", "stage:0:2""#, "promotion"), last(r#""stage:0:3", "stage:0:4""#, "places"));
        assert_eq!(stake(&[&semis, &first]).as_deref(), Some("promotion"));
        assert_eq!([stake(&[&semis, &third, &first]), stake(&[&semis])], [None, None]);
    }

    /// A competition that begins with a knockout has no table: at the places of a league's its object has how it goes on, the
    /// clubs and the ones that wait for its fifth round. Whoever asks for its rows finds none, and its file says its points.
    #[test]
    fn a_cup_has_no_table() {
        let mut object = vec![0u8; LEAGUE_OBJECT_SIZE as u32 as usize];
        let file = Json::parse(r#"{"class": {"type": "cup"}, "rules": {"points_win": 2}, "stages": [{"type": "league", "stage": 0}, {"type": "league", "stage": 1, "display_only": 1},
            {"type": "league", "stage": 2, "decides": "places"}]}"#).unwrap();
        let play = Play { file: std::sync::Arc::new(file), ..play(&[]) };
        unsafe {
            let cup = League(object.as_mut_ptr() as u32);
            write_u8(cup.addr() + cup::COMP_TYPE, comp_type::CUP);
            write_i16(cup.addr() + cup::TEAM_COUNT, 8);
            write_u8(cup.addr() + cup::RUN_BY_STAGES, 1);
            write_u8(cup.addr() + league::WIN_POINTS, 7);
            fill_play_off(cup, 4);
            assert_eq!((rows(cup), ranked(cup), of_band(cup, 0)), (vec![], vec![], vec![]));
            assert!(central_pairs::groups(cup).is_empty());
            let stage = play.stage(0).unwrap();
            assert_eq!((stage.of_comp(cup, "rules.points_win", || cup.win_points() as i64, 3), stage.of_comp(cup, "rules.points_draw", || cup.draw_points() as i64, 1)), (2, 1));
        }
        // a group only shown says nothing of how far a club went
        assert_eq!([0, 1, 2].map(|k| play.stage(k).unwrap().goes_further()), [true, false, false]);
    }

    fn play(stages: &[String]) -> Play {
        let file = Json::parse(&format!(r#"{{"class": {{"type": "league"}}, "rules": {{"promotion": {{}}}}, "stages": [{}]}}"#, stages.join(", "))).unwrap();
        Play { id: "x", file: std::sync::Arc::new(file), season: Default::default(), mended: false, list_drawn: Default::default(), pots_drawn: Default::default() }
    }

    /// The groups that keep their size give as relegated, while the season goes on, only the ones that go down whatever comes from above.
    #[test]
    fn who_goes_down_for_sure() {
        let play = |promotion: &str, stages: &str| {
            let file = Json::parse(&format!(r#"{{"class": {{"type": "league"}}, "rules": {{"promotion": {promotion}, "keeps_size": true}}, "stages": [{stages}]}}"#)).unwrap();
            Play { id: "x", file: std::sync::Arc::new(file), season: Default::default(), mended: false, list_drawn: Default::default(), pots_drawn: Default::default() }
        };
        let of = |play: &Play, k: u32| play.sure_to_go_down(play.stage(k).as_ref());
        // three by the file: the first of a group goes up, or plays for it; of the last group nobody does
        let german = play(r#"{"playoff_up": 1, "relegated": 3}"#, r#"{"type": "league", "stage": 0, "phase": 0, "places": {"direct": 1, "relegated": 3}}, {"type": "league", "stage": 1, "phase": 0, "places": {"relegated": 3}}"#);
        assert_eq!((german.sure_to_go_down(None), of(&german, 0), of(&german, 1)), (2, 2, 3));
        // a season that ends in two tables: who goes up is in the other one
        let belgian = play("{}", r#"{"type": "league", "stage": 0, "phase": 1, "decides": "places", "places": {"direct": 1}}, {"type": "league", "stage": 1, "phase": 1, "decides": "places", "places": {"relegated": 2}}"#);
        assert_eq!((of(&belgian, 0), of(&belgian, 1)), (0, 1));
    }

    /// The best of the groups of a cup are the ones of its last groups, whatever comes before and after them.
    #[test]
    fn the_last_groups_of_a_cup() {
        let of = |stages: &[&str]| play(&stages.iter().map(|s| format!("{{{s}}}")).collect::<Vec<_>>()).last_groups();
        let (first, groups, ties) = (r#""type": "knockout", "stage": -1"#, r#""type": "groups", "stage": [0, 3], "count": 4"#, r#""type": "knockout", "stage": 6"#);
        assert_eq!(of(&[first, groups, ties]), [0, 1, 2, 3]);
        assert_eq!(of(&[first, groups, r#""type": "groups", "stage": [4, 5], "count": 2"#, ties]), [4, 5]);
        assert_eq!(of(&[first]), [0; 0]);
    }

    /// The finalists have their places before the clubs of the match for the third place, listed before the final or after it.
    #[test]
    fn the_final_before_the_third_place() {
        let semi = r#"{"type": "knockout", "stage": 0, "phase": 1, "sides": ["table:4", "table:1", "table:3", "table:2"]}"#.to_string();
        let third = |k: u32| format!(r#"{{"type": "knockout", "stage": {k}, "phase": 2, "sides": ["stage:0:3", "stage:0:4"]}}"#);
        let last = |k: u32| format!(r#"{{"type": "knockout", "stage": {k}, "phase": 2, "decides": "title", "sides": ["stage:0:1", "stage:0:2"]}}"#);
        let places = |stages: &[String]| play(stages).by_how_far().iter().map(|s| (s.phase().unwrap(), s.k)).collect::<Vec<_>>();
        assert_eq!(places(&[semi.clone(), third(1), last(2)]), [(2, 2), (1, 0), (2, 1)]);
        assert_eq!(places(&[semi, last(1), third(2)]), [(2, 1), (1, 0), (2, 2)]);
    }

    /// The stages on the way to the title: the semi-finals and the final, and not the match for the 3rd place; the winner of a half and the
    /// table of the year against each other; none of the ones for a place in Europe.
    #[test]
    fn the_way_to_the_title() {
        let of = |stages: &[(&str, &str, &str)]| {
            let stage = |(k, (kind, decides, sides)): (usize, &(&str, &str, &str))| format!(r#"{{"type": "{kind}", "stage": {k}, "decides": {decides}, "sides": [{sides}]}}"#);
            let play = play(&stages.iter().enumerate().map(stage).collect::<Vec<_>>());
            (0..stages.len()).map(|k| play.stage(k as u32).unwrap().toward_the_title()).collect::<Vec<_>>()
        };
        let (none, title) = ("null", r#""title""#);
        assert_eq!(of(&[("knockout", none, r#""table:4", "table:1", "table:3", "table:2""#), ("knockout", none, r#""stage:0:3", "stage:0:4""#), ("knockout", title, r#""stage:0:1", "stage:0:2""#)]), [true, false, true]);
        assert_eq!(of(&[("league", none, ""), ("league", none, ""), ("knockout", none, r#""stage:0:1", "stage:1:1""#), ("knockout", none, r#""table:1", "stage:1:1""#), ("knockout", title, r#""stage:3:1", "table:1""#)]), [false, true, false, true, true]);
        assert_eq!(of(&[("knockout", none, r#""table:5", "table:6""#), ("knockout", none, r#""stage:0:1", "table:4""#)]), [false, false]);
    }

    /// A place for the first of some clubs that has none: the others of the stage have theirs first, wherever they are listed, and who
    /// is left out does not take it.
    #[test]
    fn a_place_kept_for_the_first_without_one() {
        let (mut object, mut rows) = (vec![0u8; LEAGUE_OBJECT_SIZE as u32 as usize], vec![0u8; (6 * league_table_row::SIZE) as usize]);
        let league = League(object.as_mut_ptr() as u32);
        let clubs = |sides: &str| {
            let play = play(&[format!(r#"{{"type": "knockout", "stage": 0, "sides": [{sides}]}}"#)]);
            let stage = play.stage(0).unwrap();
            let named = unsafe { stage.named(league, stage.sides().arr(), false) };
            (named, stage.words().len())
        };
        unsafe {
            league.set_comp_type(comp_type::LEAGUE);
            league.set_table(rows.as_mut_ptr() as u32);
            league.set_club_count(6);
            (0..6).for_each(|k| write_usize(league.table() + k * league_table_row::SIZE, 101 + k));
        }
        assert_eq!(clubs(r#"{"first_of": ["table:1", "table:3", "table:4", "table:5"], "without": ["table:1"]}, "table:3""#), (Ok(vec![104, 103]), 6));
        assert_eq!(clubs(r#"{"first_of": ["table:2", "table:3"]}, {"first_of": ["table:2", "table:3"]}"#).0, Ok(vec![102, 103]));
        assert!(clubs(r#""table:2", {"first_of": ["table:2"]}"#).0.is_err());
        let same = |sides: &str| {
            let play = play(&[format!(r#"{{"type": "knockout", "stage": 0, "skip_if_same_winner": true, "sides": [{sides}]}}"#)]);
            let club = unsafe { play.stage(0).unwrap().same_winner(league) };
            club
        };
        assert_eq!([same(r#""table:2", "table:2""#), same(r#""table:1", "table:2""#), same("")], [Some(102), None, None]);
    }

    /// The points compared are the ones of the stretch of the season that both sides are of, and so are the tie-breaks.
    #[test]
    fn the_points_of_a_stretch() {
        let mut objects = [vec![0u8; LEAGUE_OBJECT_SIZE as u32 as usize], vec![0u8; LEAGUE_OBJECT_SIZE as u32 as usize]];
        let mut rows = [vec![0u8; (2 * league_table_row::SIZE) as usize], vec![0u8; (2 * league_table_row::SIZE) as usize]];
        let [league, stretch] = objects.each_mut().map(|o| League(o.as_mut_ptr() as u32));
        let [first, second] = rows.each_mut().map(|r| r.as_mut_ptr() as u32);
        let stages = [stretch.addr()];
        let of = |member: &str| play(&[r#"{"type": "league", "stage": 0, "rounds_from_main": [1, 2]}"#.to_string(), format!(r#"{{"type": "knockout", "stage": 1, "sides": ["stage:0:1", "stage:0:2"]{member}}}"#)]);
        let play = of(r#", "within_points": 0"#);
        let final_ = play.stage(1).unwrap();
        let clubs = [101u32, 102].map(|id| { let mut c = vec![0u8; club::SIZE as usize]; c[..4].copy_from_slice(&id.to_le_bytes()); c });
        let club = [0, 1].map(|k: u32| clubs[k as usize].as_ptr() as u32);
        unsafe {
            for (table, rows, points) in [(league, first, [40, 35]), (stretch, second, [20, 20])] {
                table.set_comp_type(comp_type::LEAGUE);
                table.set_table(rows);
                table.set_club_count(2);
                for k in 0..2 {
                    write_usize(table.table() + k * league_table_row::SIZE, club[k as usize]);
                    write_i16(table.table() + k * league_table_row::SIZE + league_table_row::POINTS, points[k as usize]);
                }
            }
            league.set_stages(stages.as_ptr() as u32);
            league.set_stage_count(2);
            league.set_current_stage(0);
            assert_eq!(club.map(|club| final_.points(league, club)), [Some(20), Some(20)]);
            // level on points there, and the second scored more
            write_u32(stretch.addr() + league::TIEBREAKS, 1 + cm0102_central::rules::TIEBREAKS.iter().position(|w| *w == "goals_for").unwrap() as u32);
            write_i16(second + league_table_row::SIZE + league_table_row::GOALS_FOR, 3);
            let apart = |member: &str| of(member).stage(1).unwrap().too_far_apart(league, &club).is_some();
            assert_eq!([r#", "within_points": 0"#, r#", "level": "all""#, r#", "within_points": 0, "level": "goals_for""#, r#", "level": "points""#, ""].map(apart), [false, true, true, false, false]);
            let table = |names: &[&str]| final_.table_of(league, names).map(|t| t.addr());
            assert_eq!([table(&["stage:0:2"]), table(&["stage:0:1", "table:1"]), table(&["stage:0:1", "stage:1:1"]), table(&[])], [Some(stretch.addr()), None, None, None]);
        }
    }

    /// In a table with few clubs nobody both goes up and down.
    #[test]
    fn the_bands_of_a_short_table() {
        let of = |bands, clubs| central_league::that_fit(bands, clubs);
        assert_eq!((of([3, 0, 0, 4], 6), of([2, 1, 1, 3], 5), of([2, 2, 1, 3], 12), of([3, 0, 1, 2], 2)), ([3, 0, 0, 3], [2, 1, 0, 2], [2, 2, 1, 3], [3, 0, 0, 0]));
    }

    /// The campaign: the points of the season's table and of the stages after it, but for the ones it leaves out.
    #[test]
    fn a_campaign_without_a_stage() {
        let mut objects = [vec![0u8; LEAGUE_OBJECT_SIZE as u32 as usize], vec![0u8; LEAGUE_OBJECT_SIZE as u32 as usize]];
        let mut rows = [vec![0u8; (2 * league_table_row::SIZE) as usize], vec![0u8; (2 * league_table_row::SIZE) as usize]];
        let [league, groups] = objects.each_mut().map(|o| League(o.as_mut_ptr() as u32));
        let [first, second] = rows.each_mut().map(|r| r.as_mut_ptr() as u32);
        let stages = [groups.addr()];
        let play = play(&[r#"{"type": "league", "stage": 0, "phase": 1, "rounds": []}"#.to_string(), r#"{"type": "knockout", "stage": 1, "sides": ["stage:0:1", "stage:0:2"]}"#.to_string()]);
        let semi = play.stage(1).unwrap();
        unsafe {
            for (table, rows, points) in [(league, first, [40, 35]), (groups, second, [2, 9])] {
                table.set_comp_type(comp_type::LEAGUE);
                table.set_table(rows);
                table.set_club_count(2);
                for k in 0..2 {
                    write_usize(table.table() + k * league_table_row::SIZE, 101 + k);
                    write_i16(table.table() + k * league_table_row::SIZE + league_table_row::POINTS, points[k as usize]);
                }
            }
            league.set_stages(stages.as_ptr() as u32);
            league.set_stage_count(2);
            league.set_current_stage(0);
            let points = |without: &[i64]| [101, 102].map(|club| semi.record(league, club, without)[0]);
            assert_eq!([points(&[]), points(&[-1]), points(&[0]), points(&[-1, 0])], [[42, 44], [2, 9], [40, 35], [0, 0]]);
        }
        let read = |text: &str| Campaign::read(&Json::parse(text).unwrap());
        assert!(matches!(read(r#"{"by": "campaign", "without": [-1, 3]}"#), Some(Campaign::Points(without)) if without == [-1, 3]));
        assert!(matches!((read("\"campaign\""), read("\"places\""), read("[1, 2]")), (Some(Campaign::Points(w)), Some(Campaign::Places), None) if w.is_empty()));
    }

    /// The best of groups of different sizes: 12 points of 6 matches are less than 13 of 8 in all, and more a match.
    #[test]
    fn the_best_of_the_groups() {
        let (six, eight, level) = (([12, 9, 4], 6), ([13, 20, 5], 8), ([13, 9, 9], 8));
        let better = |by: &str, a: ([i32; 3], u8), b: ([i32; 3], u8)| worth(by, a.0, a.1) < worth(by, b.0, b.1);
        assert_eq!([better("", six, eight), better("points", six, eight), better("average", six, eight)], [false, false, true]);
        assert_eq!([better("", eight, level), better("average", eight, level), better("points", eight, level)], [true, true, false]);
        assert_eq!(worth("average", [0; 3], 0), worth("", [0; 3], 0), "before the first match");
    }

    /// Extra time for clubs level on points alone, with the shoot-out of the round; the one with more points goes through otherwise,
    /// at home or away. The other rules stay (0x4: no away goals).
    #[test]
    fn extra_time_by_the_points() {
        assert_eq!([(60, 60), (61, 60), (59, 60)].map(|(home, away)| rules_by_points(0x804, home, away)), [0x7, 0x804, 0x1004]);
        assert_eq!([(1, 1), (0, 1)].map(|(home, away)| rules_by_points(0x1022, home, away)), [0x22, 0x1000]);
    }

    /// The champion of a season that ends in tables, with parallel groups before them or not: the first of the first one, unless it
    /// goes to a play-off or another stage has the title. And how many go up from a stage for the title.
    #[test]
    fn the_champion_of_the_last_tables() {
        let mut object = vec![0u8; LEAGUE_OBJECT_SIZE as u32 as usize];
        let league = League(object.as_mut_ptr() as u32);
        unsafe { league.set_comp_type(comp_type::LEAGUE) };
        let stage = |k: usize, kind: &str, phase: i32, decides: &str, places: &str| format!(r#"{{"type": "{kind}", "stage": {k}, "phase": {phase}, "decides": "{decides}", "places": {{{places}}}}}"#);
        let crowned = |stages: &[String]| { let play = play(stages); (0..stages.len()).filter(|k| play.stage(*k as u32).is_some_and(|s| unsafe { s.crowns(league) })).collect::<Vec<_>>() };
        let (group, last) = (stage(0, "league", 0, "places", ""), |k: u32, places: &str| stage(k as usize, "league", 1, "places", places));
        assert_eq!(crowned(&[group.clone(), last(1, ""), last(2, r#""relegated": 2"#)]), [1]);
        assert_eq!(crowned(&[last(0, r#""direct": 1, "playoff_up": 2"#), last(1, "")]), [0]);
        assert_eq!(crowned(&[group.clone(), last(1, r#""playoff_up": 8"#), last(2, "")]), [0; 0]);
        assert_eq!(crowned(&[last(0, ""), stage(1, "knockout", 2, "title", "")]), [0; 0]);
        let up = |kind: &str, places: &str| play(&[stage(0, kind, 1, "title", places)]).stage(0).unwrap().goes_up();
        assert_eq!([up("league", r#""direct": 4"#), up("knockout", r#""direct": 4"#), up("league", ""), up("knockout", r#""direct": 1"#)], [4, 2, 0, 1]);
    }

    /// A season without one of the stages steps over it: the ones after it are named by their numbers all the same, and take the next
    /// places in the game's object.
    #[test]
    fn a_season_without_a_stage() {
        let mut play = play(&[r#"{"type": "league", "stage": 0}"#, r#"{"type": "knockout", "stage": 1, "made": false}"#, r#"{"type": "knockout", "stage": 2, "sides": ["stage:0:1", "stage:0:2"], "label_base": 1000}"#,
            r#"{"type": "knockout", "stage": 4, "decides": "title", "sides": ["stage:2:1", "table:1"]}"#].map(String::from));
        play.season.stages = cm0102_central::season::numbered(&play.file, &play.season);
        assert!(play.stage_count() == 3 && play.stage(3).is_none());
        let of = |k: u32| { let s = play.stage(k).unwrap(); (s.k, s.in_file, s.phase(), s.toward_the_title()) };
        assert_eq!([0, 1, 2].map(of), [(0, 0, Some(1), true), (1, 2, Some(2), true), (2, 4, Some(3), true)]);
        assert_eq!(play.stage(1).unwrap().label(), 1002);
    }

    /// A table of three where the second drew with the first and beat the last: what it did against the first two is that draw.
    #[test]
    fn a_record_against_the_first_of_the_table() {
        let mut object = vec![0u8; LEAGUE_OBJECT_SIZE as u32 as usize];
        let mut rows = vec![0u8; (3 * league_table_row::SIZE) as usize];
        let mut met = vec![0u8; 3 * 28];
        unsafe {
            let (table, at, with) = (League(object.as_mut_ptr() as u32), rows.as_mut_ptr() as u32, met.as_mut_ptr() as u32);
            write_u8(table.addr() + league::COMP_TYPE, comp_type::LEAGUE);
            table.set_table(at);
            table.set_club_count(3);
            for k in 0..3 {
                write_usize(at + k * league_table_row::SIZE, 100 + k);
                write_usize(at + k * league_table_row::SIZE + league_table_row::H2H_ENTRIES, with + 28 * k);
            }
            let row = at + league_table_row::SIZE;
            for (field, n) in [(league_table_row::POINTS, 4), (league_table_row::GOALS_FOR, 6), (league_table_row::GOALS_AGAINST, 1)] {
                write_i16(row + field, n);
            }
            for (n, (rival, points, scored, taken)) in [(100, 1, 1, 1), (102, 3, 5, 0)].into_iter().enumerate() {
                let e = with + 28 + ((14 * n) as u32);
                write_usize(e, rival);
                for (field, v) in [(h2h_entry::POINTS, points), (h2h_entry::GOALS_FOR, scored), (h2h_entry::GOALS_AGAINST, taken)] {
                    write_i16(e + field, v);
                }
            }
            assert_eq!([None, Some(3), Some(2)].map(|first| record_of(&[table], row, first)), [[4, 6, 1], [4, 6, 1], [1, 1, 1]]);
            write_usize(row + league_table_row::H2H_ENTRIES, 0);
            assert_eq!(record_of(&[table], row, Some(2)), [4, 6, 1], "a table that does not keep them");
        }
    }
}
