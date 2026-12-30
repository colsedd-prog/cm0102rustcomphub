//! Training by sessions (option `training_sessions`): in the morning, in the afternoon and in the evening each player of a
//! human's club does the general training, trains with the group of a coach, or rests. The general training is the manager's
//! and is the game's own: it gives and costs nothing here. A coach's group is for a few attributes, which go up little by
//! little, less the higher they are and never past a limit; it tires, and a player has as many sessions in a day as he bears
//! (his body, his determination, his professionalism): with more than that he gains nothing, and in the end he loses.
//! The game's own training goes on underneath (the ability by age, the injuries, the recovery): what is here comes on top of
//! it, once a day, with draws of its own (the ones of the game are not touched).
//! After the idea of Leonardo's CM_NicksDLL 1.4.
use super::central_gate::language;
use super::opt_club::{human_clubs, keep, keep_of, recall, recall_of, today};
use super::opt_club_tasks::{write, Link};
use super::*;
use cm0102_central::json::{object, Json};
use cm0102_central::lang::Lang;

pub(crate) static OPTIONS: &[GameOption] = &[GameOption { key: "training_sessions", label: "Training by sessions", choices: OFF_ON }];

/// What the career keeps: of each club its plan (`keep_of`), who played since the last turn of the day, and whether it was on.
const PLANS: &str = "training";
const PLAYED: &str = "training_played";
const ON: &str = "training_on";

/// The sessions of a day.
pub(crate) const PERIODS: u32 = 3;
pub(crate) const PERIOD_NAMES: [[&str; 2]; PERIODS as usize] = [["Morning", "Manhã"], ["Afternoon", "Tarde"], ["Evening", "Noite"]];
/// Who takes a session: a coach by his row, nobody (he rests), or the manager, for the general training.
pub(crate) const REST: i32 = -1;
pub(crate) const GENERAL: i32 = -2;
/// The most attributes of a group, players in it, and sessions of a coach in a day.
pub(crate) const MOST: u32 = 5;
pub(crate) const ROOM: u32 = 8;
const SESSIONS: u32 = 2;

/// An attribute that can be trained. Some are kept as they are read (1 to 20), the others against the player's ability; the ones
/// of the set pieces go up faster, and go down again without training.
pub(crate) struct Trained {
    at: u32,
    plain: bool,
    physical: bool,
    pub(crate) set_piece: bool,
    pub(crate) name: [&'static str; 2],
}

const fn relative(at: u32, name: [&'static str; 2]) -> Trained {
    Trained { at, plain: false, physical: false, set_piece: false, name }
}

const fn plain(at: u32, name: [&'static str; 2]) -> Trained {
    Trained { at, plain: true, physical: false, set_piece: false, name }
}

const fn body(at: u32, name: [&'static str; 2]) -> Trained {
    Trained { at, plain: true, physical: true, set_piece: false, name }
}

/// In the order of the bits of a group, which are in the saves: a new one goes at the end.
pub(crate) const ATTRIBUTES: [Trained; 25] = [
    relative(player_sheet::PASSING, ["Passing", "Passe"]),
    plain(player_sheet::TECHNIQUE, ["Technique", "Técnica"]),
    relative(player_sheet::DRIBBLING, ["Dribbling", "Drible"]),
    relative(player_sheet::FINISHING, ["Finishing", "Finalização"]),
    relative(player_sheet::CROSSING, ["Crossing", "Cruzamento"]),
    relative(player_sheet::HEADING, ["Heading", "Cabeceio"]),
    relative(player_sheet::MARKING, ["Marking", "Marcação"]),
    relative(player_sheet::TACKLING, ["Tackling", "Desarme"]),
    relative(player_sheet::POSITIONING, ["Positioning", "Posicionamento"]),
    body(player_sheet::STRENGTH, ["Strength", "Força"]),
    body(player_sheet::STAMINA, ["Stamina", "Resistência"]),
    body(player_sheet::PLAYER_PACE, ["Pace", "Velocidade"]),
    body(player_sheet::ACCELERATION, ["Acceleration", "Aceleração"]),
    body(player_sheet::AGILITY, ["Agility", "Agilidade"]),
    body(player_sheet::JUMPING, ["Jumping", "Impulsão"]),
    relative(player_sheet::HANDLING, ["Handling", "Jogo de mãos"]),
    relative(player_sheet::REFLEXES, ["Reflexes", "Reflexos"]),
    relative(player_sheet::ONE_ON_ONES, ["One on ones", "Um contra um"]),
    Trained { at: player_sheet::FREE_KICKS, plain: true, physical: false, set_piece: true, name: ["Free kicks", "Faltas"] },
    Trained { at: player_sheet::CORNERS, plain: true, physical: false, set_piece: true, name: ["Corners", "Escanteios"] },
    relative(player_sheet::LONG_SHOTS, ["Long shots", "Chutes longos"]),
    Trained { at: player_sheet::PENALTIES, plain: false, physical: false, set_piece: true, name: ["Penalties", "Pênaltis"] },
    relative(player_sheet::DECISIONS, ["Decisions", "Decisões"]),
    relative(player_sheet::MOVEMENT, ["Movement", "Movimentação"]),
    plain(player_sheet::TEAMWORK, ["Teamwork", "Trabalho em equipe"]),
];
/// The one of the list of the takers.
const PENALTIES_AT: u32 = 21;
/// The ones the manager may choose for a group of his own: not the set pieces, nor what is of the tactics alone.
pub(crate) const OF_ONES_OWN: [u32; 19] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 20];

const fn bits(of: &[u32]) -> u32 {
    let (mut mask, mut k) = (0, 0);
    while k < of.len() {
        mask |= 1 << of[k];
        k += 1;
    }
    mask
}

/// The kinds of training, by their number in the saves: the name and the attributes.
pub(crate) const KINDS: [([&str; 2], u32); 10] = [
    (["Defence", "Defesa"], bits(&[6, 7, 5, 8])),
    (["Full backs", "Laterais"], bits(&[4, 7, 11, 10])),
    (["Midfield", "Meio-campo"], bits(&[0, 1, 2, 10])),
    (["Attack", "Ataque"], bits(&[3, 5, 1, 12])),
    (["Goalkeepers", "Goleiros"], bits(&[15, 16, 17, 13])),
    (["Physical", "Físico"], bits(&[9, 14, 10, 11, 12])),
    (["Tactical", "Tático"], bits(&[22, 8, 23, 24])),
    (["Set pieces", "Bola parada"], bits(&[18, 19])),
    (["Penalties", "Pênaltis"], bits(&[21])),
    (["Your own", "Personalizado"], bits(&[0, 1, 3])),
];
const DEFENCE: u8 = 0;
const FULL_BACKS: u8 = 1;
const MIDFIELD: u8 = 2;
const ATTACK: u8 = 3;
const GOALKEEPERS: u8 = 4;
const PHYSICAL: u8 = 5;
const TACTICS: u8 = 6;
const PENALTIES: u8 = 8;
pub(crate) const OWN: u8 = 9;

pub(crate) const INTENSITIES: [[&str; 2]; 3] = [["Light", "Leve"], ["Medium", "Média"], ["Hard", "Forte"]];
/// Of each intensity: how tired it leaves a player and how much he gains.
const WEAR: [f64; 3] = [60.0, 140.0, 260.0];
const GAIN: [f64; 3] = [0.6, 1.0, 1.35];

/// The load the game keeps of a player who trains as ever.
const NEUTRAL: i32 = 0x32;

/// The group of a coach in one session of the day.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Group {
    pub(crate) coach: i32,
    pub(crate) period: u32,
    pub(crate) kind: u8,
    pub(crate) intensity: u8,
    pub(crate) attributes: u32,
}

/// What training gave a player in an attribute: the steps up, and how many of them he has lost again.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Step {
    attribute: u32,
    up: i32,
    lost: i32,
}

/// A player of the plan.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Trainee {
    pub(crate) id: i32,
    pub(crate) with: [i32; PERIODS as usize],
    /// The days in which he had more than he bears: up by one, down by two.
    over: i32,
    steps: Vec<Step>,
}

