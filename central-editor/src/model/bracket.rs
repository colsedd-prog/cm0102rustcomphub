//! The stages of a competition as a diagram: columns from left to right, groups and ties as boxes, who comes from where,
//! and the closing of the season below.

use super::say::{amount, sentence};
use super::stages::{block_of, blocks, drawn, groups_of, ordinal, played, side, ties, words, Block, Names, FIXED};
use super::tree::cited;
use crate::hub::json::Json;
use crate::hub::lang::{pick, Lang};
use crate::hub::menu::text;
use crate::hub::schema::competition::STAGE;
use crate::hub::schema::words::{ROUND_NAMES, STAGE_NAMES};
use crate::hub::schema::{chosen, Code, Kind};
use crate::hub::sides::List;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    League,
    Group,
    Tie,
}

pub struct Line {
    pub text: String,
    /// Where the place is in the file, for the ones that can change places with another.
    pub path: Option<String>,
}

pub struct Item {
    pub title: String,
    pub lines: Vec<Line>,
    pub shape: Shape,
    /// The boxes its clubs come from.
    pub from: Vec<usize>,
    /// The stage, by its place among the blocks; `None` for the main table and the play-off outside the stages.
    pub block: Option<usize>,
    /// It is played only when clubs end level.
    pub if_level: bool,
}

/// A box with more lines than this has the places that run on in one.
const MANY_LINES: usize = 12;

pub struct Column {
    pub title: String,
    pub notes: Vec<String>,
    pub items: Vec<usize>,
    /// The clubs come from the column before, without saying who from where.
    pub follows: bool,
}

#[derive(Default)]
pub struct Bracket {
    pub columns: Vec<Column>,
    pub items: Vec<Item>,
    /// What happens when the season closes.
    pub end: Vec<String>,
    /// The name of each number the game gives the stages, with how many ties the last round has (none in a table).
    pub numbers: Vec<(i64, String, i64)>,
    /// The stages that are only in the calendar, by their places among the blocks, with their names.
    idle: Vec<(usize, String)>,
}

impl Bracket {
    /// The stage that has the whole column, when only one does.
    pub fn stage_of(&self, column: &Column) -> Option<usize> {
        let stage = self.items[*column.items.first()?].block;
        stage.filter(|_| column.items.iter().all(|i| self.items[*i].block == stage))
    }

    /// The heading of a stage: its column's, or its box's when others share the column.
    pub fn title(&self, block: usize) -> Option<&str> {
        if let Some(x) = self.idle.iter().find(|x| x.0 == block) {
            return Some(&x.1);
        }
        let i = self.items.iter().position(|i| i.block == Some(block))?;
        let column = self.columns.iter().find(|c| c.items.contains(&i))?;
        Some(if self.stage_of(column).is_some() { &column.title } else { &self.items[i].title })
    }
}

/// More ties than this in a round are drawn as one box.
const MAX_BOXES: i64 = 8;
/// The names of a match for the third place.
pub(super) const THIRD: [i64; 2] = [140, 310];

fn code(codes: &[Code], v: &Json, lang: Lang) -> Option<String> {
    let n = v.int().filter(|n| *n != 0)?;
    codes.iter().find(|c| c.0 == n).map(|c| pick(lang, c.1, c.2).to_string())
}

/// The word a stage has for one of its members, as the forms show it.
fn word(stage: &Json, key: &str, lang: Lang) -> Option<String> {
    let v = stage.get(key);
    let Kind::Choice(words) = chosen(STAGE.iter().find(|f| f.key == key)?.kind, v) else { return None };
    words.iter().find(|w| Some(w.0) == v.str()).map(|w| pick(lang, w.1, w.2).to_string())
}

/// The day and the year of the first of these rounds.
fn start(rounds: &Json) -> Option<(&str, i64)> {
    let first = rounds.arr().first()?;
    Some((first.get("date").str()?, first.get("year").int().unwrap_or(0)))
}

fn plain(text: String) -> Line {
    Line { text, path: None }
}

/// A side of a stage: its place in the list of those that enter, what it says and the boxes its clubs come from.
type Enters = (i64, Line, Vec<usize>);

fn lines_and_origins(sides: impl IntoIterator<Item = Enters>) -> (Vec<Line>, Vec<usize>) {
    let (lines, from): (Vec<Line>, Vec<Vec<usize>>) = sides.into_iter().map(|e| (e.1, e.2)).unzip();
    (lines, from.concat())
}

/// "20 clubs", "1 tie".
pub fn counted(n: i64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// How many times each pair meets, in words.
pub fn legs_in_words(n: i64, lang: Lang) -> String {
    match n {
        1 => pick(lang, "single round robin", "turno único").to_string(),
        2 => pick(lang, "home and away", "turno e returno").to_string(),
        n => format!("{n} {}", pick(lang, "legs", "turnos")),
    }
}

/// The stretch of the main table a stage counts: "rounds 1 to 15 of the table".
pub fn stretch(stage: &Json, lang: Lang) -> Option<String> {
    let [first, last] = stage.get("rounds_from_main").arr() else { return None };
    Some(format!("{} {} {} {} {}", pick(lang, "rounds", "rodadas"), first.int()?, pick(lang, "to", "a"), last.int()?, pick(lang, "of the table", "da tabela")))
}

/// The name a file gives a stage, in one text for both languages or in each.
fn label(stage: &Json, lang: Lang) -> Option<&str> {
    let said = stage.at("labels.stage");
    said.str().or(said.get(pick(lang, "en", "pt")).str()).or(said.get("en").str()).filter(|s| !s.is_empty())
}

struct Maker<'a> {
    file: &'a Json,
    /// The name of a competition.
    name: &'a dyn Fn(&str) -> String,
    league: bool,
    blocks: Vec<Block>,
    lang: Lang,
    out: Bracket,
    /// The boxes that have a number of the game, with it.
    numbered: Vec<(i64, usize)>,
    /// The names of the groups that are drawn as one box, by their numbers.
    grouped: Vec<(i64, String)>,
    /// The stage being drawn.
    block: Option<usize>,
}

