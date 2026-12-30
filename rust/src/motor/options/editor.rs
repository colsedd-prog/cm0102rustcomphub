//! The editor of the game (docs/IN_GAME_EDITOR.md): with the career going on, what the screens of a player and of a squad show
//! becomes fields (`opt_editor_fields`, `opt_editor_screen`, `opt_editor_squad`). What is typed is a draft and counts with "Confirm"
//! alone; what counted is written down in the career and can be undone. The switch is in the Game Settings box and is of this computer,
//! not of a career. Turned off, nothing here shows, writes or draws a number; who has his attributes frozen keeps them.
use super::opt_club::{day_json, json_day, keep, recall, spelled, today, tr};
use super::opt_editor_fields::*;
use super::*;
use cm0102_central::database::bytes;
use cm0102_central::json::object;
use cm0102_central::rounds::Day;
use std::sync::MutexGuard;

// The switch.

/// The key in `options.cfg`. It is no option of the screens: it is of this computer, as the size of the screen is, and a save does not
/// have it.
pub(crate) const KEY: &str = "editor";
/// Its item in the Game Settings box, whose value is 1 for on.
pub(crate) const ID_SWITCH: u32 = 0x6d;

const NOT_READ: u32 = 2;
static SWITCH: AtomicU32 = AtomicU32::new(NOT_READ);
/// What was chosen in the box and waits for its OK, plus one.
static CHOSEN: AtomicU32 = AtomicU32::new(0);

/// The switch in the text of an `options.cfg`.
pub(crate) fn in_text(text: &str) -> Option<bool> {
    let value = lines_of(text).find(|(key, ..)| key.eq_ignore_ascii_case(KEY))?.1.to_lowercase();
    match value.as_str() {
        "1" | "on" | "ligado" => Some(true),
        "0" | "off" | "desligado" => Some(false),
        _ => None,
    }
}

/// The end of an `options.cfg`, with it.
pub(crate) fn section(on: bool) -> String {
    format!("\r\n\r\n# Editor dentro do jogo / Editor in the game\r\n# 0 = Desligado / Off, 1 = Ligado / On\r\n{KEY} = {}\r\n", on as u32)
}

pub(crate) fn on() -> bool {
    if SWITCH.load(Relaxed) == NOT_READ {
        SWITCH.store(options_text().and_then(|text| in_text(&text)).unwrap_or(false) as u32, Relaxed);
    }
    SWITCH.load(Relaxed) == 1
}

/// The Game Settings box is opening, or the switch was clicked in it.
pub(crate) fn choose(on: Option<bool>) {
    CHOSEN.store(on.map_or(0, |on| on as u32 + 1), Relaxed);
}

/// The OK of the box: the switch as it was left, when it was touched.
pub(crate) fn confirm_switch() -> Option<bool> {
    let on = CHOSEN.swap(0, Relaxed).checked_sub(1)? == 1;
    SWITCH.store(on as u32, Relaxed);
    if !on {
        end();
    }
    Some(on)
}

/// Its row in the Game Settings box, as the game draws its own (`settings_toggle`).
pub(crate) unsafe fn settings_row(area: u32, row: u32) {
    let say = |words: &str| copy_text(SETUP_TEXT as *mut u8, bytes(words).as_ptr());
    say(" Editor");
    exe::screenmanager_add_area_text(SCREEN_MANAGER, area, 0, row, 1, 0, 1, 3, setup_colour(G_GUI_COLOUR_SILVER), SETUP_TEXT);
    let now = CHOSEN.load(Relaxed).checked_sub(1).map_or(on(), |on| on == 1);
    let (option, yellow) = (setup_colour(G_SETTINGS_OPTION_COLOUR), setup_colour(G_GUI_COLOUR_YELLOW));
    for (column, value, words) in [(1, false, tr("No", "Não")), (2, true, tr("Yes", "Sim"))] {
        say(words);
        if value == now {
            exe::screenmanager_add_area_text(SCREEN_MANAGER, area, column, row, 0x221, yellow, 0xc, 2, yellow, SETUP_TEXT);
        } else {
            exe::screenmanager_add_area_button(SCREEN_MANAGER, area, column, row, 1, 0, 0xc, 2, option, SETUP_TEXT, ID_SWITCH, value as u32);
        }
    }
}

/// Whether anything may be edited now: in a career, with no match going on nor a game over a network.
pub(crate) unsafe fn may_edit() -> bool {
    read_u32(G_INTERACTIVE_MODE_FLAG) != 0 && read_usize(G_MATCH_DAY) == 0 && read_u32(G_MATCH_DAY_PLAYING_FLAG) == 0 && read_u32(MENUBAR_NETWORK_GAME) == 0
}

/// Whether the editor has something to do with a person: a player or who works without playing, of the database; not one the game makes
/// up, a place left free, a human manager or one who retired.
pub(crate) unsafe fn is_editable(p: Staff) -> bool {
    !p.is_null() && (0..read_i32(G_STAFF_COUNT) - 16).contains(&read_i32(p.addr())) && p.classification() != 6 && (plays(p) || !p.non_player().is_null())
        && exe::player_regen_get_retirement_status(read_usize(G_PLAYER_REGEN), p) != 2
}

/// Whether he has the sheet of a player.
pub(crate) unsafe fn plays(p: Staff) -> bool {
    !p.player().is_null() && read_i32(p.player().addr()) < read_i32(G_PLAYER_DATA_COUNT)
}

pub(crate) unsafe fn id_of(p: Staff) -> i32 {
    read_i32(p.addr())
}

pub(crate) unsafe fn called(p: Staff) -> String {
    said_by(|out| _ = exe::database_format_staff_name(p, out, 200, 1))
}

/// Who plays for a club, in the order of its places.
pub(crate) unsafe fn squad_of(club: Club) -> Vec<Staff> {
    (0..50).map(|k| Staff(club.squad(k))).filter(|p| is_editable(*p) && plays(*p)).collect()
}

// What is being edited.

/// A value of the draft: whose (`whose`), of which field, what the screen showed before it, and the one that took it along, when it was not
/// typed itself.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Change {
    pub(crate) who: i32,
    pub(crate) field: u32,
    pub(crate) value: i64,
    pub(crate) was: String,
    pub(crate) because: Option<Cell>,
}

/// What is done to a person at a click.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Deed {
    Heal,
    Unban,
    Content,
    Freeze,
    Thaw,
    Reserves,
    FirstTeam,
    PlayOn,
}

/// (The screens know them by their places.)
pub(crate) const DEEDS: [Deed; 8] = [Deed::Heal, Deed::Unban, Deed::Content, Deed::Freeze, Deed::Thaw, Deed::Reserves, Deed::FirstTeam, Deed::PlayOn];

impl Deed {
    /// Its name in the save.
    fn key(self) -> &'static str {
        match self {
            Deed::Heal => "heal",
            Deed::Unban => "unban",
            Deed::Content => "content",
            Deed::Freeze => "freeze",
            Deed::Thaw => "thaw",
            Deed::Reserves => "reserves",
            Deed::FirstTeam => "first_team",
            Deed::PlayOn => "play_on",
        }
    }

    /// What it does, for a menu, and what it did, for the history.
    pub(crate) unsafe fn words(self, done: bool) -> &'static str {
        match (self, done) {
            (Deed::Heal, false) => tr("Heal the injury", "Curar a lesão"),
            (Deed::Heal, true) => tr("Injury healed", "Lesão curada"),
            (Deed::Unban, false) => tr("Lift the bans", "Tirar a suspensão"),
            (Deed::Unban, true) => tr("Bans lifted", "Suspensão retirada"),
            (Deed::Content, false) => tr("Clear the unhappiness", "Zerar a insatisfação"),
            (Deed::Content, true) => tr("Unhappiness cleared", "Insatisfação zerada"),
            (Deed::Freeze, false) => tr("Freeze the attributes", "Congelar os atributos"),
            (Deed::Freeze, true) => tr("Attributes frozen", "Atributos congelados"),
            (Deed::Thaw, false) => tr("Unfreeze the attributes", "Descongelar os atributos"),
            (Deed::Thaw, true) => tr("Attributes no longer frozen", "Atributos descongelados"),
            (Deed::Reserves, false) => tr("Send to the reserves", "Mandar para as reservas"),
            (Deed::Reserves, true) => tr("Sent to the reserves", "Mandado para as reservas"),
            (Deed::FirstTeam, false) => tr("Bring to the first team", "Trazer para o time principal"),
            (Deed::FirstTeam, true) => tr("Brought to the first team", "Trazido para o time principal"),
            (Deed::PlayOn, false) => tr("Call off the retirement", "Cancelar a aposentadoria"),
            (Deed::PlayOn, true) => tr("Retirement called off", "Aposentadoria cancelada"),
        }
    }

    /// Whether there is anything to do.
    pub(crate) unsafe fn applies(self, p: Staff) -> bool {
        match self {
            Deed::Heal | Deed::Unban | Deed::Content | Deed::Reserves | Deed::FirstTeam if !plays(p) => false,
            Deed::Heal => exe::injury_get_player_injury_status(read_usize(G_INJURY), p) != 0,
            Deed::Unban => !bans_of(p).is_empty(),
            Deed::Content => is_unhappy(p),
            Deed::Freeze => !is_frozen(id_of(p)),
            Deed::Thaw => is_frozen(id_of(p)),
            Deed::Reserves => matches!(place_in_the_squad(p), 2 | 4),
            Deed::FirstTeam => matches!(place_in_the_squad(p), 1 | 3),
            Deed::PlayOn => exe::player_regen_get_retirement_status(read_usize(G_PLAYER_REGEN), p) == 1 || exe::player_regen_is_retirement_pending(read_usize(G_PLAYER_REGEN), p) != 0,
        }
    }
}