/// Who trains with whom, by the rows of the people.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Plan {
    pub(crate) groups: Vec<Group>,
    pub(crate) players: Vec<Trainee>,
    /// The day after a match: 0 everybody trains, 1 who played rests, 2 everybody rests.
    pub(crate) after_match: u8,
}

/// Why a plan may not be so.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum No {
    /// The group has its eight players.
    Room,
    /// The coach has his two sessions.
    Sessions,
    /// None, or more than five, of the attributes.
    Attributes,
}

/// A player as the assistant sees him: what he plays, how many sessions he bears and his age.
#[derive(Clone, Copy)]
pub(crate) struct Member {
    pub(crate) id: i32,
    pub(crate) kind: u8,
    pub(crate) bears: i32,
    pub(crate) age: i32,
}

impl Plan {
    fn json(&self) -> Json {
        let list = |n: &[i32]| Json::from(n.iter().map(|v| (*v as i64).into()).collect::<Vec<Json>>());
        let groups: Vec<Json> = self.groups.iter().map(|g| list(&[g.coach, g.period as i32, g.kind as i32, g.intensity as i32, g.attributes as i32])).collect();
        let player = |p: &Trainee| {
            let steps: Vec<i32> = p.steps.iter().flat_map(|s| [s.attribute as i32, s.up, s.lost]).collect();
            list(&[&[p.id, p.with[0], p.with[1], p.with[2], p.over][..], &steps].concat())
        };
        object([("groups", groups.into()), ("players", self.players.iter().map(player).collect::<Vec<_>>().into()), ("after_match", (self.after_match as i64).into())])
    }

