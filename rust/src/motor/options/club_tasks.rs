//! What the scouts and the agents of the club have under way: each task with the day it comes back, kept in the save and
//! gone through at the turn of the day; and the letters they bring, kept as they were written for as long as their news is
//! in an inbox (what is read months later is what was seen then).
use super::opt_club::{day_json, human_clubs, inbox, is_human, json_day, keep, post_to, recall, today, Button, Item, Listed, News, Said};
use super::*;
use cm0102_central::json::{object, Json};
use cm0102_central::rounds::Day;

/// Something on its way.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Task {
    /// What it is: one of `ANSWERS`. It is in the saves: never given to another.
    pub(crate) what: &'static str,
    pub(crate) club: i32,
    pub(crate) manager: i32,
    /// Who does it: a scout, or an agent by his number.
    pub(crate) by: i32,
    pub(crate) player: i32,
    pub(crate) asked: Day,
    pub(crate) due: Day,
    /// What else it has to know.
    pub(crate) more: Json,
}

/// What each task does on its day.
const ANSWERS: &[(&str, unsafe fn(&Task))] = &[(opt_club_scouts::WATCH, opt_club_scouts::back), (opt_club_agents::OFFER, opt_club_agents::offer), (opt_club_agents::LETTER, opt_club_agents::letter),
    (opt_club_agents::SHARE, opt_club_agents::share_over), (opt_club_agents_more::OFFERED, opt_club_agents_more::offered), (opt_club_agents_more::QUIET, |_| ()),
    (opt_club_agents_more::LOAN_CLUB, opt_club_agents_more::loan_club), (opt_club_agents_more::LOAN_LETTER, opt_club_agents_more::loan_letter)];

/// The number the chosen value of an option is.
pub(crate) fn number(key: &str) -> i64 {
    let k = option_index(key);
    options()[k as usize].choices[option_value(k) as u32 as usize].parse().unwrap_or(0)
}

const TASKS: &str = "tasks";
const LETTERS: &str = "letters";

impl Task {
    fn json(&self) -> Json {
        object([("what", self.what.into()), ("club", (self.club as i64).into()), ("manager", (self.manager as i64).into()), ("by", (self.by as i64).into()),
            ("player", (self.player as i64).into()), ("asked", day_json(self.asked)), ("due", day_json(self.due)), ("more", self.more.clone())])
    }

    /// `None` for one this version does not know: it stays in the save as it is.
    fn read(v: &Json) -> Option<Task> {
        let what = ANSWERS.iter().find(|a| v.get("what").str() == Some(a.0))?.0;
        let n = |member: &str| v.get(member).int().map(|n| n as i32);
        Some(Task { what, club: n("club")?, manager: n("manager")?, by: n("by")?, player: n("player")?, asked: json_day(v.get("asked"))?, due: json_day(v.get("due"))?,
            more: v.get("more").clone() })
    }

    /// The club of the task, while who asked for it still manages it.
    pub(crate) unsafe fn own_club(&self) -> Option<Club> {
        let club = club_at(self.club as i32);
        (!club.is_null() && is_human(club) && read_i32(club.manager().addr()) == self.manager).then_some(club)
    }
}

/// What is under way, in the order it was asked for.
pub(crate) fn tasks() -> Vec<Task> {
    recall(TASKS, |all| all.arr().iter().filter_map(Task::read).collect())
}

/// The ones about a player (asked for every player a club looks at: the others are not read).
pub(crate) fn tasks_about(player: i32) -> Vec<Task> {
    thread_local!(static PLAYERS: core::cell::RefCell<Listed> = const { core::cell::RefCell::new(Listed::new()) });
    if !PLAYERS.with_borrow_mut(|of| of.has(TASKS, "player", player)) {
        return Vec::new();
    }
    recall(TASKS, |all| all.arr().iter().filter(|v| v.get("player").int() == Some(player as i64)).filter_map(Task::read).collect())
}

pub(crate) fn add(task: &Task) {
    let mut all = recall(TASKS, |all| all.arr().to_vec());
    all.push(task.json());
    keep(TASKS, all.into());
}

/// Takes the tasks `gone` says out of what is under way, and gives them.
pub(crate) fn take(gone: impl Fn(&Task) -> bool) -> Vec<Task> {
    let mut taken = Vec::new();
    let left: Vec<Json> = recall(TASKS, |all| all.arr().iter().filter(|v| match Task::read(v).filter(&gone) {
        Some(task) => { taken.push(task); false }
        None => true,
    }).cloned().collect());
    if !taken.is_empty() {
        keep(TASKS, if left.is_empty() { Json::Null } else { left.into() });
    }
    taken
}