/// Where he is at the club his contract is with (`get_squad_placement`): 1 and 3 with the reserves or the second team, 2 and 4 with the
/// first one, 0 when the club has no more than that or he is elsewhere.
unsafe fn place_in_the_squad(p: Staff) -> u8 {
    let (contracts, club) = (read_usize(G_CONTRACT_MANAGER), owner_of(terms_of(p)));
    if club.is_null() || exe::contract_manager_get_loan_contract(contracts, p) != 0 { 0 } else { exe::contract_manager_get_squad_placement(contracts, p, club) }
}

/// A cell of the screen: a field of somebody.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Cell {
    pub(crate) who: i32,
    pub(crate) field: u32,
}

/// The editor at work on a screen.
#[derive(Clone, Default)]
pub(crate) struct Session {
    /// The screen it began on: a player's or a club's.
    pub(crate) person: Option<i32>,
    pub(crate) club: Option<i32>,
    /// The player whose screen was opened from the club's.
    pub(crate) visiting: Option<i32>,
    /// The page of those with everything, in the place of the screen's own.
    pub(crate) everything: Option<u32>,
    pub(crate) draft: Vec<Change>,
    pub(crate) deeds: Vec<(i32, Deed)>,
    /// The field that is being typed, or whose list is open.
    pub(crate) chosen: Option<Cell>,
    pub(crate) marked: Vec<i32>,
    /// What to tell in the line of help, in the place of what the field takes.
    pub(crate) said: String,
    /// On the squad: the group of the attributes no screen shows, and the players in the order they were in when it was drawn first.
    pub(crate) hidden: bool,
    pub(crate) order: (Vec<u32>, Vec<i32>),
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);

fn held() -> MutexGuard<'static, Option<Session>> {
    SESSION.lock().unwrap_or_else(|e| e.into_inner())
}

/// What is being edited, a copy: nothing of the game runs with it held.
pub(crate) fn session() -> Option<Session> {
    held().clone()
}

/// Changes it, when there is one.
pub(crate) fn with_session<T>(f: impl FnOnce(&mut Session) -> T) -> Option<T> {
    held().as_mut().map(f)
}

pub(crate) fn begin(session: Session) {
    *held() = Some(session);
}

pub(crate) fn end() {
    *held() = None;
    opt_editor_screen::no_fields(); // (some keys end a turn in the middle of a text)
}

/// Whether a player's screen, or a club's, is in edition.
pub(crate) fn editing_person(id: i32) -> bool {
    held().as_ref().is_some_and(|s| s.visiting.or(s.person) == Some(id))
}

pub(crate) fn editing_club(id: i32) -> bool {
    held().as_ref().is_some_and(|s| s.club == Some(id) && s.visiting.is_none())
}

impl Session {
    /// How many things wait for "Confirm".
    pub(crate) fn waiting(&self) -> u32 {
        ((self.draft.len() + self.deeds.len()) as u32)
    }

    pub(crate) fn change_of(&self, who: i32, field: u32) -> Option<&Change> {
        self.draft.iter().find(|c| c.who == who && c.field == field)
    }
}

/// The value of a field with the draft in it.
unsafe fn with_the_draft_in(draft: &[Change], who: i32, k: u32) -> i64 {
    draft.iter().find(|c| c.who == who && c.field == k).map_or_else(|| FIELDS[k as usize].now(whose(who)), |c| c.value)
}

/// Puts a value in a draft; one that is what there is already takes it out.
unsafe fn put(draft: &mut Vec<Change>, who: i32, k: u32, value: i64) {
    let (p, f) = (whose(who), &FIELDS[k as usize]);
    // (an attribute hangs on the ability and on whether he is a goalkeeper: with those in the draft, the same number is another)
    let on: &[&str] = match f.kind {
        Kind::Rating(_) | Kind::Hidden(_) => &["ability", "goalkeeper"],
        Kind::Craft(_) => &["work_ability"],
        Kind::Funds => &["bank_balance"],
        _ => &[],
    };
    let hangs = draft.iter().any(|c| c.who == who && on.contains(&FIELDS[c.field as usize].key));
    let was = draft.iter().position(|c| c.who == who && c.field == k).map(|at| draft.remove(at).was);
    if hangs || f.now(p) != value {
        let was = was.unwrap_or(f.shown(p));
        draft.push(Change { who, field: k, value, was, because: None });
    }
}

/// Puts one that another took along: it goes when that one is typed again or taken back.
unsafe fn put_with(draft: &mut Vec<Change>, cause: Cell, who: i32, k: u32, value: i64) {
    put(draft, who, k, value);
    if let Some(c) = draft.iter_mut().find(|c| c.who == who && c.field == k) {
        c.because = Some(cause);
    }
}

/// The value somebody typed or chose, with what cannot go without it: no ability goes over the potential, who plays behind the attack
/// plays a little in the middle, a clause has a fee, a shirt and a ground have one owner, who scored for his country played for it, and
/// nobody likes somebody twice nor likes and dislikes him.
pub(crate) unsafe fn change(draft: &mut Vec<Change>, who: i32, k: u32, value: i64) {
    let (p, cause) = (whose(who), Cell { who, field: k });
    // what this one had taken along is worked out again
    draft.retain(|c| c.because != Some(cause));
    // two fields one of a list writes at once: the last of them that was changed counts
    for (both, each) in BOTH {
        let each = each.map(field);
        if FIELDS[k as usize].key == both {
            draft.retain(|c| c.who != who || !each.contains(&c.field));
        } else if each.contains(&k) {
            if let Some(v) = draft.iter().position(|c| c.who == who && FIELDS[c.field as usize].key == both).map(|at| draft.remove(at).value) {
                put(draft, who, each[0], v >> 8);
                put(draft, who, each[1], v & 0xff);
            }
        }
    }
    let before = with_the_draft_in(draft, who, k);
    let value = if FIELDS[k as usize].key == "seats" { value.min(with_the_draft_in(draft, who, field("capacity"))) } else { value };
    put(draft, who, k, value);
    // the ones that cannot be over it, and under it
    let (under, over): (&[&str], &[&str]) = match FIELDS[k as usize].key {
        "capacity" => (&["seats"], &["expansion"]),
        "attendance" => (&["min_attendance"], &["max_attendance"]),
        "min_attendance" => (&[], &["attendance", "max_attendance"]),
        "max_attendance" => (&["min_attendance", "attendance"], &[]),
        _ => (&[], &[]),
    };
    for (at, is_under) in under.iter().map(|key| (field(key), true)).chain(over.iter().map(|key| (field(key), false))) {
        let now = with_the_draft_in(draft, who, at);
        if is_under && now > value || !is_under && now < value {
            put_with(draft, cause, who, at, value);
        }
    }
    if FIELDS[k as usize].key == "own_stadium" && value != 0 {
        let ground = Club(p.addr()).stadium();
        for club in (0..read_i32(G_CLUB_COUNT)).map(|id| club_at(id as i32)).filter(|c| c.addr() != p.addr() && !ground.is_null() && c.stadium() == ground && c.own_stadium() != 0) {
            put_with(draft, cause, number_of(k, Staff(club.addr())), k, 0);
        }
    }
    let other = |key: &str| (field(key), with_the_draft_in(draft, who, field(key)));
    let follows = match FIELDS[k as usize].key {
        "ability" => Some(other("potential")).filter(|(_, potential)| *potential < value).map(|(at, _)| (at, value)),
        "potential" => Some(other("ability")).filter(|(_, ability)| *ability > value).map(|(at, _)| (at, value)),
        "work_ability" => Some(other("work_potential")).filter(|(_, potential)| *potential < value).map(|(at, _)| (at, value)),
        "work_potential" => Some(other("work_ability")).filter(|(_, ability)| *ability > value).map(|(at, _)| (at, value)),
        "attacking_midfielder" if value >= PLAYS_THERE => Some(other("midfielder")).filter(|(_, m)| *m < value / 2).map(|(at, _)| (at, value / 2)),
        "goals" if value > 0 => Some(other("caps")).filter(|(_, caps)| *caps == 0).map(|(at, _)| (at, 1)),
        "caps" if value == 0 => Some(other("goals")).filter(|(_, goals)| *goals > 0).map(|(at, _)| (at, 0)),
        "clause" if value != 0 => Some(other("release_fee")).filter(|(_, fee)| *fee <= 0).map(|(at, _)| (at, (p.value() as i32 as i64).max(100_000))),
        // (a clause with no fee would let him go for anything, and a fee with no clause is of no use)
        "release_fee" if value == 0 => Some(other("clause")).filter(|(_, clause)| *clause != 0).map(|(at, _)| (at, 0)),
        "release_fee" => Some(other("clause")).filter(|(_, clause)| *clause == 0 && staff_contract_is_clause_allowed(p, owner_of(terms_of(p)), 1) != 0).map(|(at, _)| (at, 1 << 8)),
        _ => None,
    };
    if let Some((at, value)) = follows {
        put_with(draft, cause, who, at, value);
    }
    let same_kind = |f: &Field| matches!((FIELDS[k as usize].kind, f.kind), (Kind::Club, Kind::Club) | (Kind::Someone, Kind::Someone));
    for (other, _) in FIELDS.iter().enumerate().filter(|(other, f)| *other != (k as usize) && value >= 0 && of_a_club(*other as u32) == of_a_club(k) && same_kind(f)) {
        if with_the_draft_in(draft, who, other as u32) == value {
            put_with(draft, cause, who, other as u32, -1);
        }
    }
    let club = if matches!(FIELDS[k as usize].kind, Kind::Shirt) { shirt_of(p) } else { None };
    if let Some(club) = club {
        // who has it gets what he had, in the game or in the draft, or a free one
        let (worn, kept): (Vec<_>, Vec<_>) = team_mates(p, club).into_iter().partition(|(_, here)| *here);
        let worn: Vec<(i32, i64)> = worn.into_iter().map(|(q, _)| (id_of(q), with_the_draft_in(draft, id_of(q), k))).collect();
        let kept: Vec<i64> = kept.into_iter().map(|(q, _)| number_at_club(q, club)).collect();
        let is_free = |n: &i64| *n > 0 && *n != value && worn.iter().all(|(_, of)| of != n) && !kept.contains(n);
        let left = [FIELDS[k as usize].now(p), before].into_iter().chain(12..=50).chain(1..=11).find(is_free).unwrap_or(0);
        for (owner, _) in worn.iter().filter(|(_, n)| *n == value) {
            put_with(draft, cause, *owner, k, left);
        }
    }
}