    fn read(v: &Json) -> Plan {
        let numbers = |v: &Json| v.arr().iter().filter_map(|n| n.int()).map(|n| n as i32).collect::<Vec<i32>>();
        let group = |v: &Json| match numbers(v)[..] {
            [coach, period @ 0..=2, kind @ 0..=9, intensity @ 0..=2, attributes] => {
                Some(Group { coach, period: period as u32, kind: kind as u8, intensity: intensity as u8, attributes: attributes as u32 & ((1 << ATTRIBUTES.len()) - 1) })
            }
            _ => None,
        };
        let player = |v: &Json| match &numbers(v)[..] {
            [id, a, b, c, over, steps @ ..] => {
                let steps = steps.chunks_exact(3).filter(|s| (0..ATTRIBUTES.len() as i32).contains(&s[0]));
                Some(Trainee { id: *id, with: [*a, *b, *c], over: *over, steps: steps.map(|s| Step { attribute: s[0] as u32, up: s[1], lost: s[2] }).collect() })
            }
            _ => None,
        };
        Plan {
            groups: v.get("groups").arr().iter().filter_map(group).collect(),
            players: v.get("players").arr().iter().filter_map(player).collect(),
            after_match: v.get("after_match").int().filter(|n| (0..=2).contains(n)).unwrap_or(1) as u8,
        }
    }

    pub(crate) fn group(&self, coach: i32, period: u32) -> Option<&Group> {
        self.groups.iter().find(|g| g.coach == coach && g.period == period)
    }

    pub(crate) fn size(&self, coach: i32, period: u32) -> u32 {
        (self.players.iter().filter(|p| p.with[period as usize] == coach).count() as u32)
    }

    /// How many players a group takes: everybody at the penalties.
    pub(crate) fn room(kind: u8) -> u32 {
        if kind == PENALTIES { u32::MAX } else { ROOM }
    }

    /// What is wrong with a coach's day, when something is.
    fn wrong(&self, coach: i32) -> Option<No> {
        let of_his = |g: &&Group| g.coach == coach;
        if self.groups.iter().filter(of_his).any(|g| self.size(coach, g.period) > Self::room(g.kind)) {
            return Some(No::Room);
        }
        ((0..PERIODS).filter(|k| self.size(coach, *k) > 0).count() > (SESSIONS as usize)).then_some(No::Sessions)
    }

    /// Sends players to a session: a coach's group, the general training or rest. Nothing changes when it may not be.
    pub(crate) fn send(&mut self, who: &[i32], period: u32, to: i32) -> Result<(), No> {
        let mut new = self.clone();
        new.players.iter_mut().filter(|p| who.contains(&p.id)).for_each(|p| p.with[period as usize] = to);
        if let Some(no) = new.wrong(to) {
            return Err(no);
        }
        *self = new;
        Ok(())
    }

    /// Changes what a group does. Nothing changes when it may not be.
    pub(crate) fn set(&mut self, group: Group) -> Result<(), No> {
        if !(1..=MOST).contains(&group.attributes.count_ones()) {
            return Err(No::Attributes);
        }
        let mut new = self.clone();
        new.groups.iter_mut().filter(|g| g.coach == group.coach && g.period == group.period).for_each(|g| *g = group);
        if let Some(no) = new.wrong(group.coach) {
            return Err(no);
        }
        *self = new;
        Ok(())
    }

    /// The plan for the people who are at the club now: a coach who comes has his groups, still empty; a player who comes, or
    /// whose coach left, does the general training. `others`: who is at the club but not in the first team, and has no coach.
    fn follow(&mut self, players: &[i32], others: &[i32], coaches: &[i32]) {
        self.groups.retain(|g| coaches.contains(&g.coach));
        for (coach, period) in coaches.iter().flat_map(|c| (0..PERIODS).map(move |p| (*c, p))) {
            if self.group(coach, period).is_none() {
                self.groups.push(Group { coach, period, kind: DEFENCE, intensity: 1, attributes: KINDS[DEFENCE as u32 as usize].1 });
            }
        }
        self.players.retain(|p| players.contains(&p.id) || others.contains(&p.id));
        for p in &mut self.players {
            let away = others.contains(&p.id);
            p.with.iter_mut().filter(|to| **to >= 0 && (away || !coaches.contains(to))).for_each(|to| *to = GENERAL);
        }
        for id in players {
            if !self.players.iter().any(|p| p.id == *id) {
                self.players.push(Trainee { id: *id, with: [GENERAL, GENERAL, REST], over: 0, steps: Vec::new() });
            }
        }
    }

    /// What a player does in a day, in halves of a medium session.
    pub(crate) fn work(&self, with: &[i32; PERIODS as usize]) -> i32 {
        let of = |(period, to): (usize, &i32)| match *to {
            REST => 0,
            GENERAL => 1,
            coach => self.group(coach, period as u32).map_or(1, |g| g.intensity as i32 + 1),
        };
        with.iter().enumerate().map(of).sum()
    }