impl Maker<'_> {
    fn t(&self, en: &'static str, pt: &'static str) -> String {
        pick(self.lang, en, pt).to_string()
    }

    fn item(&mut self, title: String, lines: Vec<Line>, shape: Shape, mut from: Vec<usize>) -> usize {
        from.sort_unstable();
        from.dedup();
        let if_level = self.block.is_some_and(|b| self.file.get("stages").arr()[self.blocks[b].at].has("tie_matches"));
        let mut lines = if lines.len() > MANY_LINES { self.joined(lines) } else { lines };
        if if_level {
            lines.push(plain(self.t("only if clubs end level", "só se houver empate")));
        }
        self.out.items.push(Item { title, lines, shape, from, block: self.block, if_level });
        self.out.items.len() - 1
    }

    /// The lines with the places of a list that run on in one: "29th to 42nd of the entrants".
    fn joined(&self, lines: Vec<Line>) -> Vec<Line> {
        let of = |l: &Line| l.path.as_ref().and_then(|p| self.file.at(p).str()).and_then(side).map(|s| (s.of, s.list, s.nth as i64));
        let mut out = Vec::new();
        let mut i = 0;
        while i < lines.len() {
            let mut end = i;
            if let Some((comp, list, first)) = of(&lines[i]) {
                let step = lines.get(i + 1).and_then(of).map_or(0, |x| x.2 - first);
                while step.abs() == 1 && lines.get(end + 1).and_then(of) == Some((comp, list, first + step * (end + 1 - i) as i64)) {
                    end += 1;
                }
                let (a, b) = (first.min(first + step * (end - i) as i64), first.max(first + step * (end - i) as i64));
                if let Some(rest) = lines[i].text.strip_prefix(&ordinal(first, self.lang)).filter(|_| end > i + 1) {
                    out.push(plain(format!("{} {} {}{rest}", ordinal(a, self.lang), pick(self.lang, "to", "ao"), ordinal(b, self.lang))));
                    i = end + 1;
                    continue;
                }
            }
            out.push(Line { text: lines[i].text.clone(), path: lines[i].path.clone() });
            i += 1;
        }
        out
    }

    /// The group, the box or the column a stage's number is in.
    fn name_of(&self, number: i64) -> Option<String> {
        if let Some(group) = self.grouped.iter().find(|g| g.0 == number) {
            return Some(group.1.clone());
        }
        let mine: Vec<usize> = self.numbered.iter().filter(|x| x.0 == number).map(|x| x.1).collect();
        let column = self.out.columns.iter().find(|c| c.items.iter().any(|i| mine.contains(i)))?;
        Some(if mine.len() == 1 && column.items.len() > 1 { self.out.items[mine[0]].title.clone() } else { column.title.clone() })
    }

    /// The stage of a number.
    fn stage(&self, number: i64) -> &Json {
        block_of(&self.blocks, number).map_or(&Json::Null, |b| &self.file.get("stages").arr()[self.blocks[b].at])
    }

    fn words(&self, place: &str) -> String {
        words(place, &Names { stage: &|n| Some((self.name_of(n)?, ties(self.stage(n)))), comp: self.name, league: self.league, short: true, lang: self.lang })
    }

    fn line(&self, place: &str, path: String) -> Line {
        Line { text: self.words(place), path: Some(path) }
    }

    /// The boxes of a number: all of its stage, or the one of a tie of its last round when each has its own.
    fn boxes(&self, number: i64, tie: Option<usize>) -> Vec<usize> {
        let all: Vec<usize> = self.numbered.iter().filter(|x| x.0 == number).map(|x| x.1).collect();
        tie.and_then(|t| all.get(t)).map_or(all.clone(), |i| vec![*i])
    }

    /// The boxes of the competition's own table: the main one or, in a cup with groups, the first of them.
    fn own_table(&self) -> Vec<usize> {
        let first = self.boxes(-1, None);
        if first.is_empty() { self.table() } else { first }
    }

    /// The boxes a place comes from: those of its stage ("stage:2:3" and "2:v3" only of its 3rd tie), or the main table.
    fn origin(&self, place: &str) -> Vec<usize> {
        if let Some(s) = side(place) {
            return match s.list {
                _ if s.of.is_some() => Vec::new(),
                List::Table | List::Band(_) | List::Group(_) => self.own_table(),
                List::Entrant => self.table(),
                // the tables the season starts with share the first column
                List::Best(..) | List::Thirds => self.out.columns.first().map(|c| c.items.clone()).unwrap_or_default(),
                List::StageBand(k, _) | List::StageGroup(k, _) => self.boxes(k as i64, None),
                // the winners, then the losers
                List::Stage(k) => {
                    let ties = ties(self.stage(k as i64)) as usize;
                    let one_each = ties > 0 && self.boxes(k as i64, None).len() == ties;
                    self.boxes(k as i64, one_each.then(|| (s.nth - 1) % ties))
                }
            };
        }
        let place = place.split('@').next().unwrap_or("");
        let Some((a, b)) = place.split_once(':') else { return self.table() };
        let Some(k) = a.strip_prefix('e').unwrap_or(a).parse::<i64>().ok().filter(|k| *k >= 0 || self.numbered.iter().any(|x| x.0 == *k)) else {
            return if a == "-1" || a.starts_with('g') || self.league && a == "L" { self.table() } else { Vec::new() };
        };
        self.boxes(k, b.strip_prefix(['v', 'p']).and_then(|n| n.parse::<usize>().ok()?.checked_sub(1)))
    }

    /// The sides of a list, in the order they enter.
    fn sides(&self, list: &Json, path: &str) -> Vec<Enters> {
        let mut entered = 0;
        list.arr().iter().enumerate().map(|(i, s)| {
            let (at, count) = (entered, s.get("count").int());
            entered += count.unwrap_or(1);
            match (s.str(), s.at("first_of.0").str()) {
                (Some(place), _) => (at, self.line(place, format!("{path}.{i}")), self.origin(place)),
                // the first of some clubs without a place
                (_, Some(place)) => {
                    let mut line = self.line(place, format!("{path}.{i}.first_of.0"));
                    line.text += pick(self.lang, ", or the next one", ", ou o próximo");
                    (at, line, self.origin(place))
                }
                // clubs of a division that is not played
                _ => {
                    let clubs = count.map_or(self.t("clubs", "clubes"), |n| counted(n, pick(self.lang, "club", "clube"), pick(self.lang, "clubs", "clubes")));
                    (at, plain(format!("{clubs} {}", pick(self.lang, "from outside", "de fora"))), Vec::new())
                }
            }
        }).collect()
    }

    /// Who plays a table, when its stage says it place by place: one list, one of some lists, or a draw.
    fn table_sides(&self, stage: &Json, path: &str) -> Vec<Enters> {
        let (sides, lists) = (stage.get("sides"), stage.at("sides.one_of").arr());
        let drawn = sides.get("drawn");
        let mut out = match (lists.first(), drawn.arr().first()) {
            (Some(one), _) => self.sides(one, &format!("{path}.one_of.0")),
            (_, Some(Json::Arr(_))) => drawn.arr().iter().enumerate().flat_map(|(i, pot)| self.sides(pot, &format!("{path}.drawn.{i}"))).collect(),
            (_, Some(_)) => self.sides(drawn, &format!("{path}.drawn")),
            _ => return self.sides(sides, path),
        };
        let how = if lists.is_empty() { self.t("drawn", "por sorteio") } else { format!("{} {} {}", pick(self.lang, "one of", "uma de"), lists.len(), pick(self.lang, "lists, drawn", "listas, por sorteio")) };
        out.push((0, plain(how), Vec::new()));
        out
    }

    fn table(&self) -> Vec<usize> {
        self.out.items.first().filter(|i| i.block.is_none()).map(|_| 0).into_iter().collect()
    }

    /// The main table, when the competition plays one.
    fn main_table(&mut self) {
        let f = self.file;
        let league = matches!(f.at("class.type").str(), Some("league" | "friendly_league"));
        let played = f.at("table.screen").str() != Some("fases") && (league || !f.at("calendar.rounds").arr().is_empty());
        if !played && !self.blocks.is_empty() {
            return;
        }
        let mut lines = Vec::new();
        if let Some(n) = f.at("table.clubs").int() {
            lines.push(plain(counted(n, pick(self.lang, "club", "clube"), pick(self.lang, "clubs", "clubes"))));
        }
        if let Some(n) = f.at("rules.legs").int().filter(|n| *n > 0) {
            lines.push(plain(legs_in_words(n, self.lang)));
        }
        if let Some(n) = f.at("groups.count").int().filter(|n| *n > 1) {
            lines.push(plain(format!("{n} {}", pick(self.lang, "groups", "grupos"))));
        }
        let title = if league { self.t("League", "Liga") } else { self.t("Entrants", "Participantes") };
        let i = self.item(title, lines, Shape::League, Vec::new());
        let title = self.t("Main table", "Tabela principal");
        let notes = self.since(f.at("calendar.rounds"));
        self.out.columns.push(Column { title, notes, items: vec![i], follows: false });
    }

    /// "from 22/08", for a table.
    fn since(&self, rounds: &Json) -> Vec<String> {
        start(rounds).map(|d| format!("{} {}", pick(self.lang, "from", "a partir de"), d.0)).into_iter().collect()
    }

    fn title_of(&self, stage: &Json, at: usize) -> String {
        label(stage, self.lang).map(str::to_string).or_else(|| ["label", "division_code", "word_3a"].iter().find_map(|k| code(STAGE_NAMES, stage.get(k), self.lang)))
            .or_else(|| word(stage, "name", self.lang)).or_else(|| stage.get("name").str().map(str::to_string)).or_else(|| word(stage, "role", self.lang))
            .unwrap_or_else(|| format!("{} {}", pick(self.lang, "Stage", "Fase"), at + 1))
    }

    fn table_stage(&mut self, b: usize, stage: &Json) {
        let title = self.title_of(stage, b);
        let mut lines = Vec::new();
        if let Some(n) = stage.get("clubs").int() {
            lines.push(plain(counted(n, pick(self.lang, "club", "clube"), pick(self.lang, "clubs", "clubes"))));
        }
        if let Some(n) = stage.get("legs").int().filter(|n| *n > 0) {
            lines.push(plain(legs_in_words(n, self.lang)));
        }
        let half = stretch(stage, self.lang);
        lines.extend(half.clone().into_iter().chain(self.at_stake(stage)).map(plain));
        let moves = [("direct", ("promoted", "promoted", "sobe", "sobem")), ("relegated", ("relegated", "relegated", "cai", "caem"))];
        lines.extend(moves.iter().filter(|_| stage.get("decides").str() == Some("places")).filter_map(|(k, w)| Some(plain(self.count_of(stage.get("places").get(k).int().filter(|n| *n > 0)?, w.0, w.1, w.2, w.3)))));
        // the groups of a league are tables played side by side, and the halves of its season come from the same one
        let last = self.out.columns.last().and_then(|c| c.items.first()).copied().filter(|&i| self.out.items[i].shape != Shape::Tie);
        let beside = last.filter(|&i| {
            let other = self.out.items[i].block.map(|k| &self.file.get("stages").arr()[self.blocks[k].at]);
            let (rounds, phase) = other.map_or((self.file.at("calendar.rounds"), Some(0)), |s| (s.get("rounds"), s.get("phase").int()));
            half.is_some() && other.is_some_and(|s| s.has("rounds_from_main")) || stage.get("role").str() == Some("conference") || start(stage.get("rounds")).is_some_and(|d| start(rounds) == Some(d)) || stage.get("phase").int().is_some_and(|p| phase == Some(p))
        });
        // one box stands for all the clubs only when it is the column before
        let table = if self.out.columns.len() == 1 && self.out.columns[0].items.len() == 1 { self.table() } else { Vec::new() };
        let (named, origins) = lines_and_origins(self.table_sides(stage, &format!("stages.{}.sides", self.blocks[b].at)));
        let from = if named.is_empty() { beside.map_or(table, |i| self.out.items[i].from.clone()) } else { origins };
        lines.extend(named);
        let i = self.item(title.clone(), lines, Shape::Group, from);
        self.numbered.push((self.blocks[b].first(), i));
        match beside {
            Some(first) => {
                if self.out.items[first].block.is_none() {
                    self.out.items[first].title = self.t("Main table", "Tabela principal");
                }
                let title = if half.is_some() { self.t("Halves of the season", "Turnos") } else { self.t("Groups", "Grupos") };
                let column = self.out.columns.last_mut().unwrap();
                column.title = title;
                column.items.push(i);
            }
            None => {
                let follows = self.out.items[i].from.is_empty();
                self.out.columns.push(Column { title, notes: self.since(stage.get("rounds")), items: vec![i], follows });
            }
        }
    }

    /// "at stake: the title"
    fn at_stake(&self, stage: &Json) -> Option<String> {
        word(stage, "decides", self.lang).map(|w| format!("{}: {}", pick(self.lang, "at stake", "em jogo"), w.to_lowercase()))
    }

    fn groups(&mut self, b: usize, stage: &Json) {
        let block = self.blocks[b].clone();
        let lists = groups_of(stage);
        let names = stage.at("labels.groups").arr();
        let lang = self.lang;
        let name = |i: usize| -> String {
            // the game names a group by the base and the number of its stage, which may start at -1
            let of_stage = stage.get("label_base").int().and_then(|n| Some(n + block.numbers.get(i)?));
            let coded = of_stage.or(stage.get("label").int().filter(|_| block.count() == 1)).map(Json::from);
            names.get(i).and_then(|n| text(n, lang)).map(str::to_string).or_else(|| coded.and_then(|c| code(STAGE_NAMES, &c, lang)))
                .unwrap_or_else(|| format!("{} {}", pick(lang, "Group", "Grupo"), i + 1))
        };
        let size = stage.get("size");
        let through = stage.get("qualify").int().or(stage.at("bands.0").int()).filter(|n| *n > 0);
        let through = through.map(|n| counted(n, pick(lang, "goes through", "passa"), pick(lang, "go through", "passam")));
        let mut items = Vec::new();
        if lists.is_empty() {
            let of = |size: &Json| amount(size, pick(lang, "team", "time"), pick(lang, "teams", "times"), lang).into_iter().chain(through.clone()).map(plain).collect::<Vec<_>>();
            let unknown = stage.get("count").str();
            if unknown.is_some() || block.count() > MAX_BOXES {
                if unknown.is_none() {
                    self.grouped.extend(block.numbers.iter().enumerate().map(|(i, n)| (*n, name(i))));
                }
                let mut lines = of(size);
                lines.insert(0, plain(unknown.map_or_else(|| format!("{} {}", block.count(), pick(lang, "groups", "grupos")), |s| sentence(s, lang).to_string())));
                let title = self.t("Groups", "Grupos");
                items.push(self.item(title, lines, Shape::Group, Vec::new()));
            } else {
                for i in 0..block.count() as usize {
                    let (title, lines) = (name(i), of(size.arr().get(i).unwrap_or(size)));
                    items.push(self.item(title, lines, Shape::Group, Vec::new()));
                }
            }
        }
        for (i, list) in lists.iter().enumerate() {
            let lines = list.iter().map(|(path, place)| self.line(place, format!("stages.{}.{path}", block.at))).collect();
            let from = list.iter().flat_map(|(_, place)| self.origin(place)).collect();
            let title = name(i);
            items.push(self.item(title, lines, Shape::Group, from));
        }
        for (i, item) in items.iter().enumerate() {
            // a stage drawn as one box has all its numbers in it
            let numbers = if items.len() == block.numbers.len() { &block.numbers[i..=i] } else { &block.numbers[..] };
            self.numbered.extend(numbers.iter().map(|n| (*n, *item)));
        }
        let title = if label(stage, self.lang).is_some() || stage.has("word_3a") || stage.has("name") { self.title_of(stage, b) } else { self.t("Group stage", "Fase de grupos") };
        let mut notes: Vec<String> = stage.get("legs").int().filter(|n| *n > 0).map(|n| legs_in_words(n, self.lang)).into_iter().collect();
        if !lists.is_empty() {
            notes.extend(through);
        }
        let follows = lists.is_empty() && !self.out.columns.is_empty();
        self.out.columns.push(Column { title, notes, items, follows });
    }

    fn ties(&mut self, b: usize, stage: &Json) {
        let block = self.blocks[b].clone();
        let all: Vec<Json> = match stage.get("rounds") {
            Json::Arr(a) => a.clone(),
            Json::Obj(m) => m.iter().map(|x| x.1.clone()).collect(),
            _ => Vec::new(),
        };
        // the match for the third place goes beside the final, from the same two ties
        let (mut rounds, mut third): (Vec<Json>, Vec<Json>) = all.into_iter().partition(|r| !r.get("name").int().is_some_and(|n| THIRD.contains(&n)));
        if rounds.is_empty() {
            std::mem::swap(&mut rounds, &mut third);
        }
        let mut sides = self.sides(stage.get("sides"), &format!("stages.{}.sides", block.at));
        // the first round takes its clubs from a table or from groups; another knockout may have nothing to do with it
        let after_a_table = sides.is_empty() && self.out.columns.last().is_some_and(|c| c.items.iter().any(|i| self.out.items[*i].shape != Shape::Tie));
        // the boxes of the round before, with the ties they stand for, and the boxes of the one before that
        let (mut before, mut ties, mut fed): (Vec<usize>, i64, Vec<usize>) = Default::default();
        // the place in the list of the sides from which a round takes new clubs; the first round takes all before the next of those
        let first_new = |r: usize| if r == 0 { Some(0) } else { rounds[r].at("teams.3").int().filter(|_| rounds[r].at("teams.2").int().is_some_and(|n| n > 0)) };
        for r in 0..rounds.len().max(1) {
            let round = rounds.get(r).unwrap_or(&Json::Null);
            let title = code(ROUND_NAMES, round.get("name"), self.lang).unwrap_or_else(|| self.title_of(stage, b));
            let next = (r + 1..rounds.len()).find_map(first_new);
            let new = first_new(r).map_or(0, |_| sides.iter().take_while(|s| next.is_none_or(|n| s.0 < n)).count());
            let new: Vec<Enters> = sides.drain(..new).collect();
            // two by two in their order, unless they are drawn or clubs from outside are among them
            let pairs = r == 0 && !new.is_empty() && !drawn(stage) && new.iter().all(|s| s.1.path.is_some());
            let items = if pairs { self.named(new, &title) } else { self.round(round, &title, &before, ties, new, r > 0 || drawn(stage)) };
            let follows = (r > 0 || after_a_table) && items.iter().all(|i| self.out.items[*i].from.is_empty());
            let notes = self.notes_of(round, if r == 0 { stage } else { &Json::Null });
            ties = round.at("teams.1").int().unwrap_or(0).max(items.len() as i64);
            fed = std::mem::replace(&mut before, items.clone());
            self.out.columns.push(Column { title, notes, items, follows });
        }
        let stake = self.at_stake(stage);
        self.out.columns.last_mut().into_iter().for_each(|c| c.notes.extend(stake.clone()));
        for round in &third {
            let title = code(ROUND_NAMES, round.get("name"), self.lang).unwrap_or_default();
            let mut lines: Vec<Line> = self.notes_of(round, &Json::Null).into_iter().map(plain).collect();
            lines.extend(self.outcome(&fed, if fed.len() == 1 { ("losers", "perdedores") } else { ("loser", "perdedor") }));
            let item = self.item(title, lines, Shape::Tie, fed.clone());
            self.out.columns.last_mut().into_iter().for_each(|c| c.items.push(item));
        }
        for item in before {
            self.numbered.push((block.first(), item));
        }
    }

    /// "winner: Tie 1", for each of these boxes.
    fn outcome(&self, boxes: &[usize], what: (&'static str, &'static str)) -> Vec<Line> {
        boxes.iter().map(|&i| plain(format!("{}: {}", pick(self.lang, what.0, what.1), self.out.items[i].title))).collect()
    }

    fn tie_title(&self, i: usize) -> String {
        format!("{} {}", pick(self.lang, "Tie", "Confronto"), i + 1)
    }

    /// The first round of a stage that says who plays it.
    fn named(&mut self, sides: Vec<Enters>, title: &str) -> Vec<usize> {
        // the clubs of one place ("0:v", the winners of a stage) make the pairs between themselves
        let ties = if sides.len() % 2 == 0 { sides.len() / 2 } else { 1 };
        let each = sides.len() / ties;
        let mut sides = sides.into_iter();
        (0..ties).map(|i| {
            let (lines, from) = lines_and_origins(sides.by_ref().take(each));
            let title = if ties == 1 { title.to_string() } else { self.tie_title(i) };
            self.item(title, lines, Shape::Tie, from)
        }).collect()
    }

    /// The ties of a round: a box for each one when the bracket says who meets whom, else one box for all of them.
    /// `before` has the boxes of the round before, which stand for that many `ties`; `new`, the sides that enter in it.
    fn round(&mut self, round: &Json, title: &str, before: &[usize], ties: i64, new: Vec<Enters>, drawn: bool) -> Vec<usize> {
        let count = round.at("teams.1").int().or(round.at("teams.0").int().map(|n| n / 2));
        // no teams written: the game works them out
        let unknown = round.has("teams") && count.unwrap_or(0) < 1;
        let count = count.unwrap_or(1).max(1);
        let fixed = round.get("bits").arr().iter().filter_map(Json::int).any(|n| n & FIXED != 0);
        let bracket = self.t("fixed bracket", "chave fixa");
        if unknown || count > MAX_BOXES || count > 1 && !fixed || !new.is_empty() {
            let (mut lines, mut from) = lines_and_origins(new);
            from.extend(before);
            let by_order = !lines.is_empty() && !drawn;
            if !unknown {
                lines.push(plain(counted(count, pick(self.lang, "tie", "confronto"), pick(self.lang, "ties", "confrontos"))));
                lines.push(plain(format!("{} {}", round.at("teams.0").int().unwrap_or(2 * count), pick(self.lang, "teams", "times"))));
            }
            if fixed || !by_order {
                lines.push(plain(if fixed { bracket } else { self.t("drawn", "por sorteio") }));
            }
            return vec![self.item(title.to_string(), lines, Shape::Tie, from)];
        }
        let entering = !before.is_empty() && round.at("teams.2").int().unwrap_or(0) > 0;
        (0..count as usize).map(|i| {
            let from = match before {
                _ if entering => Vec::new(),
                _ if before.len() as i64 == 2 * count => before[2 * i..2 * i + 2].to_vec(),
                [one] if count == 1 => vec![*one],
                _ => Vec::new(),
            };
            let mut lines = self.outcome(&from, if from.len() == 1 && ties > 1 { ("winners", "vencedores") } else { ("winner", "vencedor") });
            if lines.is_empty() && count > 1 {
                lines.push(plain(bracket.clone()));
            }
            let title = if count == 1 { title.to_string() } else { self.tie_title(i) };
            self.item(title, lines, Shape::Tie, from)
        }).collect()
    }

    /// The date, the matches of a tie and who enters.
    fn notes_of(&self, round: &Json, stage: &Json) -> Vec<String> {
        let mut notes = Vec::new();
        let mut first = Vec::new();
        if let Some(d) = round.at("match.date").str() {
            first.push(d.to_string());
        }
        match (round.at("pairing.1").int(), round.at("pairing.0").int()) {
            (Some(2), _) => first.push(self.t("two legs", "ida e volta")),
            (Some(1), Some(1..)) => first.push(self.t("one match and a replay", "um jogo e o extra")),
            (Some(1), _) => first.push(self.t("one match", "jogo único")),
            _ => {}
        }
        if !first.is_empty() {
            notes.push(first.join(" · "));
        }
        if let Some(n) = round.at("teams.2").int().filter(|n| *n > 0 && round.at("teams.0").int() != Some(*n)) {
            notes.push(format!("{} {}", counted(n, pick(self.lang, "team", "time"), pick(self.lang, "teams", "times")), pick(self.lang, "enter here", if n == 1 { "entra aqui" } else { "entram aqui" })));
        }
        if stage.get("teams").str().is_some() {
            notes.extend(amount(stage.get("teams"), "", pick(self.lang, "teams", "times"), self.lang));
        }
        for (k, en, pt) in [("home", "second leg at home", "decide em casa"), ("advantage", "goes through in a draw", "passa no empate"), ("cross", "best against worst", "melhor contra pior")] {
            let of = stage.get(k);
            let without: Vec<String> = of.get("without").arr().iter().filter_map(Json::int).map(|n| n.to_string()).collect();
            if let Some(m) = of.str().or(of.get("by").str()) {
                let mode = if without.is_empty() { m.to_string() } else { format!("{m} sem {}", without.join(" ")) };
                notes.push(format!("{}: {}", pick(self.lang, en, pt), campaign(&mode, self.lang)));
            }
        }
        notes
    }

    fn end(&mut self) {
        let (end, name) = (self.file.get("end"), self.name);
        let mut out = Vec::new();
        let who = |text: &str| -> String {
            let (text, except) = text.split_once(" exceto ").map_or((text, None), |(a, b)| (a, Some(b)));
            let all: Vec<String> = text.split_whitespace().map(|p| if p.contains(':') || p.parse::<i64>().is_ok() { self.words(p) } else { name(p) }).collect();
            all.join(", ") + &except.map_or(String::new(), |e| format!(" ({} {e})", pick(self.lang, "except", "exceto")))
        };
        if let Some(c) = end.get("champion").str() {
            let number = c.split_once(' ').and_then(|x| x.1.parse::<i64>().ok());
            let last = self.blocks.last().map(Block::first);
            let stage = number.or(last.filter(|_| c == "final")).and_then(|n| self.name_of(n)).unwrap_or_else(|| c.to_string());
            let how = if c.starts_with("final") { self.t("winner", "vencedor") } else { pick(self.lang, "1st", "1º").to_string() };
            out.push(format!("{}: {how}: {stage}", pick(self.lang, "Champion", "Campeão")));
        }
        if let Some(stage) = end.get("third").int().and_then(|n| self.name_of(n)) {
            out.push(format!("{}: {stage}", pick(self.lang, "Third place", "Terceiro lugar")));
        }
        for m in end.get("moves").arr().iter().filter_map(Json::str) {
            let (a, b) = m.split_once('>').unwrap_or((m, ""));
            out.push(format!("{}  →  {}", who(a.trim()), who(b.trim())));
        }
        // the sections of a qualifying tournament have the next ones of their screens where a league has those above and below
        // those of the table, and of the groups it splits into, whose places are the season's
        let groups = || self.file.get("stages").arr().iter().filter(|s| played(s) && s.get("decides").str() == Some("places"));
        let bands = |k: &str| [self.file.at("rules.promotion")].into_iter().chain(groups().map(|s| s.get("places"))).filter(|_| self.league).filter_map(|b| b.get(k).int()).sum::<i64>();
        let league = |k: &str| {
            let v = self.file.at(&format!("rules.{k}"));
            cited(v).map(name).or(v.get("db").str().map(str::to_string))
        };
        if let Some(above) = league("league_above") {
            if bands("direct") > 0 {
                out.push(format!("{}  →  {above}", self.count_of(bands("direct"), "promoted", "promoted", "sobe", "sobem")));
            }
            if bands("playoff_up") > 0 {
                out.push(format!("{}  →  {above}", self.count_of(bands("playoff_up"), "plays for promotion", "play for promotion", "joga o acesso", "jogam o acesso")));
            }
        }
        if let Some(below) = league("league_below") {
            if bands("playoff_down") > 0 {
                out.push(format!("{}  →  {below}", self.count_of(bands("playoff_down"), "plays to stay", "play to stay", "joga a permanência", "jogam a permanência")));
            }
            if bands("relegated") > 0 {
                out.push(format!("{}  →  {below}", self.count_of(bands("relegated"), "relegated", "relegated", "cai", "caem")));
            }
        }
        for r in end.get("restart").arr() {
            let list: Vec<&str> = r.str().into_iter().chain(r.arr().iter().filter_map(Json::str)).collect();
            out.push(format!("{}: {}", pick(self.lang, "Starts over", "Recomeça"), who(&list.join(" "))));
        }
        self.out.end = out;
    }

    fn count_of(&self, n: i64, one: &'static str, many: &'static str, um: &'static str, varios: &'static str) -> String {
        format!("{n} {}", if n == 1 { pick(self.lang, one, um) } else { pick(self.lang, many, varios) })
    }
}