/// The others who have a number at a club, its second team included, and whether they wear it now: who is lent keeps his for when he is back.
unsafe fn team_mates(p: Staff, club: Club) -> Vec<(Staff, bool)> {
    let second = Club(opt_club_youth::second_team(club, core::ptr::null_mut()));
    let mut all = squad_of(club);
    if !second.is_null() {
        all.extend(squad_of(second));
    }
    all.into_iter().filter(|q| *q != p).map(|q| (q, q.club_job() == club || !second.is_null() && q.club_job() == second)).collect()
}

/// A place of a player turned on or off, in the list of his position.
pub(crate) unsafe fn turn_place(draft: &mut Vec<Change>, who: i32, k: u32) {
    let his = with_the_draft_in(draft, who, k) >= PLAYS_THERE;
    change(draft, who, k, if his { NOT_HIS } else { HIS });
}

/// Whether a place is his, with the draft in it.
pub(crate) unsafe fn plays_there(draft: &[Change], who: i32, k: u32) -> bool {
    with_the_draft_in(draft, who, k) >= PLAYS_THERE
}

// The draft in the game.

/// Writes a draft; what was there, in the order it was written.
pub(super) unsafe fn write(draft: &[Change]) -> Vec<(Staff, u32, i64)> {
    let mut all: Vec<&Change> = draft.iter().collect();
    all.sort_by_key(|c| (c.who, c.field)); // (the abilities and the places before what hangs on them)
    all.into_iter().map(|c| {
        let (p, f) = (whose(c.who), &FIELDS[c.field as usize]);
        let was = f.kept(p);
        f.keep(p, f.to_keep(p, c.value));
        (p, c.field, was)
    }).collect()
}

/// Draws a screen with the draft in the game, so that its routines tell how everything is going to be, and takes it back.
pub(crate) unsafe fn with_the_draft<T>(draw: impl FnOnce() -> T) -> T {
    let draft = held().as_ref().map(|s| s.draft.clone()).unwrap_or_default();
    // what the game works out when it looks at somebody goes first: it is not to be worked out of the draft
    let mut people: Vec<i32> = draft.iter().map(|c| c.who).collect();
    people.sort_unstable();
    people.dedup();
    let people: Vec<Staff> = people.into_iter().filter(|who| *who >= 0).map(|who| staff_at(who as i32)).collect();
    people.iter().for_each(|p| up_to_date(*p));
    // (to name the position of who plays behind the attack and nowhere else, the game writes that he plays in the middle too)
    let (middle, plays): (_, Vec<Staff>) = (&FIELDS[field("midfielder") as usize], people.into_iter().filter(|p| plays(*p)).collect());
    let in_the_middle: Vec<i64> = plays.iter().map(|p| middle.kept(*p)).collect();
    let before = write(&draft);
    let result = draw();
    before.into_iter().rev().for_each(|(p, k, was)| FIELDS[k as usize].keep(p, was));
    plays.into_iter().zip(in_the_middle).for_each(|(p, was)| middle.keep(p, was));
    result
}

/// What the game leaves for when somebody is looked at: the training of the weeks and the rest of the days.
unsafe fn up_to_date(p: Staff) {
    if is_editable(p) && plays(p) {
        exe::training_manager_update_player_training(read_usize(G_TRAINING_MANAGER), p, 0);
        exe::injury_update_player_fitness(read_usize(G_INJURY), p);
    }
}

// What counts.

/// "Confirm": the draft and the deeds go to the game, with what has to follow them, and to the history.
pub(crate) unsafe fn apply(draft: &[Change], deeds: &[(i32, Deed)]) {
    let mut people: Vec<i32> = Vec::new();
    draft.iter().map(|c| c.who).chain(deeds.iter().map(|d| d.0)).for_each(|who| if !people.contains(&who) { people.push(who) });
    let batch = next_batch();
    for who in people {
        let (p, of_a_club) = (whose(who), who < 0);
        if !of_a_club && !is_editable(p) {
            continue;
        }
        let mut own: Vec<Change> = draft.iter().filter(|c| c.who == who).cloned().collect();
        own.sort_by_key(|c| c.field);
        let changed: Vec<u32> = own.iter().map(|c| c.field).collect();
        let before = if of_a_club {
            (0, 0)
        } else {
            up_to_date(p);
            before_a_change(p, &changed)
        };
        let was: Vec<String> = own.iter().map(|c| FIELDS[c.field as usize].shown(p)).collect();
        let kept = write(&own);
        let (mut fields, mut said, mut done) = (Vec::new(), Vec::new(), Vec::new());
        for ((_, k, from), was) in kept.into_iter().zip(was) {
            let f = &FIELDS[k as usize];
            fields.push(object([("field", f.key.into()), ("from", from.into()), ("to", f.kept(p).into())]));
            said.push(format!("{}: {was} {} {}", f.name(false), tr("to", "para"), f.shown(p)));
        }
        if of_a_club {
            let club = Club(p.addr());
            if let Some(crisis) = after_a_club(club, &changed) {
                done.push(object([("deed", "crisis".into()), ("data", crisis)]));
            }
            if let Some(funds) = own.iter().find(|c| matches!(FIELDS[c.field as usize].kind, Kind::Funds)) {
                write(core::slice::from_ref(funds)); // (the wages were worked out again, and it hangs on them)
                let f = &FIELDS[funds.field as usize];
                fields.iter_mut().filter(|of| of.get("field").str() == Some(f.key)).for_each(|of| _ = of.set("to", f.kept(p)));
            }
            write_the_entry(batch, who, club_called(club), Json::Null, said, fields, done);
            continue;
        }
        after_a_change(p, &changed, before);
        let mut asked: Vec<Deed> = deeds.iter().filter(|d| d.0 == who).map(|d| d.1).collect();
        if is_evened_out(p, &changed) && !asked.contains(&Deed::Thaw) && !asked.contains(&Deed::Freeze) {
            asked.push(Deed::Freeze);
        }
        for deed in asked.iter().filter(|d| d.applies(p)) {
            let data = carry_out(p, *deed);
            done.push(object([("deed", deed.key().into()), ("data", data.into())]));
            said.push(deed.words(true).to_string());
        }
        if said.is_empty() {
            continue;
        }
        if is_frozen(who) {
            freeze(p);
        }
        write_the_entry(batch, who, called(p), contract_mark(p), said, fields, done);
    }
}