    /// The assistant sets everything up: in the morning, and in the afternoon for who had no room, each player with the best
    /// coach there is for what he plays, the young ones first; then the body, for who bears it; the general training for the
    /// rest. `coaches`: how good each is for each kind.
    pub(crate) fn by_the_assistant(&mut self, squad: &[Member], coaches: &[(i32, [i32; KINDS.len()])]) {
        for p in &mut self.players {
            p.with = [GENERAL, GENERAL, REST];
        }
        let mut squad: Vec<Member> = squad.to_vec();
        squad.sort_by_key(|m| (m.age, m.id));
        let mut waiting = squad.clone();
        for period in 0..2 {
            // the groups there are to be: the ones most players wait for first
            let mut left: Vec<u32> = (0..=GOALKEEPERS).map(|k| waiting.iter().filter(|m| m.kind == k).count()).map(|x| x as u32).collect();
            let mut kinds = Vec::new();
            while kinds.len() < coaches.len() {
                let Some(kind) = (0..left.len()).filter(|k| left[*k] > 0).max_by_key(|k| (left[*k], *k)) else { break };
                left[kind] = left[kind].saturating_sub(ROOM);
                kinds.push(kind as u8);
            }
            // (a medium session of each is what most of them bear)
            let trained = |plan: &Plan, m: &Member| plan.players.iter().any(|p| p.id == m.id && p.with[0] >= 0);
            let mut able: Vec<Member> = squad.iter().filter(|m| period == 1 && m.bears >= 2 && trained(self, m)).copied().collect();
            kinds.extend((0..able.len().div_ceil(ROOM as usize).min(coaches.len() - kinds.len())).map(|_| PHYSICAL));
            for (kind, coach) in kinds.iter().zip(best_of(&kinds, coaches)) {
                let from = if *kind == PHYSICAL { &mut able } else { &mut waiting };
                let who: Vec<i32> = from.iter().filter(|m| *kind == PHYSICAL || m.kind == *kind).take(ROOM as usize).map(|m| m.id).collect();
                from.retain(|m| !who.contains(&m.id));
                for g in self.groups.iter_mut().filter(|g| g.coach == coach && g.period == period) {
                    *g = Group { coach, period, kind: *kind, intensity: 1, attributes: KINDS[*kind as u32 as usize].1 };
                }
                self.players.iter_mut().filter(|p| who.contains(&p.id)).for_each(|p| p.with[period as usize] = coach);
            }
        }
        for m in squad.iter().filter(|m| m.bears == 1) {
            // one session of a coach is all he bears
            for p in self.players.iter_mut().filter(|p| p.id == m.id && p.with.iter().any(|c| *c >= 0)) {
                p.with.iter_mut().filter(|c| **c == GENERAL).for_each(|c| *c = REST);
            }
        }
    }
}

/// A coach for each group, no more than one each: of all the ways, the one with the most skill in all.
fn best_of(kinds: &[u8], coaches: &[(i32, [i32; KINDS.len()])]) -> Vec<i32> {
    fn go(kinds: &[u8], coaches: &[(i32, [i32; KINDS.len()])], taken: &mut Vec<u32>, sum: i32, best: &mut (i32, Vec<u32>)) {
        let Some(kind) = kinds.get(taken.len()) else {
            if sum > best.0 {
                *best = (sum, taken.clone());
            }
            return;
        };
        for k in 0..coaches.len() {
            if !taken.contains(&(k as u32)) {
                taken.push(k as u32);
                go(kinds, coaches, taken, sum + coaches[k].1[*kind as u32 as usize], best);
                taken.pop();
            }
        }
    }
    let mut best = (-1, Vec::new());
    go(kinds, coaches, &mut Vec::new(), 0, &mut best);
    best.1.into_iter().map(|k| coaches[k as usize].0).collect()
}

/// How many sessions a day a player bears, from 1 to 3: half by his body, half by his will; a boy and a veteran, one less.
fn bears_of(age: i32, body: [i32; 3], will: [i32; 2]) -> i32 {
    let worth = body.iter().sum::<i32>() as f64 / 6.0 + will.iter().sum::<i32>() as f64 / 4.0;
    let sessions = if worth >= 14.0 { 3 } else if worth >= 9.0 { 2 } else { 1 };
    (sessions - (age <= 16 || age >= 33) as i32).max(1)
}

/// The part of the chance that is left by how good he is at it already.
fn harder(shown: i32) -> f64 {
    match shown {
        ..=10 => 1.0,
        11..=14 => 0.6,
        15..=17 => 0.3,
        18..=19 => 0.1,
        _ => 0.0,
    }
}

/// The steps training may give in all: about four points at the set pieces, two or three at the rest.
fn limit(what: &Trained) -> i32 {
    match (what.set_piece, what.plain) {
        (true, true) => 4,
        (true, false) => 6,
        (false, true) => 3,
        (false, false) => 4,
    }
}

/// The draws of a day of a player, so that the same day gives the same.
struct Draw(u32);

impl Draw {
    fn new(day: i32, player: i32) -> Draw {
        let seed = (day as u32).wrapping_mul(2_654_435_761) ^ (player as u32).wrapping_mul(40_503) ^ 2_246_822_519;
        Draw(if seed == 0 { 0x9e37_79b9 } else { seed })
    }

    fn chance(&mut self, p: f64) -> bool {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        ((self.0 % 1_000_000) as f64) < p * 1e6
    }
}

/// How fast an age learns: the ability, and the attributes, which go on a little after it.
fn learns(age: i32) -> f64 {
    match age {
        ..=17 => 1.4,
        18..=19 => 1.25,
        20..=21 => 1.0,
        22..=23 => 0.65,
        24..=26 => 0.35,
        27..=29 => 0.12,
        _ => 0.0,
    }
}

fn sharpens(age: i32) -> f64 {
    match age {
        ..=21 => learns(age),
        22..=29 => 0.4,
        _ => 0.15,
    }
}