/// The turn of the day.
pub(crate) unsafe fn day() {
    let today = today();
    for task in take(|t| t.due <= today) {
        ANSWERS.iter().filter(|a| a.0 == task.what).for_each(|a| (a.1)(&task));
    }
    if crate::win::ambiente("CM_CLUB_TEST") {
        by_itself();
    }
}

/// For the tests (`CM_CLUB_TEST=1`): the career that plays itself has nobody to click, so its club sends the scouts who are
/// free, and on the first of each month hires an agent and keeps its team under a name.
unsafe fn by_itself() {
    if today().date().0 == 1 {
        opt_club_youth::a_club_to_test();
    }
    for (manager, club) in human_clubs() {
        opt_club_scouts::by_itself(manager, club);
        if today().date().0 == 1 {
            opt_club_agents::by_itself(manager, club);
            opt_club_squad::by_itself(club, today().date().1 as i32);
            opt_difficulty::by_itself(club);
            opt_club_agents_more::by_itself(manager, club);
            opt_club_youth::by_itself(manager, club);
            opt_club_partner::by_itself(manager, club);
        }
    }
}

/// A word of a letter that opens a screen.
#[derive(Clone, Copy)]
pub(crate) enum Link {
    Person(i32),
    Club(i32),
}

/// The kinds of link of the game (`menubar_handle_object_link`): a profile, a club.
const PROFILE: u32 = 0x7d7;
const SQUAD: u32 = 0x7d5;

/// The news of a letter; its number is the letter's.
pub(crate) static LETTER: News = News { kind: 20, said: letter, button: |_| Button::None, by_itself: |_, _| () };

/// Writes the club's manager a letter.
pub(crate) unsafe fn write(club: Club, title: &str, text: &str, links: &[(String, Link)]) {
    if is_human(club) {
        write_to(club.manager(), title, text, links);
    }
}

/// Writes a human manager a letter.
pub(crate) unsafe fn write_to(manager: Staff, title: &str, text: &str, links: &[(String, Link)]) {
    let managers = (0..16).filter_map(|k| active_human_manager(k)).map(Staff);
    let held: Vec<i64> = managers.flat_map(|m| inbox(m, &LETTER)).map(|item| item.number(0) as i64).collect();
    let mut all: Vec<Json> = recall(LETTERS, |all| all.arr().iter().filter(|l| l.get("n").int().is_some_and(|n| held.contains(&n))).cloned().collect());
    let n = all.iter().filter_map(|l| l.get("n").int()).max().unwrap_or(0) + 1;
    let links = links.iter().filter(|(words, _)| !words.is_empty()).map(|(words, link)| match *link {
        Link::Person(id) => object([("words", words.as_str().into()), ("person", (id as i64).into())]),
        Link::Club(id) => object([("words", words.as_str().into()), ("club", (id as i64).into())]),
    });
    all.push(object([("n", n.into()), ("title", title.into()), ("text", text.into()), ("links", links.collect::<Vec<_>>().into())]));
    keep(LETTERS, all.into());
    post_to(&LETTER, manager, &[n as i32]);
}

unsafe fn letter(item: Item, body: bool) -> Said {
    let n = item.number(0) as i64;
    recall(LETTERS, |all| {
        let Some(letter) = all.arr().iter().find(|l| l.get("n").int() == Some(n)) else { return Said::default() };
        let text = letter.get(if body { "text" } else { "title" }).str().unwrap_or_default().to_string();
        let link = |l: &Json| {
            let id = |member: &str| l.get(member).int().map(|id| id as i32);
            let to = id("person").map(|p| (PROFILE, staff_at(p).addr())).or(id("club").map(|c| (SQUAD, club_at(c).addr())))?;
            Some((l.get("words").str()?.to_string(), to.0, to.1))
        };
        // (the headline is a button as it is)
        Said { links: letter.get("links").arr().iter().filter_map(link).filter(|l| body && text.contains(&l.0)).collect(), text }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_goes_to_the_save_and_back() {
        let day = Day::new(28, 2, 2004);
        let task = Task { what: opt_club_scouts::WATCH, club: 12, manager: 30_001, by: 77, player: 5, asked: day, due: day.plus(2), more: Json::Null };
        assert_eq!(Task::read(&Json::parse(&task.json().text()).unwrap()), Some(task.clone()));
        assert_eq!(task.due.date(), (1, 3, 2004), "a leap year has its 29 February");
        // one of a later version is not ours to run
        assert_eq!(Task::read(&Json::parse(r#"{"what": "later", "club": 1}"#).unwrap()), None);
    }
}