/// The number of a "Confirm": what it did is undone together.
pub(super) fn next_batch() -> i64 {
    history().last().map_or(0, |e| e.get("batch").int().unwrap_or(0)) + 1
}

/// An entry of the history: what counted for one person or one club.
pub(super) unsafe fn write_the_entry(batch: i64, who: i32, name: String, contract: Json, said: Vec<String>, fields: Vec<Json>, deeds: Vec<Json>) {
    linha(&format!("editor: {name} ({who}): {}", said.join("; ")));
    write_u32(G_GAME_UNSAVED_CHANGES_FLAG, 1);
    let said: Vec<Json> = said.into_iter().map(Json::from).collect();
    let born = if who < 0 { Json::Null } else { read_born(whose(who)).unwrap_or(0).into() };
    write_down(object([("batch", batch.into()), ("day", day_json(today())), ("who", (who as i64).into()), ("born", born), ("name", name.into()), ("contract", contract), ("said", said.into()),
        ("fields", fields.into()), ("deeds", deeds.into())]));
}

pub(crate) unsafe fn club_called(c: Club) -> String {
    central_names::text(c.addr() + club::SHORT_NAME)
}

/// What follows a change of a club; the crisis it was in, when it is out of it.
unsafe fn after_a_club(club: Club, changed: &[u32]) -> Option<Json> {
    let books = books_of(club);
    let mut crisis = None;
    if touches(changed, &["bank_balance"]) && books.crisis_state() != 0 && exe::finance_get_wealth_band(books) as i8 >= 0 {
        // out of the crisis, with no news of it
        crisis = Some(vec![Json::from(books.crisis_state() as i64), Json::from(books.squeeze_counter() as i64)].into());
        books.set_crisis_state(0);
        books.set_squeeze_counter(10);
    }
    if touches(changed, &["bank_balance", "club_reputation", "club_status"]) {
        exe::finance_update_wage_bill(books);
    }
    if touches(changed, &["club_reputation"]) {
        exe::database_sort_clubs_by_reputation(0);
    }
    crisis
}

/// Whether the game would even out what changed from one day to the next, as it does with the staff of the clubs who do not play: those
/// are frozen with it.
unsafe fn is_evened_out(p: Staff, changed: &[u32]) -> bool {
    works_for_a_club(p) && changed.iter().any(|k| FIELDS[*k as usize].of_his_work())
}

/// Whether he is of the staff of a club whom the game evens out each day: not a manager, a director nor a player.
pub(crate) unsafe fn works_for_a_club(p: Staff) -> bool {
    !plays(p) && (6..=10).contains(&(p.job_for_club() as i32)) && !terms_of(p).is_null()
}

fn touches(changed: &[u32], keys: &[&str]) -> bool {
    changed.iter().any(|k| keys.contains(&FIELDS[*k as usize].key))
}

/// Who changes country leaves the national side he is called up to. The caps he had and the day he was born, for `after_a_change`.
unsafe fn before_a_change(p: Staff, changed: &[u32]) -> (i32, i64) {
    let team = p.national_job();
    if touches(changed, &["nation"]) && !team.is_null() && p.job_for_nation() == 11 {
        let nation = team.nation();
        let side = if exe::database_get_national_team(nation) == team.addr() { 0 } else { 2 };
        exe::nationalteams_remove_player_from_squad(read_usize(G_NATIONAL_TEAMS), nation, side, p);
    }
    (p.int_apps() as i32, read_born(p).unwrap_or(0))
}

/// What the game keeps worked out from what changed.
unsafe fn after_a_change(p: Staff, changed: &[u32], (caps, born): (i32, i64)) {
    if changed.is_empty() {
        return;
    }
    if touches(changed, &["caps"]) {
        // a clause of a transfer counts them since the deal
        let at = TransferManagerFields(read_usize(G_TRANSFER_MANAGER)).person_flags() + id_of(p) as u32 * 8 + person_transfer_record::INTERNATIONAL_APPS_AT_DEAL;
        write_u8(at, (read_u8(at) as i32 + p.int_apps() as i32 - caps).clamp(0, 255) as u8);
    }
    let sheet = |k: &u32| *k < PLACES.end || matches!(FIELDS[*k as usize].kind, Kind::Rating(_) | Kind::Hidden(_)) || touches(&[*k], &["corners", "natural_fitness"]);
    if plays(p) && changed.iter().any(sheet) {
        // the training he has had is in the numbers already: what it gave is no more to be taken off or put back
        let entry = player_training_entry(read_usize(G_TRAINING_MANAGER), p);
        write_u16(entry + 3, 0);
        write_u8(entry + 5, read_u8(entry + 5) & 0xf0);
        for k in changed.iter().filter(|k| PLACES.contains(k)) {
            // (one he is learning goes on from what he has now)
            FIELDS[*k as usize].in_the_sheet().into_iter().for_each(|at| a_place_was_given(p, at, FIELDS[*k as usize].kept(p) as i8));
        }
    }
    if touches(changed, &["ability", "potential"]) {
        forget_the_abilities();
    }
    let (c, club) = (terms_of(p), owner_of(terms_of(p)));
    if !c.is_null() && !club.is_null() {
        if touches(changed, &["wage", "expires", "clause", "release_fee", "goal_bonus", "assist_bonus", "clean_sheet_bonus"]) {
            drop_the_offer(p, club);
        }
        if touches(changed, &["expires"]) {
            stays_after_all(p, c);
        }
        if touches(changed, &["wage"]) {
            let at = p.club_job();
            [club, at].into_iter().filter(|c| !c.is_null()).for_each(|c| update_club_wage_bill(c.addr()));
        }
        price(p, club, c);
    }
    if touches(changed, &["nation", "second_nation"]) {
        exe::nationalteams_build_selection_pools(read_usize(G_NATIONAL_TEAMS));
    }
    if touches(changed, &["born", "first_name", "second_name", "common_name"]) {
        the_scouts_know_him(p);
        let now = read_born(p).unwrap_or(0);
        if now != born {
            born_again(id_of(p), born, now);
            opt_club_squad::born_again(id_of(p), born, now);
        }
    }
    let club = p.club_job();
    if changed.iter().any(|k| FIELDS[*k as usize].of_his_work()) && !club.is_null() && !club.manager().is_null() && exe::human_manager_is_human_club(club, 1, 1, 0, 0) != 0 {
        // (the club of a human keeps how good each of its staff is at training)
        exe::scout_manager_sync_scout_lists(read_usize(G_SCOUT_MANAGER), club.manager());
        exe::training_manager_update_coach_assignments(read_usize(G_TRAINING_MANAGER), club, 0);
    }
}

/// The abilities the game has in order, to hand back after each day somebody develops: it takes them again from now on. (With the ones of
/// before, everybody would get another's.)
unsafe fn forget_the_abilities() {
    for table in [G_PLAYER_ABILITY_VALUES_SORTED, G_PLAYER_DATA_PTRS_BY_ABILITY] {
        if read_usize(table) != 0 {
            exe::crt_free(read_usize(table));
            write_usize(table, 0);
        }
    }
    write_u8(G_ABILITY_TABLES_PENDING, 1);
}

/// A new contract his own club has offered him would write over this one when he takes it.
unsafe fn drop_the_offer(p: Staff, club: Club) {
    let manager = read_usize(G_CONTRACT_MANAGER);
    let offer = exe::contract_manager_find_contract_offer(manager, read_u32(p.addr()), read_u32(club.addr()));
    if offer != 0 && read_i32(offer + contract_offer::TRANSFER_OFFER_SLOT) == -1 {
        exe::contract_manager_remove_contract_offer(manager, p, club);
    }
}

/// With more than half a year to go, and nobody waiting for him, he is no longer leaving when it ends.
unsafe fn stays_after_all(p: Staff, c: Contract) {
    let transfers = read_usize(G_TRANSFER_MANAGER);
    let left = exe::date_days_since(c.addr() + contract::CONTRACT_EXPIRES, read_u32(G_CURRENT_DATE), read_u32(G_CURRENT_DATE + 4));
    if c.leaving_on_bosman() != 0 && left > 182 && exe::transfer_manager_get_future_transfer(transfers, p, 0) == 0 && exe::transfer_manager_is_queued_for_free_transfer(transfers, p) == 0 {
        write_u8(c.addr() + contract::LEAVING_ON_BOSMAN, 0);
        write_i32(c.addr() + contract::TRANSFER_ARRANGED_FOR, -1);
    }
}