/// The days since a fixed one.
unsafe fn day_number() -> i32 {
    today() - cm0102_central::rounds::Day::new(1, 1, 2000)
}

/// Whether the option is on.
pub(crate) fn on() -> bool {
    option_on!("training_sessions")
}

pub(crate) unsafe fn id(p: Staff) -> i32 {
    read_i32(p.addr())
}

unsafe fn age(p: Staff) -> i32 {
    read_i8(p.addr() + staff::AGE) as i32
}

/// Whether a player is of the first team, as in the game's training.
pub(crate) unsafe fn of_the_first_team(p: Staff) -> bool {
    p.playing_squad() & playing_squad::RESERVES == 0
}

/// The players of a club, and its coaches, the assistant first. A grey player is no person of the database: he has no row in the tables
/// the training writes to.
unsafe fn people(club: Club) -> (Vec<Staff>, Vec<Staff>) {
    let players = (0..50).map(|k| Staff(club.squad(k))).filter(|p| !p.is_null() && read_i32(p.addr()) < read_i32(G_STAFF_COUNT) && !p.player().is_null());
    let staff = core::iter::once(club.assistant_manager()).chain((0..5).map(|k| club.coaches(k))).map(Staff);
    let mut coaches: Vec<Staff> = Vec::new();
    for c in staff.filter(|p| !p.is_null() && p.club_job() == club && !p.non_player().is_null()) {
        if !coaches.contains(&c) {
            coaches.push(c);
        }
    }
    (players.collect(), coaches)
}

/// The kind of training of what a player plays.
pub(crate) unsafe fn plays(p: Staff) -> u8 {
    let at = |place: u32| read_i8(p.player().addr() + place) as i32;
    let front = at(player_sheet::ATTACKER).max(at(player_sheet::ATTACKING_MIDFIELDER));
    let middle = at(player_sheet::MIDFIELDER).max(at(player_sheet::DEFENSIVE_MIDFIELDER));
    let back = at(player_sheet::DEFENDER).max(at(player_sheet::SWEEPER));
    if at(player_sheet::GOALKEEPER) >= 15 {
        GOALKEEPERS
    } else if at(player_sheet::WING_BACK) >= 15 || back >= front.max(middle) && at(player_sheet::CENTRAL) < 15 {
        FULL_BACKS
    } else if back >= front.max(middle) {
        DEFENCE
    } else if middle >= front {
        MIDFIELD
    } else {
        ATTACK
    }
}

pub(crate) unsafe fn bears(p: Staff) -> i32 {
    let player = p.player();
    bears_of(age(p), [player.stamina() as i32, player.strength() as i32, player.natural_fitness() as i32], [p.determination() as i32, p.professionalism() as i32])
}

/// The plan of a club, for the people who are there now. The first one is the assistant's.
pub(crate) unsafe fn plan_of(club: Club) -> Plan {
    let kept = recall_of(PLANS, club);
    let mut plan = Plan::read(&kept);
    let (players, coaches) = people(club);
    let (first, others): (Vec<Staff>, Vec<Staff>) = players.into_iter().partition(|p| of_the_first_team(*p));
    let ids = |all: &[Staff]| all.iter().map(|p| id(*p)).collect::<Vec<i32>>();
    plan.follow(&ids(&first), &ids(&others), &ids(&coaches));
    if kept.is_null() {
        ask_the_assistant(club, &mut plan);
    }
    plan
}

pub(crate) unsafe fn ask_the_assistant(club: Club, plan: &mut Plan) {
    let (players, coaches) = people(club);
    let squad: Vec<Member> = players.iter().filter(|p| of_the_first_team(**p)).map(|p| Member { id: id(*p), kind: plays(*p), bears: bears(*p), age: age(*p) }).collect();
    let coaches: Vec<(i32, [i32; KINDS.len()])> = coaches.iter().map(|c| (id(*c), core::array::from_fn(|k| level(*c, k as u8, false)))).collect();
    plan.by_the_assistant(&squad, &coaches);
}

pub(crate) unsafe fn keep_plan(club: Club, plan: &Plan) {
    keep_of(PLANS, club, plan.json());
}

/// A skill of a coach, from 1 to 20 as the screens show it.
unsafe fn skill(coach: Staff, raw: i8) -> i32 {
    exe::non_player_attribute_rating(coach.non_player().addr(), raw) as i32
}

/// How good a coach is for a kind of training, from 1 to 20; with the young, how he works with them counts too.
pub(crate) unsafe fn level(coach: Staff, kind: u8, young: bool) -> i32 {
    let n = coach.non_player();
    let own = match kind {
        GOALKEEPERS => skill(coach, n.coaching_gks()),
        TACTICS => skill(coach, n.tactics()),
        PHYSICAL => skill(coach, n.coaching()),
        ATTACK => (skill(coach, n.coaching()) + skill(coach, n.coaching_technique() as i8) + skill(coach, n.attacking())) / 3,
        _ => (skill(coach, n.coaching()) + skill(coach, n.coaching_technique() as i8)) / 2,
    };
    if young { (own * 6 + skill(coach, n.youngsters()) * 4) / 10 } else { own }.clamp(1, 20)
}