/// The campaign that decides something, in words.
pub fn campaign(mode: &str, lang: Lang) -> String {
    let (word, without) = mode.split_once(" sem ").map_or((mode, None), |(a, b)| (a, Some(b)));
    let word = match word {
        "tabela" => pick(lang, "place in the table", "posição na tabela"),
        "somada" => pick(lang, "points of all stages", "pontos somados"),
        "aproveitamento" => pick(lang, "points percentage", "aproveitamento"),
        "lados" => pick(lang, "order of the ties", "ordem dos confrontos"),
        "divisao" => pick(lang, "division", "divisão"),
        "all" => pick(lang, "all the points", "todos os pontos"),
        "half" => pick(lang, "half (rounded up)", "metade (para cima)"),
        "half_down" => pick(lang, "half (rounded down)", "metade (para baixo)"),
        "places" => pick(lang, "place in the last table", "posição na última tabela"),
        "campaign" => pick(lang, "points of the whole competition", "pontos da competição inteira"),
        w => w,
    };
    match without {
        Some(s) => format!("{word} ({} {s})", pick(lang, "without the stages", "sem as fases")),
        None => word.to_string(),
    }
}

/// The diagram of a file. `name` gives the name of a competition by its id, or by the number a converted file has
/// ("@381").
pub fn bracket(file: &Json, name: &dyn Fn(&str) -> String, lang: Lang) -> Bracket {
    let league = file.at("class.type").str() == Some("league");
    let mut m = Maker { file, name, league, blocks: blocks(file), lang, out: Bracket::default(), numbered: Vec::new(), grouped: Vec::new(), block: None };
    m.main_table();
    for b in 0..m.blocks.len() {
        let stage = file.get("stages").arr()[m.blocks[b].at].clone();
        if !played(&stage) {
            let title = m.title_of(&stage, b);
            m.out.idle.push((b, title));
            continue;
        }
        m.block = Some(b);
        match stage.get("type").str() {
            Some("groups") => m.groups(b, &stage),
            Some("league") => m.table_stage(b, &stage),
            Some(_) => m.ties(b, &stage),
            // the original's code makes it by itself
            None => {
                let title = m.title_of(&stage, b);
                m.out.idle.push((b, title));
            }
        }
    }
    m.block = None;
    // sections played side by side have rounds of the same name: each round says its section
    let titles: Vec<(Option<usize>, String)> = m.out.columns.iter().map(|c| (m.out.stage_of(c), c.title.clone())).collect();
    for (column, (stage, title)) in m.out.columns.iter_mut().zip(&titles) {
        let stage = stage.filter(|_| titles.iter().any(|t| t.1 == *title && t.0 != *stage)).map(|b| &file.get("stages").arr()[m.blocks[b].at]);
        let name = stage.and_then(|s| label(s, lang).map(str::to_string).or_else(|| word(s, "name", lang)));
        if let Some(name) = name.filter(|n| n != title) {
            column.title = format!("{name}: {title}");
        }
    }
    if !file.at("playoff.pairings").arr().is_empty() {
        playoff(&mut m);
    }
    m.end();
    let numbers: std::collections::BTreeSet<i64> = m.blocks.iter().flat_map(|b| b.numbers.iter().copied()).collect();
    m.out.numbers = numbers.into_iter().filter_map(|n| Some((n, m.name_of(n)?, ties(m.stage(n))))).collect();
    m.out
}