/// His price, as the game works it out each day.
unsafe fn price(p: Staff, club: Club, c: Contract) {
    if c.transfer_status() & 4 == 0 || exe::database_is_player_job(p.job_for_club() as i8) == 0 {
        return;
    }
    let human = exe::human_manager_is_human_club(club, 1, 1, 0, 0) != 0;
    let price = exe::contract_manager_calc_player_value(read_usize(G_CONTRACT_MANAGER), p, club, 0, -1, human as u32);
    let most = if exe::staff_contract_has_active_release_clause(c) != 0 { read_i32(c.addr() + contract::RELEASE_FEE) } else { i32::MAX };
    write_i32(p.addr() + staff::VALUE, price.min(most));
}

/// The lists of the human managers keep a scout, and whoever is in them, under his names and the day he was born: who no longer fits
/// leaves them.
unsafe fn the_scouts_know_him(p: Staff) {
    let scouts = read_usize(G_SCOUT_MANAGER);
    for manager in (0..16).filter_map(|k| active_human_manager(k)).map(Staff) {
        for list in (0..10).map(|k| exe::scout_manager_get_search(scouts, k, manager)).filter(|list| *list != 0) {
            if read_u8(list + player_search_fields::LIST_TYPE) == 4 && read_i32(list + player_search_fields::SCOUT_ID) == id_of(p) {
                exe::fill_staff_name_ref(p, list + player_search_fields::SCOUT_NAME_REF);
            }
            for found in (0..read_i32(list + player_search_fields::RESULT_COUNT)).map(|k| player_search_result_at(list, k)).filter(|at| read_i32(*at + search_result::STAFF_ID) == id_of(p)) {
                exe::fill_staff_name_ref(p, found);
            }
        }
    }
}

// What is done at a click.

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let digits: Vec<u8> = text.chars().map(|c| c.to_digit(16).map(|d| d as u8)).collect::<Option<_>>()?;
    (digits.len() % 2 == 0).then(|| digits.chunks(2).map(|d| d[0] << 4 | d[1]).collect())
}

unsafe fn bytes_at(at: u32, size: u32) -> Vec<u8> {
    core::slice::from_raw_parts(at as *const u8, size as usize).to_vec()
}

unsafe fn write_bytes(at: u32, bytes: &[u8]) {
    core::ptr::copy_nonoverlapping(bytes.as_ptr(), at as *mut u8, bytes.len());
}

/// Does it; what it takes to undo it.
unsafe fn carry_out(p: Staff, deed: Deed) -> Json {
    match deed {
        Deed::Heal => heal(p),
        Deed::Unban => unban(p),
        Deed::Content => content(p),
        Deed::Freeze => {
            freeze(p);
            Json::Null
        }
        Deed::Thaw => {
            let was = recall(FROZEN, |all| all.get(&id_of(p).to_string()).clone());
            thaw(id_of(p));
            was
        }
        Deed::Reserves => {
            exe::contract_manager_move_to_reserves(read_usize(G_CONTRACT_MANAGER), p, owner_of(terms_of(p)));
            Json::Null
        }
        Deed::FirstTeam => {
            move_to_first_team(read_usize(G_CONTRACT_MANAGER), p.addr(), owner_of(terms_of(p)).addr());
            Json::Null
        }
        Deed::PlayOn => play_on(p),
    }
}

/// The list of those who are to retire, in its order.
unsafe fn sort_the_retirements(regen: u32) {
    exe::crt_qsort(read_usize(regen + player_regen_fields::RETIREMENTS), read_u32(regen + player_regen_fields::RETIREMENT_COUNT), retirement_entry::SIZE as u32, 0x7ae2a0u32);
}

/// He is to retire no more, as when the game gives it up (`process_due_retirement`).
unsafe fn play_on(p: Staff) -> Json {
    let (regen, id) = (read_usize(G_PLAYER_REGEN), id_of(p));
    let announced = exe::player_regen_get_retirement_status(regen, p) == 1;
    sort_the_retirements(regen);
    let mut entries: Vec<Json> = Vec::new();
    let his = || (0..read_i32(regen + player_regen_fields::RETIREMENT_COUNT).max(0) as u32).map(|k| read_usize(regen + player_regen_fields::RETIREMENTS) + k * retirement_entry::SIZE).find(|at| read_i32(*at) == id);
    while let Some(at) = his().filter(|_| entries.len() < 4) {
        entries.push(hex(&bytes_at(at, retirement_entry::SIZE)).into());
        exe::player_regen_remove_retirement(regen, at);
    }
    *retirement_flags_byte(id) &= !staff_state_status_flags::RETIREMENT_STATE;
    object([("announced", announced.into()), ("entries", entries.into())])
}

unsafe fn retires_after_all(p: Staff, data: &Json) -> bool {
    let regen = read_usize(G_PLAYER_REGEN);
    if exe::player_regen_is_retirement_pending(regen, p) != 0 {
        return false; // (the game has thought of it again)
    }
    for entry in data.get("entries").arr().iter().filter_map(|e| e.str().and_then(unhex)).filter(|e| e.len() == (retirement_entry::SIZE as usize)) {
        exe::player_regen_add_retirement(regen, entry.as_ptr());
    }
    if data.get("announced").bool() == Some(true) {
        *retirement_flags_byte(id_of(p)) |= staff_state_status_flags::RETIREMENT_ANNOUNCED;
    }
    sort_the_retirements(regen);
    true
}

/// The size of an entry of the injuries.
const INJURY: u32 = 0x30;

/// The injury is over, as the game ends one, with no news; and he is as fit as can be.
unsafe fn heal(p: Staff) -> Json {
    let injuries = read_usize(G_INJURY);
    let link = physical_record(injuries, read_usize(p.addr())) + physical_record::CURRENT_INJURY;
    let (at, fitness) = (read_i32(link), &FIELDS[field("condition") as usize]);
    let was = fitness.kept(p);
    if at < 0 {
        return Json::Null;
    }
    let entry = hex(&bytes_at(injury_entry(injuries, at as u32), INJURY));
    exe::injury_end_player_injury(injuries, p, 0);
    fitness.keep(p, fitness.to_keep(p, 100));
    object([("at", (at as i64).into()), ("entry", entry.into()), ("fitness", was.into())])
}

/// Gives the injury back, with the days it still has.
unsafe fn hurt_again(p: Staff, data: &Json) -> bool {
    let injuries = read_usize(G_INJURY);
    let link = physical_record(injuries, read_usize(p.addr())) + physical_record::CURRENT_INJURY;
    let (Some(at), Some(entry), Some(fitness)) = (data.get("at").int(), data.get("entry").str().and_then(unhex), data.get("fitness").int()) else { return false };
    let place = injury_entry(injuries, at as u32);
    let free = read_i32(link) == -1 && (0..read_i32(injuries + injury_fields::INJURY_ENTRY_COUNT) as i64).contains(&at) && read_u8(place) == 0xff;
    if !free || entry.len() != (INJURY as usize) {
        return false;
    }
    write_bytes(place, &entry);
    let gone = exe::date_days_since(G_CURRENT_DATE, read_u32(place + injury_entry::DATE), read_u32(place + injury_entry::DATE_LEAP_YEAR)) as i16;
    let left = |total: u32| read_i16(place + total).wrapping_sub(gone);
    if left(injury_entry::DAYS_OUT) <= 0 {
        write_u8(place, 0xff); // it would be over by now
        return false;
    }
    write_i16(place + injury_entry::DAYS_LEFT, left(injury_entry::DAYS_OUT));
    write_i16(place + injury_entry::TRAINING_DAYS_LEFT, left(injury_entry::TRAINING_RETURN_DAYS));
    write_i32(link, at as i32);
    FIELDS[field("condition") as usize].keep(p, fitness);
    true
}

/// The entries of the ruling bodies with a ban of his in them.
unsafe fn banned_entries(p: Staff) -> Vec<(u32, u32)> {
    let (discipline, id) = (read_usize(G_DISCIPLINE), read_u32(p.addr()));
    let mut all = Vec::new();
    for k in 0..4 {
        let rule = read_u8(discipline_record(discipline, id) + k * 5);
        let body = if rule == 0xff { 0 } else { ruling_body_of_rule(discipline, rule) };
        let entry = if body == 0 { 0 } else { ruling_body_entry(body, id) };
        if entry != 0 {
            all.push((body, entry));
        }
    }
    all.extend(central_discipline::own_entries(id));
    all
}