/// An attribute of a player as the screens show it, from 1 to 20.
unsafe fn shown(player: u32, what: &Trained) -> i32 {
    let raw = read_i8(player + what.at) as i32;
    if what.plain {
        raw
    } else if read_i8(player + player_sheet::GOALKEEPER) >= 14 {
        exe::player_attribute_rating(player, raw as u32) as i8 as i32
    } else {
        exe::player_attribute_rating_with_scaled_ability(player, raw as u32) as i8 as i32
    }
}

/// Moves an attribute by a step, up (1) or down (−1).
unsafe fn step(player: u32, what: &Trained, by: i32) {
    let raw = read_i8(player + what.at) as i32;
    write_i8(player + what.at, if what.plain { (raw + by).clamp(1, 20) } else { (raw + 4 * by).clamp(-125, 125) } as i8);
}

/// The physical record of a person.
unsafe fn physical_of(p: Staff) -> u32 {
    training_load_byte(read_usize(G_INJURY), p.addr() as *const i32) as u32 - physical_record::PRONENESS
}

/// Changes the condition; who is lower already than a training would leave him stays there.
unsafe fn condition(p: Staff, by: i32) {
    let at = physical_of(p) + physical_record::CONDITION;
    let now = read_i16(at) as i32;
    write_i16(at, (now + by).clamp(now.min(2500), 10_000) as i16);
}

/// What came of a day of a club, for the letters.
#[derive(Default)]
struct Came {
    /// Who went up, and in which attribute.
    better: Vec<(i32, u32)>,
    /// Who complains, and the coach whose way is too much, or nobody.
    complaints: Vec<(i32, i32)>,
}

/// The day of a player. `sizes`: how many there are in each of his groups; `played`: whether he played the day before.
unsafe fn day_of(p: Staff, trainee: &mut Trainee, plan: &Plan, played: bool, came: &mut Came) {
    let (years, player) = (age(p), p.player());
    let mut draw = Draw::new(day_number(), trainee.id);
    let frozen = opt_editor::is_frozen(trainee.id); // (he gets tired, but no better nor worse: the editor takes it back at the end of the day)
    let groups: Vec<Group> = (0..PERIODS).filter_map(|k| plan.group(trainee.with[k as usize], k).copied()).collect();
    // what he can take today, in halves of a session: a match takes one session of it
    let takes = 2 * (bears(p) - played as i32).max(1);
    let work = plan.work(&trainee.with);
    let too_much = work > takes && !groups.is_empty();
    exe::injury_set_training_load(read_usize(G_INJURY), p, if groups.is_empty() { NEUTRAL } else { (NEUTRAL + 6 * (work - 2) + 15 * too_much as i32).clamp(20, 100) } as u32);
    trainee.over = if too_much { trainee.over + 1 } else { (trainee.over - 2).max(0) };
    trainee.with.iter().filter(|to| **to == REST).for_each(|_| condition(p, 120));

    // the coaches spare who is injured or worn out
    let fit = exe::injury_get_condition(read_usize(G_INJURY), p.addr(), 1) as i32;
    if exe::injury_get_player_injury_status(read_usize(G_INJURY), p.addr()) == 0 && fit >= 50 {
        let body = (player.stamina() as i32 + player.strength() as i32 + player.natural_fitness() as i32) as f64;
        let costs = (1.5 - body / 60.0 * 0.7) * if years >= 33 { 1.35 } else if years >= 30 { 1.15 } else { 1.0 } * if too_much { 1.5 } else { 1.0 };
        for g in &groups {
            condition(p, -((WEAR[g.intensity as u32 as usize] * costs) as i32));
            if !too_much && !frozen {
                session(p, trainee, g, plan.size(g.coach, g.period), fit, &mut draw, came);
            }
        }
    }
    if trainee.over >= 7 && draw.chance(0.04) {
        // his morale goes, and he says so
        let at = player.addr() + player_sheet::PLAYER_MORALE;
        if read_i8(at) > 1 {
            write_i8(at, read_i8(at) - 1);
        }
        let hard = |g: &&Group| skill(staff_at(g.coach as i32), staff_at(g.coach as i32).non_player().man_handling() as i8) < 8;
        came.complaints.push((trainee.id, groups.iter().find(hard).map_or(REST, |g| g.coach)));
    }
    if trainee.over >= 21 && draw.chance(0.04) && !frozen {
        // and in the end his body
        let parts = [11, 12, 10, 9, 13];
        step(player.addr(), &ATTRIBUTES[parts[(draw.0 as u32 % (parts.len() as u32)) as usize]], -1);
    }
    // a set piece nobody works on goes down again, to half of what was won
    let trained = groups.iter().fold(0, |all, g| all | g.attributes);
    for s in &mut trainee.steps {
        let what = &ATTRIBUTES[s.attribute as usize];
        if what.set_piece && trained >> s.attribute & 1 == 0 && s.lost < s.up / 2 && draw.chance(1.0 / 60.0) && !frozen {
            step(player.addr(), what, -1);
            s.lost += 1;
        }
    }
}