/// The play-off outside the stages: "6x3" is the 6th against the 3rd of the table.
fn playoff(m: &mut Maker) {
    let file = m.file;
    let from = m.table();
    let pairs: Vec<&str> = file.at("playoff.pairings").arr().iter().filter_map(Json::str).collect();
    let mut items = Vec::new();
    for (i, pair) in pairs.iter().enumerate() {
        let lines = pair.split('x').map(|p| plain(m.words(p))).collect();
        items.push(m.item(m.tie_title(i), lines, Shape::Tie, from.clone()));
    }
    let title = m.t("Play-off", "Play-off");
    let rounds = file.at("playoff.rounds").arr();
    let notes = m.notes_of(rounds.first().unwrap_or(&Json::Null), &Json::Null);
    m.out.columns.push(Column { title: title.clone(), notes, items: items.clone(), follows: false });
    if rounds.len() > 1 && items.len() > 1 {
        let lines = m.outcome(&items, ("winner", "vencedor"));
        let last = m.item(code(ROUND_NAMES, rounds[1].get("name"), m.lang).unwrap_or(title), lines, Shape::Tie, items);
        let title = m.out.items[last].title.clone();
        let notes = m.notes_of(&rounds[1], &Json::Null);
        m.out.columns.push(Column { title, notes, items: vec![last], follows: false });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hub::library::LIBRARY;

    fn library(key: &str) -> Json {
        Json::parse(LIBRARY.iter().find(|x| x.0 == key).unwrap().1).unwrap()
    }

    fn titles(b: &Bracket) -> Vec<&str> {
        b.columns.iter().map(|c| c.title.as_str()).collect()
    }

    #[test]
    fn a_league_with_a_play_off() {
        let b = bracket(&library("eng_first"), &|id| id.to_uppercase(), Lang::En);
        assert_eq!(titles(&b), ["Main table", "Semi-final", "Final"]);
        assert_eq!(b.items[1].lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["6th of the table", "3rd of the table"]);
        assert_eq!((&b.items[1].from[..], &b.items[3].from[..]), (&[0][..], &[1, 2][..]));
        assert!(b.end.contains(&"2 promoted  →  ENG_PRM".to_string()), "{:?}", b.end);
    }

    /// The tables played at the same time share a column, and each of them keeps its name.
    #[test]
    fn a_league_in_groups() {
        let of = |key: &str| bracket(&library(key), &|id| id.to_string(), Lang::Pt);
        let boxes = |b: &Bracket, k: usize| b.columns[k].items.iter().map(|i| b.items[*i].title.clone()).collect::<Vec<_>>();
        let b = of("usa_mls");
        assert_eq!((titles(&b)[0], boxes(&b, 0)), ("Grupos", ["Tabela principal", "Conferência Central", "Conferência Oeste"].map(String::from).to_vec()));
        let b = of("spa_second_b");
        assert_eq!(titles(&b)[..2], ["Grupos", "Grupos"]);
        assert_eq!((b.columns[0].items.len(), b.columns[1].items.len()), (4, 4));
        // from the tables before, by the places the file says or, when it says none, by the arrow alone
        assert_eq!(b.columns[1].follows, b.items[b.columns[1].items[0]].from.is_empty());
        assert_eq!((b.title(0), b.title(3), b.title(7)), (Some("Grupo 2"), Some("Grupo A do acesso"), Some(titles(&b)[2])));
        let b = of("eng_auto_cup");
        assert_eq!((titles(&b)[0], titles(&b)[5], b.numbers[1].1.as_str(), b.numbers[2].1.as_str()), ("Norte: 1ª fase", "Sul: 1ª fase", "Sul: Final", "Final"));
        assert!(of("fifa_wcq_asia").end.is_empty());
        // the halves of a season come from the table, side by side
        let b = of("jap_j1");
        assert_eq!((titles(&b), b.columns[1].items.len()), (vec!["Tabela principal", "Turnos", "Final"], 2));
        assert_eq!((&b.items[2].from[..], b.items[2].lines[0].text.as_str()), (&[0][..], "rodadas 16 a 30 da tabela"));
        // a stage that has a name of the file
        assert_eq!(of("fifa_wcq_south_america").title(0), Some("Liga"));
        let b = of("sco_prm");
        assert_eq!(b.columns[1].items.iter().map(|i| &b.items[*i].from[..]).collect::<Vec<_>>(), [[0], [0]]);
        assert_eq!((b.stage_of(&b.columns[0]), b.stage_of(&b.columns[1])), (None, None));
    }

    #[test]
    fn groups_then_ties() {
        let b = bracket(&library("fifa_world_cup"), &|id| id.to_string(), Lang::Pt);
        assert_eq!(b.columns[0].items.len(), 8);
        assert_eq!(b.items[0].lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["4 times", "2 passam"]);
        assert!(b.columns[1].follows && b.columns[1].items.len() == 8);
        // from the quarter-finals on, each tie comes from two
        let quarter = b.columns[2].items[1];
        assert_eq!(b.items[quarter].from, b.columns[1].items[2..4]);
        // the two semi-finals make the final and, beside it, the match for the third place
        let semi = b.columns[3].items.clone();
        let last = &b.columns[4];
        assert_eq!((b.columns.len(), last.title.as_str(), last.items.len()), (5, "Final", 2));
        for (i, line) in [(0, "vencedor: Confronto 1"), (1, "perdedor: Confronto 1")] {
            let item = &b.items[last.items[i]];
            assert_eq!(item.from, semi);
            assert!(item.lines.iter().any(|l| l.text == line), "{line}");
        }
        assert_eq!(b.numbers.last().unwrap().1, "Final");
        assert_eq!(b.items[0].title, "Grupo A");
        // as many groups as the game works out
        let b = bracket(&library("fifa_wcq_europe"), &|id| id.to_string(), Lang::Pt);
        assert_eq!((b.items[0].title.as_str(), b.items[0].lines[0].text.as_str(), b.items[0].lines[1].text.as_str()), ("Grupos", "9, 8 ou 7, conforme os países isentos", "5 ou 6 times"));
        assert_eq!(b.columns[1].notes[1], "8 (com no máximo 1 isento) ou 6 times");
    }

    /// A stage without a type has a name, though nothing of it is drawn.
    #[test]
    fn a_stage_without_a_type() {
        let b = bracket(&library("arg_prm"), &|id| id.to_string(), Lang::Pt);
        assert_eq!(b.title(1), Some("Fase 2"));
    }

    /// The first group of a cup is the table of the game's words, and each group has its name also when they are one box.
    #[test]
    fn a_cup_with_groups() {
        let of = |groups: i64| {
            let sides = format!(r#"["table:1", "stage:0:2", "stage:{}:1", "table:2"]"#, groups - 2);
            let f = format!(r#"{{"class": {{"type": "group_cup"}}, "table": {{"clubs": 44}}, "stages": [{{"type": "groups", "stage": [-1, {}], "count": {groups}, "size": 4, "qualify": 2}},
                {{"type": "knockout", "stage": {}, "sides": {sides}, "rounds": [{{"name": 130, "teams": [4, 2, 4, 0]}}]}}]}}"#, groups - 2, groups - 1);
            bracket(&Json::parse(&f).unwrap(), &|id| id.to_string(), Lang::Pt)
        };
        let said = |b: &Bracket, i: usize| b.items[i].lines.iter().map(|l| l.text.clone()).collect::<Vec<_>>();
        let b = of(2);
        assert_eq!((said(&b, 2), said(&b, 3)), (vec!["1º: Grupo 1".to_string(), "2º: Grupo 2".into()], vec!["1º: Grupo 2".to_string(), "2º: Grupo 1".into()]));
        assert_eq!((&b.items[2].from[..], &b.items[3].from[..]), (&[0, 1][..], &[0, 1][..]));
        let sizes = Json::parse(r#"{"class": {"type": "group_cup"}, "stages": [{"type": "groups", "stage": [-1, 0], "count": 2, "size": [3, 4]}]}"#).unwrap();
        let b = bracket(&sizes, &|id| id.to_string(), Lang::Pt);
        assert_eq!((said(&b, 0), said(&b, 1)), (vec!["3 times".to_string()], vec!["4 times".to_string()]));
        assert_eq!(amount(sizes.at("stages.0.size"), "time", "times", Lang::Pt).as_deref(), Some("3 a 4 times"));
        let b = of(11);
        assert_eq!((said(&b, 1), &b.items[1].from[..]), (vec!["1º: Grupo 1".to_string(), "2º: Grupo 2".into()], &[0][..]));
        assert_eq!((said(&b, 2)[0].as_str(), b.numbers[4].1.as_str()), ("1º: Grupo 11", "Grupo 5"));
    }

    /// A round that is drawn is one box: who plays whom is not known.
    #[test]
    fn a_cup_with_draws() {
        let b = bracket(&library("eng_fa_cup"), &|id| id.to_string(), Lang::Pt);
        assert!(b.columns.iter().all(|c| c.items.len() == 1));
        let words = |k: usize| b.items[b.columns[k].items[0]].lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>();
        assert_eq!(words(1), ["40 confrontos", "80 times", "por sorteio"]);
        assert_eq!(words(2), ["por sorteio"]);
        assert_eq!(words(8), ["vencedores: Semifinal"]);
        assert_eq!(b.items[8].from, [7]);
    }

    /// The converted files say who plays whom by the numbers of the stages.
    #[test]
    fn who_comes_from_where() {
        let f = Json::parse(r#"{"class": {"type": "league"}, "table": {"clubs": 16}, "rules": {"legs": 1}, "calendar": {"rounds": [{}]}, "stages": [
            {"type": "groups", "groups": [["1", "3,", "2", "4"]], "legs": 2, "bands": [1, 0, 0, 0], "labels": {"stage": "Second stage", "groups": ["Group X", "Group Y"]}},
            {"type": null},
            {"type": "knockout", "sides": ["1:1", "0:1"], "home": "somada sem 0 1", "rounds": [{"name": 150, "pairing": [0, 2, 7], "match": {"date": "02/04"}}]}],
            "end": {"champion": "final", "moves": ["-1:15 -1:16 > @510"]}}"#).unwrap();
        let b = bracket(&f, &|id| if id == "@510" { "Série A2".into() } else { id.into() }, Lang::Pt);
        assert_eq!(titles(&b), ["Tabela principal", "Second stage", "Final"]);
        assert_eq!((b.items[1].title.as_str(), b.items[1].lines[1].text.as_str()), ("Group X", "3º da tabela"));
        assert_eq!((b.items[3].from.clone(), b.items[3].lines[0].text.as_str()), (vec![1, 2], "1º: Group Y"));
        assert_eq!(b.items[3].lines[0].path.as_deref(), Some("stages.2.sides.0"));
        assert_eq!(b.columns[2].notes, ["02/04 · ida e volta", "decide em casa: pontos somados (sem as fases 0 1)"]);
        assert_eq!(b.numbers.iter().map(|n| n.1.as_str()).collect::<Vec<_>>(), ["Group X", "Group Y", "Final"]);
        assert_eq!(b.end, ["Campeão: vencedor: Final", "15º da tabela, 16º da tabela  →  Série A2"]);
    }

    /// The same in the words the game plays: tables side by side, a draw, clubs from outside that play before the others.
    #[test]
    fn who_plays_in_the_words_of_the_game() {
        let f = Json::parse(r#"{"class": {"type": "league"}, "table": {"clubs": 14}, "calendar": {"rounds": [{"date": "06/04"}]}, "stages": [
            {"type": "league", "label": 1133, "stage": 0, "phase": 0, "sides": {"division": "swe_second"}},
            {"type": "knockout", "stage": 1, "phase": 1, "first_round": "draw", "decides": "promotion", "sides": ["table:playoff_up:1", "stage:0:playoff_up:1", "best:2:1", "best:2:2"], "rounds": [{"name": 160, "teams": [4, 2, 4, 0]}]},
            {"type": "knockout", "stage": 2, "phase": 1, "sides": [{"from": "swe_third", "count": 4}, "table:13", "stage:0:13"], "rounds": [{"name": 10, "teams": [4, 2, 4, 0]}, {"name": 20, "teams": [4, 2, 2, 4]}]},
            {"type": "league", "stage": 3, "phase": 2, "decides": "title", "sides": {"drawn": ["stage:1:1", "stage:1:3"]}, "rounds": [{"date": "01/11"}]},
            {"type": "league", "stage": 4, "phase": 2, "sides": {"one_of": [["stage:1:2", "stage:2:1"], ["table:1", "table:2"]]}, "rounds": [{"date": "02/11"}]},
            {"type": "knockout", "stage": 5, "sides": ["stage:3:1", "stage:4:1", "stage:1:1", {"first_of": ["stage:1:2", "table:3"]}], "rounds": [{"name": 130, "teams": [4, 2, 4, 0], "bits": [0, 512]}, {"name": 150, "teams": [2, 1, 0, 0]}]}]}"#).unwrap();
        let b = bracket(&f, &|id| id.to_string(), Lang::Pt);
        assert_eq!(titles(&b), ["Grupos", "Play-off", "1ª fase", "2ª fase", "Grupos", "Semifinal", "Final"]);
        let of = |k: usize, i: usize| &b.items[b.columns[k].items[i]];
        let said = |k: usize, i: usize| of(k, i).lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>();
        assert_eq!(said(1, 0), ["1º para o play-off do acesso", "1º (play-off): Svealand Leste", "1º melhor 2º colocado", "2º melhor 2º colocado", "2 confrontos", "4 times", "por sorteio"]);
        assert_eq!((&of(1, 0).from[..], b.columns[1].notes.last().unwrap().as_str()), (&[0, 1][..], "em jogo: o acesso"));
        assert_eq!((said(2, 0), said(3, 0)[..2].to_vec()), (vec!["4 clubes de fora", "2 confrontos", "4 times"], vec!["13º da tabela", "13º: Svealand Leste"]));
        assert_eq!(said(4, 0), ["em jogo: o título", "1º vencedor: Play-off", "1º perdedor: Play-off", "por sorteio"]);
        assert_eq!(said(4, 1), ["2º vencedor: Play-off", "1º vencedor: 2ª fase", "uma de 2 listas, por sorteio"]);
        assert_eq!((of(4, 0).lines[1].path.as_deref(), of(4, 1).lines[0].path.as_deref()), (Some("stages.3.sides.drawn.0"), Some("stages.4.sides.one_of.0.0")));
        assert_eq!((b.columns[5].items.len(), &of(5, 0).from[..], &of(6, 0).from[..]), (2, &b.columns[4].items[..], &b.columns[5].items[..]));
        assert_eq!(said(5, 1)[..2], ["1º vencedor: Play-off", "2º vencedor: Play-off, ou o próximo"]);
        assert_eq!(b.numbers.iter().map(|n| n.2).collect::<Vec<_>>(), [0, 2, 2, 0, 0, 1]);
    }

    /// Every file makes a diagram whose boxes come from boxes before them. With HUB_EXTRA_FILES, those of a folder too.
    #[test]
    fn every_file_makes_one() {
        let mut files: Vec<Json> = LIBRARY.iter().map(|x| Json::parse(x.1).unwrap()).collect();
        let mut folders: Vec<_> = std::env::var_os("HUB_EXTRA_FILES").map(std::path::PathBuf::from).into_iter().collect();
        while let Some(folder) = folders.pop() {
            for p in std::fs::read_dir(folder).unwrap().flatten().map(|e| e.path()) {
                match p.is_dir() {
                    true => folders.push(p),
                    false => files.extend(super::super::project::read_file(&p)),
                }
            }
        }
        for f in files.iter().filter(|f| f.get("kind").str() == Some("competition")) {
            let id = f.get("id").str().unwrap();
            let b = bracket(f, &|id| id.to_string(), Lang::En);
            assert!(!b.columns.is_empty(), "{id}: no columns");
            for (i, item) in b.items.iter().enumerate() {
                assert!(item.from.iter().all(|&x| x < i), "{id}: {} comes from after it", item.title);
                for line in item.lines.iter().filter_map(|l| l.path.as_ref()) {
                    assert!(f.at(line).str().is_some(), "{id}: {line}");
                }
            }
        }
    }
}