/// The places of his bans in the list of them all, each once.
unsafe fn bans_of(p: Staff) -> Vec<i16> {
    let mut all: Vec<i16> = banned_entries(p).into_iter().map(|(_, entry)| read_i16(entry + ruling_body_entry::BAN_INDEX)).filter(|at| *at > -1).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// The size of a ban.
const BAN: u32 = 20;

/// Every ban is lifted, as when an appeal is accepted, and the ones to come; the cards stay.
unsafe fn unban(p: Staff) -> Json {
    let (discipline, id) = (read_usize(G_DISCIPLINE), read_u32(p.addr()));
    let place = |at: i16| read_usize(discipline + discipline_fields::BANS) + at as u32 * BAN;
    let bans: Vec<Json> = bans_of(p).into_iter().map(|at| hex(&bytes_at(place(at), BAN)).into()).collect();
    for (body, _) in banned_entries(p) {
        exe::rulingbody_remove_pending_bans(body, id);
        let entry = ruling_body_entry(body, id);
        if entry != 0 {
            release_entry_ban(discipline, id, entry);
        }
    }
    bans.into()
}

unsafe fn ban_again(p: Staff, data: &Json) -> bool {
    for mut ban in data.arr().iter().filter_map(|b| b.str().and_then(unhex)).filter(|b| b.len() == (BAN as usize)) {
        add_ban(read_usize(G_DISCIPLINE), read_u32(p.addr()), ban.as_mut_ptr() as u32);
    }
    true
}

/// What his contract and his record keep of how unhappy he is, piece by piece: where each begins and its size.
unsafe fn moods(p: Staff) -> Vec<(u32, u32)> {
    let (c, state) = (terms_of(p).addr(), contract_manager_staff_state_record(read_usize(p.addr())));
    let mut all = vec![(state + staff_state::UNREST_LEVEL, 1)];
    all.extend(OPINIONS.map(|at| (state + at, 4)));
    if c != 0 {
        all.extend([(c + contract::HAPPINESS, contract::GRIEVANCES + 4 - contract::HAPPINESS), (c + contract::TRANSFER_STATUS, 1)]);
    }
    all
}
/// The two people his complaints are about, and which complaint each is of.
const OPINIONS: [u32; 4] = [staff_state::OPINION_LINK_STAFF_ID, staff_state::OPINION_LINK_FLAG, 0x3b, 0x4b];

/// Whether the screens say so: a complaint, a request to leave, a contract he is not content with, or an absence.
unsafe fn is_unhappy(p: Staff) -> bool {
    let c = terms_of(p);
    let complains = !c.is_null() && (read_u32(c.addr() + contract::GRIEVANCES) != 0 || read_u32(c.addr() + contract::FLAGS) != 0 || c.transfer_status() & 8 != 0 || c.morale() < 0);
    complains || exe::awol_is_player_awol(read_usize(G_AWOL), p, 1) != 0
}

/// Nothing to complain of any more, and no news of it.
unsafe fn content(p: Staff) -> Json {
    let was: Vec<Json> = moods(p).into_iter().map(|(at, size)| hex(&bytes_at(at, size)).into()).collect();
    let c = terms_of(p);
    if !c.is_null() {
        let at = c.addr();
        write_u32(at + contract::GRIEVANCES, 0);
        write_u32(at + contract::FLAGS, 0);
        write_u8(at + contract::UNHAPPY_FLAG, 0);
        c.set_transfer_status(c.transfer_status() & !8);
        if c.morale() < 0 {
            write_i8(at + contract::MORALE, p.professionalism() + p.loyalty() + 5); // (the game's own, for who takes a request back)
        }
        if c.happiness() < HAPPY {
            write_i8(at + contract::HAPPINESS, HAPPY);
        }
    }
    exe::staff_clear_opinion_links(p);
    write_u8(contract_manager_staff_state_record(read_usize(p.addr())) + staff_state::UNREST_LEVEL, 0);
    exe::awol_clear_awol(read_usize(G_AWOL), p);
    exe::awol_clear_missed_training(read_usize(G_AWOL), p);
    if read_usize(G_DISPUTE) != 0 {
        sd_remove_dispute(p.addr());
    }
    was.into()
}
/// From here on the game takes him for one who is happy with how much he plays.
const HAPPY: i8 = 15;

unsafe fn unhappy_again(p: Staff, data: &Json) -> bool {
    let was: Vec<Vec<u8>> = data.arr().iter().filter_map(|b| b.str().and_then(unhex)).collect();
    let places = moods(p);
    let same = was.len() == places.len() && was.iter().zip(&places).all(|(bytes, (_, size))| bytes.len() == (*size as usize));
    if same {
        was.iter().zip(places).for_each(|(bytes, (at, _))| write_bytes(at, bytes));
    }
    same
}

// Who has his attributes frozen: under his number, the day he was born and what to put back.

const FROZEN: &str = "frozen";

pub(crate) fn is_frozen(who: i32) -> bool {
    recall(FROZEN, |all| !all.get(&who.to_string()).is_null())
}

/// What is frozen of somebody, by its name in the save, and where its pieces are: what the game changes with the years, the training, the
/// injuries and the stories. The character; the abilities, the places and the attributes of a player, not his reputations nor his morale;
/// the sheet of who works without playing, with the reputations of the ones the game evens out alone: a manager makes his own.
unsafe fn parts(p: Staff) -> Vec<(&'static str, Vec<(u32, u32)>)> {
    let (sheet, work) = (p.player().addr(), p.non_player().addr());
    let mut all = vec![("character", vec![(p.addr() + staff::ADAPTABILITY, 8)])];
    if sheet != 0 {
        all.push(("plays", vec![(sheet + player_sheet::CURRENT_ABILITY, 4), (sheet + player_sheet::GOALKEEPER, player_sheet::PLAYER_MORALE - player_sheet::GOALKEEPER)]));
    }
    if work != 0 {
        let after = non_player::WORLD_REPUTATION + 2;
        all.push(("works", vec![(work + non_player::CURRENT_ABILITY, 4), (work + after, non_player::GOALKEEPER - after), (work + non_player::FORMATION, 1)]));
        if works_for_a_club(p) {
            all.push(("fame", vec![(work + non_player::HOME_REPUTATION, after - non_player::HOME_REPUTATION)]));
        }
    }
    all
}

unsafe fn freeze(p: Staff) {
    let mut of = object([("born", read_born(p).unwrap_or(0).into())]);
    for (name, pieces) in parts(p) {
        of.set(name, pieces.into_iter().map(|(at, size)| hex(&bytes_at(at, size))).collect::<String>());
    }
    keep_frozen(id_of(p), of);
}

fn keep_frozen(who: i32, of: Json) {
    let mut all = recall(FROZEN, Json::clone);
    if all.is_null() {
        all = object([]);
    }
    all.set(&who.to_string(), of);
    keep(FROZEN, all);
}

fn thaw(who: i32) {
    let mut all = recall(FROZEN, Json::clone);
    all.remove(&who.to_string());
    keep(FROZEN, if all.members().is_empty() { Json::Null } else { all });
}

/// Writes what was frozen of somebody over what he is now; whether his ability was another, or `None` when he is somebody else now, or
/// something else (a player who is a coach).
unsafe fn as_he_was(p: Staff, of: &Json) -> Option<bool> {
    let parts = parts(p);
    let gone = |name: &str| !of.get(name).is_null() && parts.iter().all(|part| part.0 != name);
    if of.get("born").int() != read_born(p) || gone("plays") || gone("works") {
        return None;
    }
    let ability = || if plays(p) { p.player().current_ability() as i32 } else { 0 };
    let before = ability();
    // (what he has now and had not then is frozen too from now on: the game gives some who still play the sheet of who works)
    let mut another = gone("fame");
    for (name, pieces) in parts {
        let Some(kept) = of.get(name).str().and_then(unhex).filter(|kept| kept.len() == (pieces.iter().map(|(_, size)| size).sum::<u32>() as usize)) else {
            another = true;
            continue;
        };
        let mut from = 0;
        for (at, size) in pieces {
            write_bytes(at, &kept[from as usize..(from + size) as usize]);
            from += size;
        }
    }
    if plays(p) {
        // the training of the weeks is in what was kept
        let trainings = read_usize(G_TRAINING_MANAGER);
        let entry = player_training_entry(trainings, p);
        write_u16(entry + 1, read_u16(trainings + training_manager_fields::WEEK_COUNTER));
        write_u16(entry + 3, 0);
        write_u8(entry + 5, read_u8(entry + 5) & 0xf0);
    }
    if another {
        freeze(p);
    }
    Some(ability() != before)
}

/// Before the screens of a turn open: nothing is left being edited from the turn before (some keys end one with the screen open), and who
/// is frozen is as he was left, whatever the days did. Who retired is let go: his record goes to somebody else.
pub(crate) unsafe fn turn() {
    end();
    let all = recall(FROZEN, Json::clone);
    let mut developed = false;
    for (id, of) in all.members() {
        let Some(p) = id.parse().ok().map(|id: i32| staff_at(id as i32)).filter(|p| is_editable(*p)) else { continue };
        match as_he_was(p, of) {
            Some(another) => developed |= another,
            None => {
                linha(&format!("editor: {id} is no longer who was frozen"));
                thaw(id_of(p));
            }
        }
    }
    if developed {
        forget_the_abilities();
    }
    if crate::win::ambiente("CM_EDITOR_TEST") {
        by_itself();
    }
}

// The history, in the save.

const HISTORY: &str = "editor";
/// How many it keeps: one for each player of each "Confirm".
const MOST: u32 = 300;

/// What was edited in this career, the oldest first.
pub(crate) fn history() -> Vec<Json> {
    recall(HISTORY, |all| all.arr().to_vec())
}

fn write_down(entry: Json) {
    let mut all = history();
    all.push(entry);
    let old = all.len().saturating_sub(MOST as usize);
    keep(HISTORY, all.split_off(old).into());
}

/// Which contract he has: its club and the day it began. What was edited of one is not to be put back in another.
unsafe fn contract_mark(p: Staff) -> Json {
    let c = terms_of(p);
    if c.is_null() {
        return Json::Null;
    }
    let began = read_u16(c.addr() + contract::DATE_STARTED_YEAR) as i64 * 1000 + read_i16(c.addr() + contract::DATE_STARTED) as i64;
    let at = if p.club_job().is_null() { -1 } else { read_i32(p.club_job().addr()) }; // (his shirt is of the club he plays for)
    vec![Json::from(read_i32(c.addr() + contract::CLUB) as i64), began.into(), Json::from(at as i64)].into()
}

/// Who changed the day he was born is still the same in what is kept of him. (What is of somebody of another day is of who had his
/// number before him.)
fn born_again(who: i32, was: i64, born: i64) {
    let mut all = history();
    all.iter_mut().filter(|e| e.get("who").int() == Some(who as i64) && e.get("born").int() == Some(was)).for_each(|e| _ = e.set("born", born));
    keep(HISTORY, if all.is_empty() { Json::Null } else { all.into() });
}

/// Whether an entry can be undone and was not yet. (A move cannot: it has nothing to put back.)
fn is_open(entry: &Json) -> bool {
    entry.get("undone").is_null() && ["fields", "deeds"].iter().any(|of| !entry.get(of).arr().is_empty())
}

/// Who the last edition that can be undone is of; `None` when there is nothing to undo.
pub(crate) unsafe fn to_undo() -> Option<String> {
    let all = history();
    let batch = all.iter().rev().find(|e| is_open(e))?.get("batch").int();
    Some(together(all.iter().filter(|e| e.get("batch").int() == batch).filter_map(|e| e.get("name").str().map(str::to_string)).collect()))
}

/// Some names, or how many they are.
unsafe fn together(names: Vec<String>) -> String {
    if names.len() > 2 { format!("{} {} {}", names[0], tr("and", "e mais"), names.len() - 1) } else { names.join(", ") }
}

/// Undoes the last "Confirm" that was not undone; what to tell of it.
pub(crate) unsafe fn undo_the_last() -> String {
    let (who, mut all) = (to_undo().unwrap_or_default(), history());
    let Some(batch) = all.iter().rev().find(|e| is_open(e)).and_then(|e| e.get("batch").int()) else {
        return tr("There is nothing to undo.", "Não há o que desfazer.").to_string();
    };
    let (mut whole, mut entries) = (true, Vec::new());
    for entry in all.iter_mut().rev().filter(|e| e.get("batch").int() == Some(batch)) {
        entries.push(entry.clone());
        entry.set("undone", true);
    }
    keep(HISTORY, all.into()); // (before the undoing: what is born again changes it)
    write_u32(G_GAME_UNSAVED_CHANGES_FLAG, 1);
    let together: Vec<i64> = entries.iter().filter_map(|entry| entry.get("who").int()).collect();
    entries.iter().for_each(|entry| whole &= undo(entry, &together));
    linha(&format!("editor: the last edition was undone: {who}{}", if whole { "" } else { " (not all of it)" }));
    if whole {
        format!("{}: {who}.", tr("Undone", "Desfeito"))
    } else {
        format!("{} {who}: {}", tr("Undone in part for", "Desfeito em parte para"), tr("the rest has changed since.", "os dias já mudaram o resto."))
    }
}

/// Gives a field back what it had before an edition. What the game adds to and takes from day by day keeps what it did since then: a
/// balance, an entry of the books, the caps and the goals. False: it can no longer be (`turned`: the columns of the books are of other
/// months by now).
unsafe fn take_back(p: Staff, k: u32, from: i64, to: i64, turned: bool) -> bool {
    let (f, now) = (&FIELDS[k as usize], FIELDS[k as usize].kept(p));
    let value = match f.kind {
        _ if now == to => from,
        Kind::Entry(..) if turned => return false,
        Kind::Funds => return false, // (the board has another season in mind)
        Kind::Cash | Kind::Entry(..) => now - (to - from),
        _ if matches!(f.key, "caps" | "goals") => (now - (to - from)).clamp(0, 255),
        _ => from,
    };
    f.keep(p, value);
    true
}

/// Whether a number is of somebody else of his club by now, who is not among the ones being undone.
unsafe fn is_taken(p: Staff, number: i64, together: &[i64]) -> bool {
    let Some(club) = shirt_of(p).filter(|_| number != 0) else { return false };
    team_mates(p, club).into_iter().any(|(q, _)| !together.contains(&(id_of(q) as i64)) && number_at_club(q, club) == number.abs())
}

/// Gives a player or a club back what an entry took, one of those undone `together`; false when something of it can no longer be.
unsafe fn undo(entry: &Json, together: &[i64]) -> bool {
    let place = |f: &Json| FIELDS.iter().position(|of| Some(of.key) == f.get("field").str());
    let fields: Vec<(u32, i64, i64)> = entry.get("fields").arr().iter().filter_map(|f| Some((place(f)?, f.get("from").int()?, f.get("to").int()?))).map(|x| (x.0 as u32, x.1, x.2)).collect();
    let changed: Vec<u32> = fields.iter().map(|f| f.0).collect();
    if let Some(who) = entry.get("who").int().filter(|who| (-(read_i32(G_CLUB_COUNT) as i64)..0).contains(who)) {
        let club = whose(who as i32);
        let month = |day: Day| (day.date().1, day.date().2);
        let turned = json_day(entry.get("day")).map(month) != Some(month(today()));
        let mut whole = true;
        for (k, from, to) in fields.iter().rev().filter(|f| FIELDS[f.0 as usize].is_of(club)) {
            whole &= take_back(club, *k, *from, *to, turned);
        }
        after_a_club(Club(club.addr()), &changed);
        if let Some([state, counter]) = entry.get("deeds").arr().iter().find(|d| d.get("deed").str() == Some("crisis")).map(|d| d.get("data").arr()) {
            let books = books_of(Club(club.addr()));
            books.set_crisis_state(state.int().unwrap_or(0) as u8);
            books.set_squeeze_counter(counter.int().unwrap_or(0) as u8);
        }
        return whole;
    }
    let Some(p) = entry.get("who").int().map(|id| staff_at(id as i32)).filter(|p| is_editable(*p)) else { return false };
    if entry.get("born").int() != read_born(p) {
        return false;
    }
    up_to_date(p);
    let mut whole = true;
    let (then, now) = (entry.get("contract").arr().to_vec(), contract_mark(p).arr().to_vec());
    let (same_contract, same_shirt) = (then.iter().take(2).eq(now.iter().take(2)), then == now);
    for deed in entry.get("deeds").arr().iter().rev() {
        let data = deed.get("data");
        whole &= match deed.get("deed").str() {
            Some("heal") => hurt_again(p, data),
            Some("unban") => ban_again(p, data),
            Some("content") => same_contract && unhappy_again(p, data),
            Some("freeze") => {
                thaw(id_of(p));
                true
            }
            Some("reserves") => same_contract && move_to_first_team(read_usize(G_CONTRACT_MANAGER), p.addr(), owner_of(terms_of(p)).addr()) != 0,
            Some("first_team") => same_contract && exe::contract_manager_move_to_reserves(read_usize(G_CONTRACT_MANAGER), p, owner_of(terms_of(p))) != 0,
            Some("play_on") => retires_after_all(p, data),
            Some("thaw") if !data.is_null() => {
                let mut of = data.clone();
                of.set("born", read_born(p).unwrap_or(0)); // (it may have changed with it, and is put back below)
                keep_frozen(id_of(p), of.clone());
                forget_the_abilities();
                as_he_was(p, &of).is_some()
            }
            _ => false,
        };
    }
    let before = before_a_change(p, &changed);
    for (k, from, to) in fields.iter().rev() {
        let number = FIELDS[*k as usize].key == "number";
        if FIELDS[*k as usize].is_of(p) && (same_contract || !FIELDS[*k as usize].of_the_contract()) && !(number && (!same_shirt || is_taken(p, *from, together))) {
            whole &= take_back(p, *k, *from, *to, false);
        } else {
            whole = false;
        }
    }
    after_a_change(p, &changed, before);
    if is_frozen(id_of(p)) {
        freeze(p);
    }
    whole
}

// The test of the careers (`CM_EDITOR_TEST=1`), which have nobody to type: on each turn some players are edited at random, what was asked is
// looked for afterwards, and every other time it is undone and looked at again.

/// Numbers of its own: the ones of the game are not touched.
static DICE: AtomicU32 = AtomicU32::new(2_463_534_242);

fn below(n: u32) -> u32 {
    let mut x = DICE.load(Relaxed);
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    DICE.store(x, Relaxed);
    x as u32 % n.max(1)
}

/// A value somebody may type or choose for a field.
unsafe fn any_value(p: Staff, f: &Field) -> Option<i64> {
    let between = |least: i64, most: i64| least + below((most - least + 1) as u32) as i64;
    let year = today().year() as i64;
    let words = match f.kind {
        Kind::Number(least, most) => between(least, most).to_string(),
        Kind::Rating(_) | Kind::Hidden(_) | Kind::Craft(_) => between(1, 20).to_string(),
        Kind::Shirt => between(1, 50).to_string(),
        Kind::Name(which) => ["Zico", "Arthur Antunes", "Coimbra", "Ávila Nº 7", "-"][below(if which < 2 { 4 } else { 5 }) as usize].to_string(),
        Kind::Club if below(3) > 0 => f.shown_as(p, below(read_i32(G_CLUB_COUNT) as u32 - 2 * read_i32(G_NATION_COUNT) as u32) as i64),
        Kind::Someone if below(3) > 0 => return Some(below(read_i32(G_STAFF_COUNT) as u32 - 16) as i64).filter(|id| *id != id_of(p) as i64 && is_editable(staff_at(*id as i32))),
        Kind::Club | Kind::Someone => "-".to_string(),
        Kind::Cash => between(-200_000_000, 900_000_000).to_string(),
        Kind::Funds | Kind::Entry(..) => between(0, 400_000_000).to_string(),
        Kind::Colour | Kind::Yes(_) => {
            let all = f.choices(p);
            return all.get(below(all.len() as u32) as usize).map(|(v, _)| *v);
        }
        Kind::Percent => between(1, 100).to_string(),
        Kind::Wage => between(0, 900_000).to_string(),
        Kind::Money => between(0, 300_000_000).to_string(),
        Kind::Bonus => between(0, 50_000).to_string(),
        Kind::Born => format!("{}.{}.{}", between(1, 28), between(1, 12), year - between(16, 36)),
        Kind::Expiry => format!("30.6.{}", year + between(1, 5)),
        Kind::Country | Kind::Second => FIELDS[field("nation") as usize].shown(staff_at(below(read_i32(G_STAFF_COUNT) as u32 - 16) as i32)),
        Kind::List(all, _) => {
            let all = all(p);
            return all.get(below(all.len() as u32) as usize).map(|(v, _)| *v);
        }
        Kind::Places => return None,
    };
    f.meant(p, &words).ok()
}

unsafe fn by_itself() {
    let mut wrong = 0;
    for _ in 0..3 {
        wrong += a_club_by_itself();
    }
    wrong += opt_editor_move::by_itself(below);
    for _ in 0..12 {
        let p = staff_at(below(read_i32(G_STAFF_COUNT) as u32 - 16) as i32);
        if !is_editable(p) || !may_edit() {
            continue;
        }
        let who = id_of(p);
        let picture = || FIELDS[..field("club_reputation") as usize].iter().map(|f| if f.is_of(p) { f.kept(p) } else { 0 }).collect::<Vec<i64>>();
        up_to_date(p);
        let before = picture();
        let mut draft = Vec::new();
        for _ in 0..1 + below(5) {
            let k = below(field("club_reputation"));
            if let Some(v) = Some(&FIELDS[k as usize]).filter(|f| f.is_of(p)).and_then(|f| any_value(p, f)) {
                change(&mut draft, who, k, v);
            }
        }
        let deeds: Vec<(i32, Deed)> = DEEDS.into_iter().filter(|d| below(4) == 0 && d.applies(p)).map(|d| (who, d)).collect();
        if draft.is_empty() && deeds.is_empty() {
            continue;
        }
        apply(&draft, &deeds);
        // (a deed comes after the fields; and who is recovering is no fitter than 90)
        let left_alone = |c: &&Change| match FIELDS[c.field as usize].key {
            "condition" => !deeds.contains(&(who, Deed::Heal)) && exe::injury_get_player_injury_status(read_usize(G_INJURY), p) == 0,
            "listed" => !deeds.contains(&(who, Deed::Content)),
            _ => true,
        };
        for c in draft.iter().filter(|c| c.who == who).filter(left_alone) {
            let f = &FIELDS[c.field as usize];
            if f.to_keep(p, c.value) != f.kept(p) || !matches!(f.kind, Kind::Rating(_) | Kind::Hidden(_) | Kind::Craft(_)) && f.key != "goalkeeper" && f.now(p) != c.value {
                wrong += 1;
                linha(&format!("editor test: {} of {who} is {} and not {}", f.key, f.now(p), c.value));
            }
        }
        if below(2) == 0 {
            let told = undo_the_last();
            let after = picture();
            // (who goes to the second team and back gets a number on the way)
            let went = deeds.iter().any(|d| matches!(d.1, Deed::Reserves | Deed::FirstTeam));
            for (k, (a, b)) in before.iter().zip(&after).enumerate().filter(|(k, (a, b))| a != b && !(went && FIELDS[*k].key == "number")) {
                wrong += 1;
                linha(&format!("editor test: {} of {who} was {a} and is {b} after the undoing ({told})", FIELDS[k].key));
            }
        }
    }
    linha(&format!("editor test: {}, {} edited, {wrong} wrong", spelled(today()), history().len()));
}

/// The same for a club; how many were wrong.
unsafe fn a_club_by_itself() -> u32 {
    let club = club_at(below(read_i32(G_CLUB_COUNT) as u32 - 2 * read_i32(G_NATION_COUNT) as u32) as i32);
    if !may_edit() || club.nation().is_null() {
        return 0;
    }
    let (p, first) = (Staff(club.addr()), field("club_reputation"));
    let who = number_of(first, p);
    let picture = || FIELDS[first as usize..].iter().map(|f| if f.is_of(p) { f.kept(p) } else { 0 }).collect::<Vec<i64>>();
    let (before, mut draft, mut wrong) = (picture(), Vec::new(), 0);
    for _ in 0..1 + below(5) {
        let k = first + below((FIELDS.len() - (first as usize)) as u32);
        if let Some(v) = Some(&FIELDS[k as usize]).filter(|f| f.is_of(p)).and_then(|f| any_value(p, f)) {
            change(&mut draft, who, k, v);
        }
    }
    apply(&draft, &[]);
    // (what may be spent has a floor and a ceiling, and hangs on the rest)
    for c in draft.iter().filter(|c| c.who == who && !matches!(FIELDS[c.field as usize].kind, Kind::Funds)) {
        let f = &FIELDS[c.field as usize];
        if f.now(p) != c.value {
            wrong += 1;
            linha(&format!("editor test: {} of the club {} is {} and not {}", f.key, club_called(club), f.now(p), c.value));
        }
    }
    if !draft.is_empty() && below(2) == 0 {
        undo_the_last();
        for (k, (a, b)) in before.iter().zip(&picture()).enumerate().filter(|(_, (a, b))| a != b) {
            wrong += 1;
            linha(&format!("editor test: {} of the club {} was {a} and is {b} after the undoing", FIELDS[(first + (k as u32)) as usize].key, club_called(club)));
        }
    }
    wrong
}

/// The day of an entry in the words of the game.
pub(crate) unsafe fn day_said(entry: &Json) -> String {
    json_day(entry.get("day")).map_or(String::new(), |day| spelled(day))
}

/// A new career or the start of a load: nothing is being edited.
pub(crate) fn forget() {
    end();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_in_the_file() {
        assert_eq!([true, false].map(|on| in_text(&section(on))), [Some(true), Some(false)]);
        assert_eq!(["EDITOR = Ligado # mine", "editor=off", "editor = maybe", "#editor = 1", ""].map(in_text), [Some(true), Some(false), None, None, None]);
        let file = confirmed_text("# mine\r\neditor = 1\r\nresolution = 1280x800\r\n", &[]);
        assert_eq!((in_text(&file), screen_size::in_text(&file)), (Some(true), Some((1280, 800))), "an OK of the screens of options keeps both");
        assert_eq!(in_text(&of_the_computer(&file, None, Some(false))), Some(false));
        assert!(unknown_lines(&file).is_empty());
    }

    #[test]
    fn bytes_go_to_the_save_and_back() {
        assert_eq!((unhex(&hex(&[0, 10, 255])), unhex("0a1"), unhex("zz")), (Some(vec![0, 10, 255]), None, None));
    }

    #[test]
    fn what_can_be_done_has_its_name() {
        let mut keys: Vec<&str> = DEEDS.iter().map(|d| d.key()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), DEEDS.len());
    }
}