/// What a session gives.
unsafe fn session(p: Staff, trainee: &mut Trainee, g: &Group, together: u32, fit: i32, draw: &mut Draw, came: &mut Came) {
    let (coach, player, years) = (staff_at(g.coach as i32), p.player(), age(p));
    let taught = 0.4 + level(coach, g.kind, years <= 21) as f64 / 20.0;
    let effort = 0.6 + (p.determination() as i32 + 2 * player.work_rate() as i32) as f64 / 60.0 * 0.8;
    let all = taught * effort * GAIN[g.intensity as u32 as usize] * if together <= 4 { 1.25 } else { 1.0 } * if fit < 70 { 0.5 } else { 1.0 };
    let chosen: Vec<u32> = (0..ATTRIBUTES.len()).filter(|k| g.attributes >> k & 1 != 0).map(|x| x as u32).collect();
    // the ability comes with what is played with, not with the set pieces
    let (ability, potential) = (player.current_ability() as i32, player.potential_ability() as i32);
    if chosen.iter().any(|k| !ATTRIBUTES[*k as usize].set_piece) && ability < potential.min(200) && draw.chance(0.004 * learns(years) * ((potential - ability) as f64 / 40.0).min(1.0) * all) {
        player.set_current_ability((ability + 1) as _);
    }
    for &k in &chosen {
        let what = &ATTRIBUTES[k as usize];
        let chance = match (what.set_piece, what.plain) {
            (true, true) => 0.006,
            (true, false) => 0.011,
            (false, true) => 0.0033,
            (false, false) => 0.0065,
        } * if what.set_piece { 1.0 } else { sharpens(years) } * if what.physical && years >= 30 { 0.3 } else { 1.0 };
        let known = trainee.steps.iter().position(|s| s.attribute == k);
        let s = known.map_or(Step { attribute: k, up: 0, lost: 0 }, |n| trainee.steps[n]);
        // (what was lost comes back sooner)
        let p = chance * all * (3.0 / chosen.len() as f64).min(1.5) * harder(shown(player.addr(), what)) * if s.lost > 0 { 2.0 } else { 1.0 };
        if s.lost == 0 && s.up >= limit(what) || !draw.chance(p) {
            continue;
        }
        step(player.addr(), what, 1);
        let s = if s.lost > 0 { Step { lost: s.lost - 1, ..s } } else { Step { up: s.up + 1, ..s } };
        match known {
            Some(n) => trainee.steps[n] = s,
            None => trainee.steps.push(s),
        }
        came.better.push((trainee.id, k));
    }
}

/// Who played a match, told by the match (`Injury::apply_match_effects`).
pub(crate) unsafe fn played(person: i32) {
    // (only the squads of the managers: a day has thousands of others)
    if on() && human_clubs().iter().any(|(_, club)| (0..50).any(|k| club.squad(k) == staff_at(person as i32).addr())) {
        let mut all: Vec<Json> = recall(PLAYED, |all| all.arr().to_vec());
        all.push((person as i64).into());
        keep(PLAYED, all.into());
    }
}

/// The turn of the day: the three sessions of the day are done.
pub(crate) unsafe fn day() {
    if !on() {
        // back to the game's own: nobody keeps the load of a plan
        if recall(ON, |v| v.bool()) == Some(true) {
            for (_, club) in human_clubs() {
                people(club).0.iter().for_each(|p| exe::injury_set_training_load(read_usize(G_INJURY), *p, NEUTRAL as u32));
            }
            keep(ON, Json::Null);
            keep(PLAYED, Json::Null);
        }
        return;
    }
    keep(ON, true.into());
    let who: Vec<i32> = recall(PLAYED, |all| all.arr().iter().filter_map(|n| n.int()).map(|n| n as i32).collect());
    keep(PLAYED, Json::Null);
    let mut done: Vec<Club> = Vec::new();
    for (_, club) in human_clubs() {
        if done.contains(&club) {
            continue; // two managers at one club
        }
        done.push(club);
        let mut plan = plan_of(club);
        let now = plan.clone();
        let after_match = now.players.iter().any(|p| who.contains(&p.id));
        let mut came = Came::default();
        for trainee in plan.players.iter_mut().filter(|t| of_the_first_team(staff_at(t.id as i32))) {
            let played = who.contains(&trainee.id);
            let kept = trainee.with;
            if after_match && (now.after_match == 2 || now.after_match == 1 && played) {
                trainee.with = [REST; PERIODS as usize];
            }
            day_of(staff_at(trainee.id as i32), trainee, &now, played, &mut came);
            trainee.with = kept;
        }
        keep_plan(club, &plan);
        letters::after(club, &plan, came);
    }
}

#[path = "club_training_letters.rs"]
mod letters;

#[cfg(test)]
mod tests {
    use super::*;

    fn plan() -> Plan {
        let mut plan = Plan::read(&Json::Null);
        plan.follow(&(10..22).collect::<Vec<_>>(), &[], &[1, 2]);
        plan
    }

    #[test]
    fn who_comes_does_the_general_training_and_who_leaves_leaves_no_trace() {
        let mut plan = plan();
        assert_eq!((plan.groups.len(), plan.after_match), (6, 1), "each coach has a group in each session");
        assert_eq!(plan.players[0].with, [GENERAL, GENERAL, REST]);
        assert_eq!(plan.send(&[10, 11], 0, 2), Ok(()));
        plan.players[0].steps.push(Step { attribute: 21, up: 3, lost: 1 });
        plan.players[0].over = 4;
        assert_eq!(plan.send(&[12], 0, 1), Ok(()));
        plan.follow(&[10, 30], &[12], &[1]);
        assert_eq!(plan.players.iter().map(|p| (p.id, p.with[0])).collect::<Vec<_>>(), [(10, GENERAL), (12, GENERAL), (30, GENERAL)], "a coach left, most players, and one is in the reserves");
        assert_eq!(Plan::read(&Json::parse(&plan.json().text()).unwrap()), plan, "as it goes to the save and back");
    }

    #[test]
    fn a_coach_has_eight_players_and_two_sessions() {
        let mut plan = plan();
        let nine: Vec<i32> = (10..19).collect();
        assert_eq!(plan.send(&nine, 0, 1), Err(No::Room));
        assert_eq!(plan.send(&nine[..8], 0, 1), Ok(()));
        assert_eq!(plan.send(&[19], 1, 1), Ok(()));
        assert_eq!(plan.send(&[20], 2, 1), Err(No::Sessions));
        let shots = Group { coach: 2, period: 0, kind: PENALTIES, intensity: 0, attributes: KINDS[PENALTIES as u32 as usize].1 };
        assert_eq!(plan.set(shots), Ok(()));
        assert_eq!(plan.send(&(10..22).collect::<Vec<_>>(), 0, 2), Ok(()), "the whole squad at the penalties");
        assert_eq!(plan.set(Group { kind: ATTACK, attributes: KINDS[ATTACK as u32 as usize].1, ..shots }), Err(No::Room), "and then not at anything else");
        assert_eq!(plan.set(Group { coach: 1, kind: OWN, attributes: 0b11_1111, ..shots }), Err(No::Attributes));
        assert!(KINDS.iter().all(|(_, mask)| (1..=MOST).contains(&mask.count_ones())));
    }

    #[test]
    fn what_a_player_bears() {
        assert_eq!(bears_of(18, [18, 19, 17], [17, 16]), 3, "strong and willing");
        assert_eq!(bears_of(22, [12, 12, 12], [11, 12]), 2);
        assert_eq!(bears_of(22, [9, 8, 9], [5, 4]), 1, "he does not like it");
        assert_eq!(bears_of(34, [18, 19, 17], [17, 16]), 2, "nor does he at 34");
        assert_eq!(bears_of(16, [9, 8, 9], [5, 4]), 1, "never none");
    }

    #[test]
    fn the_work_of_a_day() {
        let mut plan = plan();
        assert_eq!(plan.work(&[GENERAL, GENERAL, REST]), 2);
        assert_eq!(plan.work(&[1, 2, REST]), 4, "two medium sessions");
        assert_eq!(plan.set(Group { coach: 1, period: 0, kind: DEFENCE, intensity: 2, attributes: KINDS[0].1 }), Ok(()));
        assert_eq!(plan.work(&[1, GENERAL, REST]), 4);
    }

    #[test]
    fn the_assistant_keeps_to_the_rules() {
        let mut plan = plan();
        let squad: Vec<Member> = (0..12).map(|k| Member { id: 10 + k, kind: [DEFENCE, MIDFIELD, ATTACK, GOALKEEPERS][(k as u32 % 4) as usize], bears: 1 + k % 3, age: 17 + k }).collect();
        let mut one = [12; KINDS.len()];
        one[GOALKEEPERS as u32 as usize] = 18;
        plan.by_the_assistant(&squad, &[(1, one), (2, [11; KINDS.len()])]);
        assert_eq!((plan.wrong(1), plan.wrong(2)), (None, None));
        for m in &squad {
            let p = plan.players.iter().find(|p| p.id == m.id).unwrap();
            assert!(plan.work(&p.with) <= 2 * m.bears, "{:?} for one who bears {}", p.with, m.bears);
        }
        let with_a_coach = plan.players.iter().filter(|p| p.with.iter().any(|c| *c >= 0)).count();
        assert_eq!(with_a_coach, 12, "two coaches, two sessions, four kinds of three");
        let of_the_goal = plan.groups.iter().find(|g| g.kind == GOALKEEPERS).unwrap();
        assert_eq!(of_the_goal.coach, 1, "the best one for it");
    }

    #[test]
    fn it_gets_harder_and_stops() {
        assert!((1..20).all(|v| harder(v) >= harder(v + 1)) && harder(20) == 0.0);
        assert!(ATTRIBUTES.iter().all(|a| (3..=6).contains(&limit(a))));
    }

    #[test]
    fn the_draws_are_as_likely_as_they_say() {
        let hits = (0..200_000).filter(|k| Draw::new(740_000 + k % 1100, k / 1100).chance(0.01)).count();
        assert!((1700..2300).contains(&hits), "{hits} in 200000 at 1%");
        assert_eq!(Draw::new(5, 7).chance(0.5), Draw::new(5, 7).chance(0.5));
    }
}
