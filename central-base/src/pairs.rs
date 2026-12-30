//! Who meets whom in a table where a club does not play all the others (`opponents`, docs/COMPETITION_FILES.md,
//! 3.2), and the draw that keeps clubs apart in it, in groups and in ties. Without the game, for the engine and the validator
//! to count the same way. The rounds are between seats, the same ones every season: how many clubs of each pot or group a
//! club meets and how often it is at home hold by them alone; which club has each seat is drawn.
use crate::entrants::World;
use crate::json::{object, Json};
use crate::schema::words::CONFEDERATIONS;
use crate::schema::Text2;
use std::cell::Cell;
use std::cmp::Reverse;

/// A table whose clubs are in classes of one size, the pots or the groups. Seat `v` is of the class `v % classes`.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub clubs: usize,
    pub classes: usize,
    /// The classes are groups: the places count in each (`group:G:N`).
    pub groups: bool,
    /// How many clubs of each class (the column) a club of each one (the row) meets.
    pub meets: Vec<Vec<usize>>,
    /// Every match is played again, after all of them, at the other club's ground.
    pub twice: bool,
}

/// The rounds of a table, each a list of (seat at home, seat away) with every club in it.
pub type Rounds = Vec<Vec<(usize, usize)>>;

/// How often the rounds are begun again when the matches left hold no more of them (160 at most, for up to 64 clubs), and
/// the draw when some clubs could not be kept apart.
const TURNS: usize = 2000;
const DRAWS: usize = 200;
/// How many changes of two clubs a draw looks at in all: a table of many clubs whose rule cannot hold stops here.
const CHANGES: usize = 2_000_000;

const UNEVEN: Text2 = ("the clubs are an even number, and each pot or group has as many as the others", "os clubes são em número par, e cada pote ou grupo tem tantos quanto os outros");
const NOT_SHARED: Text2 = ("each club has the same matches against each pot: they are a multiple of the pots, and of twice the pots when a pot has an odd number of clubs",
    "cada clube faz os mesmos jogos contra cada pote: eles são um múltiplo dos potes, e do dobro dos potes quando um pote tem um número ímpar de clubes");
const NO_MATRIX: Text2 = ("\"matrix\" has a row and a column for each pot or group, the same number both ways, no more matches against one than it has clubs, and as many in every row",
    "\"matrix\" tem uma linha e uma coluna para cada pote ou grupo, o mesmo número nos dois sentidos, no máximo tantos jogos contra um quanto os clubes dele, e a mesma soma em toda linha");
const NOT_AS_MANY: Text2 = ("\"games_per_club\" is not the number of matches these opponents give", "\"games_per_club\" não é o número de jogos que estes adversários dão");
const NO_GROUPS: Text2 = ("\"next_group\" is for an even number of groups, and \"other_groups\" for two or more", "\"next_group\" é para um número par de grupos, e \"other_groups\" para dois ou mais");
const NO_ROUNDS: Text2 = ("no list of rounds has these matches", "nenhuma lista de rodadas tem estes jogos");

impl Table {
    /// The table `opponents` asks for with so many clubs, `games` matches each (`games_per_club`: only the pots need it
    /// said); or why it cannot be.
    pub fn read(opponents: &Json, clubs: usize, games: Option<usize>) -> Result<Table, Text2> {
        let number = |member: &str| opponents.get(member).int().and_then(|n| usize::try_from(n).ok());
        let groups = opponents.has("groups");
        let classes = number(if groups { "groups" } else { "pots" }).unwrap_or(1);
        if clubs < 2 || clubs % 2 != 0 || classes == 0 || clubs % classes != 0 {
            return Err(UNEVEN);
        }
        let size = clubs / classes;
        let by = |n: &dyn Fn(usize, usize) -> usize| (0..classes).map(|a| (0..classes).map(|b| n(a, b)).collect()).collect::<Vec<Vec<usize>>>();
        let meets = match (opponents.get("matrix"), opponents.get("against").str()) {
            (matrix @ Json::Arr(_), _) => {
                let rows: Option<Vec<Vec<usize>>> = matrix.arr().iter().map(|row| row.arr().iter().map(|n| usize::try_from(n.int()?).ok()).collect()).collect();
                rows.filter(|rows| rows.len() == classes && rows.iter().all(|r| r.len() == classes)).ok_or(NO_MATRIX)?
            }
            (_, Some("next_group")) if groups && classes % 2 == 0 => by(&|a, b| if a != b && a / 2 == b / 2 { size } else { 0 }),
            (_, Some("other_groups") | None) if groups && classes > 1 => by(&|a, b| if a != b { size } else { 0 }),
            _ if groups => return Err(NO_GROUPS),
            _ => {
                let games = games.filter(|n| *n > 0 && n % classes == 0).ok_or(NOT_SHARED)?;
                if games / classes >= size || games / classes * size % 2 != 0 {
                    return Err(NOT_SHARED);
                }
                by(&|_, _| games / classes)
            }
        };
        let table = Table { clubs, classes, groups, meets, twice: opponents.get("twice").bool() == Some(true) };
        let row = |a: usize| &table.meets[a];
        let own = |a: usize| row(a)[a] < size && row(a)[a] * size % 2 == 0;
        let both = |a: usize| (0..classes).all(|b| row(a)[b] == row(b)[a] && row(a)[b] <= size);
        match table.games() {
            n if n == 0 || !(0..classes).all(|a| own(a) && both(a) && row(a).iter().sum::<usize>() == table.rivals_each()) => Err(NO_MATRIX),
            n if games.is_some_and(|games| games != n) => Err(NOT_AS_MANY),
            _ => Ok(table),
        }
    }

    /// The same with its rounds.
    pub fn with_rounds(opponents: &Json, clubs: usize, games: Option<usize>) -> Result<(Table, Rounds), Text2> {
        let table = Table::read(opponents, clubs, games)?;
        let rounds = table.rounds().ok_or(NO_ROUNDS)?;
        Ok((table, rounds))
    }

    /// The matches of each club, one a round.
    pub fn games(&self) -> usize {
        self.rivals_each() * if self.twice { 2 } else { 1 }
    }

    /// How many clubs each one meets.
    fn rivals_each(&self) -> usize {
        self.meets[0].iter().sum()
    }

    /// Every match, the club at home first: against each class half at home and half away, or one more at home or away of an
    /// odd number of matches, and the same in all. `first` (a number below the one given): with whom of another class a club
    /// begins.
    fn matches(&self, first: &mut dyn FnMut(usize) -> usize) -> Vec<(usize, usize)> {
        let (k, size) = (self.classes, self.clubs / self.classes);
        let (mut out, mut over) = (Vec::new(), vec![Vec::new(); self.clubs]);
        let first: Vec<Vec<usize>> = (0..k).map(|_| (0..k).map(|_| first(size)).collect()).collect();
        let mut left_over = |a: usize, b: usize| {
            over[a].push(b);
            over[b].push(a);
        };
        for a in 0..k {
            for i in 0..size {
                out.extend((1..=self.meets[a][a] / 2).map(|d| (a + k * i, a + k * ((i + d) % size))));
                if self.meets[a][a] % 2 != 0 && i < size / 2 {
                    left_over(a + k * i, a + k * (i + size / 2));
                }
                for b in a + 1..k {
                    let n = self.meets[a][b];
                    for d in 0..n {
                        let (x, y) = (a + k * i, b + k * ((i + d + first[a][b]) % size));
                        match d {
                            _ if d + 1 == n && n % 2 != 0 => left_over(x, y),
                            _ if d % 2 == 0 => out.push((x, y)),
                            _ => out.push((y, x)),
                        }
                    }
                }
            }
        }
        // the ones left over, walked from club to club: each walk leaves a club as often as it comes to it
        let odd: Vec<usize> = (0..self.clubs).filter(|v| over[*v].len() % 2 != 0).collect();
        for mut v in odd.into_iter().chain(0..self.clubs) {
            while !over[v].is_empty() {
                let w = over[v].remove(0);
                over[w].retain(|x| *x != v);
                out.push((v, w));
                v = w;
            }
        }
        out
    }

    /// The rounds: one after the other out of the matches left, the club with the fewest rivals left first; begun again,
    /// with other matches, when the last ones make no whole round.
    pub fn rounds(&self) -> Option<Rounds> {
        let mut rounds = self.first_leg()?;
        if self.twice {
            rounds.extend(rounds.clone().into_iter().map(|round| round.into_iter().map(|(home, away)| (away, home)).collect()));
        }
        Some(rounds)
    }

    fn first_leg(&self) -> Option<Rounds> {
        let clubs = self.clubs;
        if clubs > 128 {
            return None;
        }
        let all = u128::MAX >> (128 - clubs);
        (1..=TURNS as u32).find_map(|turn| {
            let mut seed = turn;
            let mut drawn = |n: usize| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345) & 0x7fff_ffff;
                (seed >> 8) as usize % n
            };
            let (mut host, mut left, mut out) = (vec![0u128; clubs], vec![0u128; clubs], Vec::new());
            for (a, b) in self.matches(&mut drawn) {
                host[a] |= 1 << b;
                left[a] |= 1 << b;
                left[b] |= 1 << a;
            }
            for _ in 0..self.rivals_each() {
                let (mut free, mut round) = (all, Vec::new());
                while free != 0 {
                    let each = |of: u128| (0..clubs).filter(move |v| of >> v & 1 != 0);
                    let v = each(free).min_by_key(|v| (left[*v] & free).count_ones())?;
                    let w = each(left[v] & free).min_by_key(|w| ((left[*w] & free).count_ones(), drawn(1000)))?;
                    free &= !(1 << v | 1 << w);
                    round.push(if host[v] >> w & 1 != 0 { (v, w) } else { (w, v) });
                }
                for (a, b) in &round {
                    left[*a] &= !(1 << b);
                    left[*b] &= !(1 << a);
                }
                out.push(round);
            }
            Some(out)
        })
    }

    /// The seats that change clubs in the draw, which take the clubs in their order: a pot's all, or one of each group.
    pub fn pots(&self) -> Vec<Vec<usize>> {
        let (k, size) = (self.classes, self.clubs / self.classes);
        if self.groups { (0..size).map(|i| (k * i..k * i + k).collect()).collect() } else { (0..k).map(|p| (0..size).map(|i| p + k * i).collect()).collect() }
    }
}

/// Whom each seat meets.
pub fn rivals(rounds: &Rounds) -> Vec<Vec<usize>> {
    let mut out = vec![Vec::new(); 2 * rounds.first().map_or(0, Vec::len)];
    for (a, b) in rounds.iter().flatten() {
        out[*a].push(*b);
        out[*b].push(*a);
    }
    out
}

/// The rounds in a drawn order, two of them changed over while that leaves fewer clubs three matches in a row at home or
/// away, and four before all.
pub fn in_drawn_order(mut rounds: Rounds, random: &dyn Fn(usize) -> usize) -> Rounds {
    shuffle(&mut rounds, random);
    let mut homes: Vec<u128> = rounds.iter().map(|r| r.iter().fold(0, |all, (home, _)| all | 1 << home)).collect();
    let all = rounds.iter().flatten().fold(0u128, |all, (a, b)| all | 1 << a | 1 << b);
    let runs = |homes: &[u128], n: usize| homes.windows(n).map(|w| w.iter().fold(all, |a, h| a & h).count_ones() + w.iter().fold(all, |a, h| a & !h).count_ones()).sum::<u32>();
    let in_a_row = |homes: &[u128]| runs(homes, 3) + 100 * runs(homes, 4);
    loop {
        let now = in_a_row(&homes);
        let changed = |(i, j): (usize, usize)| { let mut h = homes.clone(); h.swap(i, j); in_a_row(&h) };
        let best = (0..rounds.len()).flat_map(|j| (0..j).map(move |i| (i, j))).min_by_key(|c| changed(*c));
        let Some((i, j)) = best.filter(|c| changed(*c) < now) else { return rounds };
        homes.swap(i, j);
        rounds.swap(i, j);
    }
}

/// Drawn numbers below the one given, all of them from the first (below `FIRST`): a draw that tries many ways takes one of
/// the career's.
pub const FIRST: usize = 30_000;
pub fn dice(first: usize) -> impl Fn(usize) -> usize {
    let x = Cell::new(first as u32);
    move |n| {
        x.set(x.get().wrapping_mul(1_664_525).wrapping_add(1_013_904_223));
        (x.get() >> 12) as usize % n.max(1)
    }
}

/// The places, from 0, of a knockout where the best meets the worst, two by two and the better first: the ties come in the
/// order of a bracket where, the better always winning, the best meets the worst again in each round. (Of an odd number the
/// one in the middle is left, at the end.)
pub fn crossed(clubs: usize) -> Vec<usize> {
    let (ties, mut order) = (clubs / 2, vec![0]);
    while order.len() < ties {
        let last = 2 * order.len() - 1;
        order = order.into_iter().flat_map(|k| [k, last - k]).collect();
    }
    order.into_iter().filter(|k| *k < ties).flat_map(|k| [k, clubs - 1 - k]).chain(ties..clubs - ties).collect()
}

/// How a round of a cup is drawn by region (`"regions": {"latitude": 2, "longitude": 3}`, `{"latitude": [18, 14]}`): each coordinate (the
/// latitude or not) with the ties of each part it cuts the map into, zeros for parts of as many, in the order of the file.
pub fn regions(round: &Json) -> Vec<(bool, Vec<usize>)> {
    let number = |v: &Json| usize::try_from(v.int()?).ok();
    let parts = |v: &Json| if v.arr().is_empty() { Some(vec![0; number(v)?.min(64)]) } else { v.arr().iter().map(number).collect() };
    let cuts = round.get("regions").members().iter().filter(|(by, _)| ["latitude", "longitude"].contains(&by.as_str()));
    cuts.filter_map(|(by, v)| Some((by == "latitude", parts(v)?))).filter(|cut| cut.1.len() > 1).collect()
}

/// The ties of a round drawn by region: `by` cuts the clubs by where they are (`at`), each coordinate what the one before left, into
/// parts of as many ties (the first ones may have one more) or of the ones it says, in proportion when there are not as many clubs,
/// and each part is drawn by itself. A club the map does not have is in the last part. With their `classes` the higher half of a part meets the other; with their `nations` two of one do not meet, while
/// there is a way. The first club of a tie is at home.
pub fn regional(at: &[Option<(f64, f64)>], by: &[(bool, Vec<usize>)], classes: Option<&[u8]>, nations: Option<&[u32]>, random: &dyn Fn(usize) -> usize) -> Vec<[usize; 2]> {
    let mut parts = vec![(0..at.len()).collect::<Vec<usize>>()];
    for (latitude, shares) in by {
        let (count, all) = (shares.len(), shares.iter().sum::<usize>());
        parts = parts.into_iter().flat_map(|mut part| {
            let of = |k: &usize| at[*k].map_or(f64::INFINITY, |(lat, long)| if *latitude { lat } else { long });
            part.sort_by(|a, b| of(a).total_cmp(&of(b)));
            let (ties, mut rest) = (part.len() / 2, part.into_iter());
            let upto = |n: usize| shares[..n].iter().sum::<usize>() * ties / all;
            (0..count).map(|n| rest.by_ref().take(2 * if all == 0 { ties / count + (n < ties % count) as usize } else { upto(n + 1) - upto(n) }).collect()).collect::<Vec<Vec<usize>>>()
        }).collect();
    }
    parts.into_iter().flat_map(|mut part| {
        shuffle(&mut part, random);
        if let Some(classes) = classes {
            part.sort_by_key(|k| Reverse(classes[*k])); // (the ones of a class stay as they were shuffled)
        }
        let half = part.len() / 2;
        shuffle(&mut part[half..], random);
        if let Some(nations) = nations {
            let pots = if classes.is_some() { vec![(0..half).collect(), (half..2 * half).collect()] } else { vec![(0..2 * half).collect::<Vec<_>>()] };
            let meets: Vec<Vec<usize>> = (0..2 * half).map(|v| vec![(v + half) % (2 * half)]).collect();
            let rule: Apart = part.iter().map(|k| (nations[*k], 1)).collect();
            part = seat(&pots, &meets, &[rule], None, random).0.into_iter().map(|k| part[k]).collect();
        }
        (0..half).map(|k| if random(2) == 0 { [part[k], part[k + half]] } else { [part[k + half], part[k]] }).collect::<Vec<_>>()
    }).collect()
}

/// Shuffles a list, one number drawn for each change.
pub fn shuffle<T>(list: &mut [T], random: &dyn Fn(usize) -> usize) {
    (1..list.len()).rev().for_each(|k| list.swap(k, random(k + 1)));
}

/// A rule that keeps clubs apart: the label of each club (its nation, its group; `u32::MAX` for none) and how many of that
/// label may be together, itself included.
pub type Apart = Vec<(u32, u32)>;

/// The rules `apart` and `most` of a draw ask for, for these clubs: "nation", "state" (the one whose league the club plays, at any of
/// its levels), "confederation" and "group", which `group_of` tells. `most` is of the confederation: a number for each, and `default`.
pub fn apart(said: &Json, clubs: &[usize], world: &dyn World, group_of: &dyn Fn(usize) -> u32) -> Vec<Apart> {
    let of_confederation = |k: usize| CONFEDERATIONS.iter().position(|c| c.0 != "fifa" && world.in_confederation(k, c.0));
    let most = |c: Option<usize>| {
        let most = said.get("most");
        c.and_then(|c| most.get(CONFEDERATIONS[c].0).int()).or(most.get("default").int()).unwrap_or(1).max(1) as u32
    };
    let state = |k: usize| Some(world.club(k).section).filter(|own| *own != u32::MAX).and_then(|own| world.state_of(own)?.into_iter().min()).unwrap_or(u32::MAX);
    said.get("apart").arr().iter().filter_map(Json::str).map(|word| clubs.iter().map(|k| match word {
        "nation" => (world.club(*k).nation, 1),
        "state" => (state(*k), 1),
        "group" => (group_of(*k), 1),
        _ => { let c = of_confederation(*k); (c.map_or(u32::MAX, |c| c as u32), most(c)) }
    }).collect()).collect()
}

/// The draw of groups or of ties that keeps clubs apart: the clubs of each pot change places among them until no two that `apart` names
/// are `together` (the group, or the tie, of a place of a pot). In a bracket, where the winners of the ties 0 and 1 meet, the ones
/// `halves` names go to opposite halves first, and each club then changes places inside its own. How much is left against the rules.
pub fn separate(pots: &mut [Vec<usize>], said: &Json, together: &dyn Fn(usize) -> usize, world: &dyn World, group_of: &dyn Fn(usize) -> u32) -> u32 {
    let ties: Vec<usize> = pots.iter().flat_map(|pot| (0..pot.len()).map(together)).collect();
    let half = (ties.iter().max().map_or(0, |last| last + 1) / 2).max(1);
    let halves: Vec<usize> = ties.iter().map(|tie| (tie / half).min(1)).collect();
    let mut left = 0;
    for (asked, place) in [("halves", &halves), ("apart", &ties)].into_iter().filter(|(asked, _)| !said.get(asked).arr().is_empty()) {
        let meets: Vec<Vec<usize>> = (0..place.len()).map(|v| (0..place.len()).filter(|w| *w != v && place[*w] == place[v]).collect()).collect();
        let (all, inside, mut from) = (pots.concat(), asked == "apart" && !said.get("halves").arr().is_empty(), 0);
        let mut seats: Vec<Vec<usize>> = Vec::new();
        for pot in pots.iter() {
            let (first, second) = (from..from + pot.len()).partition(|v| !inside || halves[*v] == 0);
            seats.extend([first, second]);
            from += pot.len();
        }
        let clubs: Vec<usize> = seats.iter().flatten().map(|v| all[*v]).collect(); // (in the order the seats take them)
        let rules = apart(&object([("apart", said.get(asked).clone()), ("most", said.get("most").clone())]), &clubs, world, group_of);
        let (drawn, against) = seat(&seats, &meets, &rules, None, &dice(world.random(FIRST)));
        pots.iter_mut().flatten().zip(drawn).for_each(|(club, k)| *club = clubs[k]);
        left += against;
    }
    left
}

/// Puts clubs in the seats of `pots`, which take them in their order: as they come, then two clubs of a pot change places
/// while that leaves fewer against the rules, and, when no change does, all over again from shuffled pots. `meets`: whom each
/// seat meets. `of_a_nation`: the most rivals of one other nation, by the nation of each club; it gives way before `apart`.
/// The club of each seat, and how much is left against the rules (0: they all hold).
pub fn seat(pots: &[Vec<usize>], meets: &[Vec<usize>], apart: &[Apart], of_a_nation: Option<(&[u32], usize)>, random: &dyn Fn(usize) -> usize) -> (Vec<usize>, u32) {
    let mut clubs = vec![0; pots.iter().map(Vec::len).sum()];
    pots.iter().flatten().enumerate().for_each(|(club, seat)| clubs[*seat] = club);
    let cost = |v: usize, clubs: &[usize]| {
        let own = clubs[v];
        let together = apart.iter().filter(|rule| rule[own].0 != u32::MAX).map(|rule| {
            let same = meets[v].iter().filter(|w| rule[clubs[**w]].0 == rule[own].0).count() as u32;
            (same + 1).saturating_sub(rule[own].1)
        }).sum::<u32>();
        let many = of_a_nation.map_or(0, |(nation, most)| meets[v].iter().filter(|w| {
            let n = nation[clubs[**w]];
            n != nation[own] && n != u32::MAX && meets[v].iter().take_while(|x| x != w).filter(|x| nation[clubs[**x]] == n).count() >= most
        }).count() as u32);
        100 * together + many
    };
    let all = |clubs: &[usize]| (0..clubs.len()).map(|v| cost(v, clubs)).sum::<u32>();
    let (mut best, mut looked) = ((clubs.clone(), all(&clubs)), 0);
    for turn in 0..DRAWS {
        if best.1 == 0 || looked > CHANGES {
            break;
        }
        if turn > 0 {
            for pot in pots {
                (1..pot.len()).rev().for_each(|k| clubs.swap(pot[k], pot[random(k + 1)]));
            }
        }
        loop {
            // what a change of two clubs takes off: only they and the ones they meet see it
            let mut change = (0, 0, 0);
            for (a, b) in pots.iter().flat_map(|pot| (0..pot.len()).flat_map(move |j| (0..j).map(move |i| (pot[i], pot[j])))) {
                let mut seen: Vec<usize> = [a, b].iter().chain(&meets[a]).chain(&meets[b]).copied().collect();
                seen.sort_unstable();
                seen.dedup();
                let before: u32 = seen.iter().map(|v| cost(*v, &clubs)).sum();
                clubs.swap(a, b);
                let after: u32 = seen.iter().map(|v| cost(*v, &clubs)).sum();
                clubs.swap(a, b);
                looked += seen.len();
                if before.saturating_sub(after) > change.0 {
                    change = (before - after, a, b);
                }
            }
            if change.0 == 0 {
                break;
            }
            clubs.swap(change.1, change.2);
        }
        let left = all(&clubs);
        if left < best.1 {
            best = (clubs.clone(), left);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn opponents(text: &str) -> Json {
        Json::parse(text).unwrap()
    }

    /// What must hold in every list of rounds: each whole, nobody twice against the same one, the number of each class, and
    /// half of the matches at home (one more or less of an odd number), in all and against each class.
    fn holds(t: &Table, rounds: &Rounds, of: &str) {
        assert_eq!(rounds.len(), t.games(), "{of}");
        let (mut met, mut home, mut away) = (BTreeSet::new(), vec![vec![0; t.classes]; t.clubs], vec![vec![0; t.classes]; t.clubs]);
        for round in rounds {
            assert_eq!(round.iter().flat_map(|m| [m.0, m.1]).collect::<BTreeSet<_>>().len(), t.clubs, "{of}: a round is not whole");
            for (a, b) in round {
                assert!(met.insert((*a.min(b), *a.max(b))), "{of}: {a} and {b} twice");
                home[*a][b % t.classes] += 1;
                away[*b][a % t.classes] += 1;
            }
        }
        for v in 0..t.clubs {
            let off = |h: usize, a: usize| h.abs_diff(a);
            for k in 0..t.classes {
                assert_eq!(home[v][k] + away[v][k], t.meets[v % t.classes][k], "{of}: club {v} against class {k}");
                assert!(off(home[v][k], away[v][k]) <= t.meets[v % t.classes][k] % 2, "{of}: club {v} at home against class {k}");
            }
            assert_eq!(off(home[v].iter().sum(), away[v].iter().sum()), t.games() % 2, "{of}: club {v} at home");
        }
    }

    /// Every table of up to 64 clubs: any number of pots with any number of matches they share, and groups against the others
    /// or against the next one.
    #[test]
    fn every_size() {
        let mut made = 0;
        for clubs in (2..=64).step_by(2) {
            for classes in (1..=clubs).filter(|k| clubs % k == 0) {
                let size = clubs / classes;
                for games in 1..clubs {
                    let table = Table::with_rounds(&opponents(&format!(r#"{{"pots": {classes}}}"#)), clubs, Some(games));
                    let fits = games % classes == 0 && games / classes < size && games / classes * size % 2 == 0;
                    assert_eq!(table.is_ok(), fits, "{clubs} clubs, {classes} pots, {games} matches: {:?}", table.err());
                    if let Ok((t, rounds)) = table {
                        holds(&t, &rounds, &format!("{clubs} clubs, {classes} pots, {games} matches"));
                        made += 1;
                    }
                }
                for (against, fits, games) in [("other_groups", classes > 1, clubs - size), ("next_group", classes % 2 == 0, size)] {
                    let table = Table::with_rounds(&opponents(&format!(r#"{{"groups": {classes}, "against": "{against}"}}"#)), clubs, None);
                    assert_eq!(table.is_ok(), fits, "{clubs} clubs, {classes} groups, {against}");
                    if let Ok((t, rounds)) = table {
                        holds(&t, &rounds, &format!("{clubs} clubs, {classes} groups, {against}"));
                        assert_eq!(t.games(), games);
                        made += 1;
                    }
                }
            }
        }
        assert!(made > 1900, "{made}");
    }

    /// Two groups of five whose clubs meet the ones of the other home and away (Sergipe, 2027): ten rounds, each pair once at each ground.
    #[test]
    fn crossed_groups_home_and_away() {
        let (table, rounds) = Table::with_rounds(&opponents(r#"{"groups": 2, "twice": true}"#), 10, None).unwrap();
        assert_eq!((table.games(), rounds.len()), (10, 10));
        let mut all: Vec<(usize, usize)> = rounds.concat();
        assert!(all.iter().all(|(a, b)| a % 2 != b % 2));
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), 50, "nobody meets the same club twice at one ground");
        assert_eq!(Table::read(&opponents(r#"{"groups": 2, "twice": true}"#), 10, Some(5)).err(), Some(NOT_AS_MANY));
    }

    #[test]
    fn a_matrix_says_how_many_of_each() {
        let with = |matrix: &str, of: &str, clubs: usize, games: Option<usize>| Table::with_rounds(&opponents(&format!(r#"{{{of}, "matrix": {matrix}}}"#)), clubs, games);
        // the state of São Paulo: the three of its own pot and five of the others; Amazonas: the other group and then its own;
        // two zones of an odd number of clubs, and two of each other
        for (matrix, of, clubs, games) in [("[[3, 2, 2, 1], [2, 3, 1, 2], [2, 1, 3, 2], [1, 2, 2, 3]]", r#""pots": 4"#, 16, 8), ("[[3, 4], [4, 3]]", r#""groups": 2"#, 8, 7),
            ("[[14, 2], [2, 14]]", r#""groups": 2"#, 30, 16), ("[[13, 1], [1, 13]]", r#""groups": 2"#, 28, 14), ("[[0, 1, 1], [1, 0, 1], [1, 1, 0]]", r#""pots": 3"#, 18, 2)] {
            for said in [None, Some(games)] {
                let (t, rounds) = with(matrix, of, clubs, said).unwrap_or_else(|why| panic!("{matrix}: {}", why.0));
                holds(&t, &rounds, matrix);
                assert_eq!(rounds.len(), games);
            }
        }
        let sp = "[[3, 2, 2, 1], [2, 3, 1, 2], [2, 1, 3, 2], [1, 2, 2, 3]]";
        assert_eq!(with(sp, r#""pots": 4"#, 16, Some(9)).err(), Some(NOT_AS_MANY));
        // not a square, not the same both ways, another sum, more than there are, an odd number of an odd pot in itself
        for (matrix, of, clubs) in [("[[1, 2]]", r#""pots": 2"#, 8), ("[[1, 2], [1, 2]]", r#""pots": 2"#, 8), ("[[1, 2], [2, 2]]", r#""pots": 2"#, 8), ("[[0, 5], [5, 0]]", r#""pots": 2"#, 8),
            ("[[1, 1], [1, 1]]", r#""pots": 2"#, 10), ("[[0, 0], [0, 0]]", r#""pots": 2"#, 8), (r#"[["1", 2], [2, 1]]"#, r#""pots": 2"#, 8)] {
            assert_eq!(with(matrix, of, clubs, None).err(), Some(NO_MATRIX), "{matrix}");
        }
        assert_eq!(Table::read(&opponents("{}"), 9, Some(4)).err(), Some(UNEVEN));
        assert_eq!(Table::read(&opponents(r#"{"pots": 5}"#), 36, Some(10)).err(), Some(UNEVEN));
        assert_eq!(Table::read(&opponents(r#"{"pots": 4}"#), 36, None).err(), Some(NOT_SHARED));
        assert_eq!(Table::read(&opponents(r#"{"groups": 3, "against": "next_group"}"#), 12, None).err(), Some(NO_GROUPS));
    }

    /// The order of the rounds: all of them are there, and with eight matches nobody has four in a row at home or away.
    #[test]
    fn the_order_of_the_rounds() {
        let (_, rounds) = Table::with_rounds(&opponents(r#"{"pots": 4}"#), 36, Some(8)).unwrap();
        for seed in 0..50 {
            let drawn = in_drawn_order(rounds.clone(), &dice(seed));
            assert_eq!(drawn.iter().collect::<BTreeSet<_>>(), rounds.iter().collect::<BTreeSet<_>>());
            for v in 0..36 {
                let home: Vec<bool> = drawn.iter().map(|r| r.iter().any(|m| m.0 == v)).collect();
                assert!(home.windows(4).all(|w| w.contains(&true) && w.contains(&false)), "club {v}, draw {seed}: {home:?}");
            }
        }
    }

    /// Clubs of some nations, so many of each, in the order of the pots.
    fn of_nations(numbers: &[usize]) -> Vec<u32> {
        let mut left = numbers.to_vec();
        let mut out = Vec::new();
        while left.iter().any(|n| *n > 0) { // one of each in turn: the pots are mixed
            for (nation, n) in left.iter_mut().enumerate().filter(|(_, n)| **n > 0) {
                out.push(nation as u32);
                *n -= 1;
            }
        }
        out
    }

    #[test]
    fn nobody_of_the_same_nation() {
        // 36 clubs in four pots, up to five of a nation: nobody against its own, no more than two of another
        let nation = of_nations(&[5, 5, 4, 4, 3, 3, 2, 2, 2, 1, 1, 1, 1, 1, 1]);
        let (table, rounds) = Table::with_rounds(&opponents(r#"{"pots": 4}"#), 36, Some(8)).unwrap();
        let (pots, meets, rule) = (table.pots(), rivals(&rounds), vec![nation.iter().map(|n| (*n, 1)).collect::<Apart>()]);
        for seed in 0..60 {
            let (clubs, left) = seat(&pots, &meets, &rule, Some((&nation, 2)), &dice(seed));
            assert_eq!(left, 0, "draw {seed}");
            assert_eq!(clubs.iter().collect::<BTreeSet<_>>().len(), 36);
            for v in 0..36 {
                assert_eq!(clubs[v] / 9, v % 4, "a club of another pot");
                let of = |n: u32| meets[v].iter().filter(|w| nation[clubs[**w]] == n).count();
                assert_eq!(of(nation[clubs[v]]), 0);
                assert!((0..15).all(|n| of(n) <= 2));
            }
        }
        // all of one nation: it ends, with the rule broken as often as they meet
        let one = vec![vec![(7, 1); 36]];
        assert_eq!(seat(&pots, &meets, &one, None, &dice(1)).1, 100 * 36 * 8);
    }

    #[test]
    fn the_best_against_the_worst() {
        assert_eq!([0, 2, 4, 5, 6, 8].map(crossed), [vec![], vec![0, 1], vec![0, 3, 1, 2], vec![0, 4, 1, 3, 2], vec![0, 5, 1, 4, 2, 3], vec![0, 7, 3, 4, 1, 6, 2, 5]]);
        for clubs in [4, 8, 16, 32, 64] {
            assert_eq!(crossed(clubs).chunks(2).map(|tie| tie[0]).collect::<Vec<_>>(), crossed(clubs / 2), "{clubs}: the winners");
        }
    }

    /// Nobody leaves the region, whatever is drawn: by one coordinate, by the two, with parts of another number of ties and with clubs
    /// the map does not have.
    #[test]
    fn a_round_by_region() {
        let round = Json::parse(r#"{"regions": {"longitude": 3, "altitude": 2, "latitude": 1}}"#).unwrap();
        assert_eq!((regions(&round), regions(&Json::Null)), (vec![(false, vec![0; 3])], vec![]));
        assert_eq!(regions(&Json::parse(r#"{"regions": {"latitude": [18, 14]}}"#).unwrap()), [(true, vec![18, 14])]);
        // sixteen clubs on a square of four by four, the first row the southernmost
        let square: Vec<_> = (0..16).map(|k| Some(((k / 4) as f64, (k % 4) as f64))).collect();
        for first in 0..50 {
            let shared = |at: &[Option<(f64, f64)>], by: &[(bool, Vec<usize>)], classes: Option<&[u8]>, nations: Option<&[u32]>| {
                let ties = regional(at, by, classes, nations, &dice(first));
                let mut all = ties.concat();
                all.sort();
                assert_eq!(all, (0..at.len()).collect::<Vec<_>>());
                ties
            };
            let of = |at: &[Option<(f64, f64)>], by: &[(bool, usize)], classes: Option<&[u8]>, nations: Option<&[u32]>| {
                shared(at, &by.iter().map(|(latitude, n)| (*latitude, vec![0; *n])).collect::<Vec<_>>(), classes, nations)
            };
            assert!(of(&square, &[(true, 4)], None, None).iter().all(|[a, b]| a / 4 == b / 4));
            // six ties in the south and two in the north; as three to one with ten clubs, three and two
            assert!(shared(&square, &[(true, vec![6, 2])], None, None).iter().all(|[a, b]| (*a < 12) == (*b < 12)));
            assert!(shared(&square[..10], &[(true, vec![6, 2])], None, None).iter().all(|[a, b]| (*a < 6) == (*b < 6)));
            assert!(of(&square, &[(true, 2), (false, 2)], None, None).iter().all(|[a, b]| (a / 8, a % 4 / 2) == (b / 8, b % 4 / 2)));
            assert!(of(&square[..10], &[(true, 2)], None, None).iter().all(|[a, b]| (*a < 6) == (*b < 6)), "three ties and two");
            let classes: Vec<u8> = (0..16).map(|k| (k % 4 < 2) as u8).collect();
            assert!(of(&square, &[(true, 4)], Some(&classes), None).iter().all(|[a, b]| classes[*a] != classes[*b]));
            let lost: Vec<_> = (0..4).map(|k| square[k].filter(|_| k % 2 == 1)).collect();
            assert!(of(&lost, &[(false, 2)], None, None).iter().all(|[a, b]| a % 2 == b % 2), "the ones without a place together");
            let nations: Vec<u32> = (0..16).map(|k| [7, 7, 8, u32::MAX][k % 4]).collect();
            assert!(of(&square, &[(true, 2)], None, Some(&nations)).iter().all(|[a, b]| a / 8 == b / 8 && (nations[*a] != nations[*b] || a % 4 == 3)));
            assert!(of(&square, &[(true, 2)], Some(&classes), Some(&nations)).iter().all(|[a, b]| a / 8 == b / 8 && classes[*a] != classes[*b]));
        }
    }

    #[test]
    fn groups_and_ties() {
        // eight groups of four, a club of each pot: seat 8 p + g is of group g
        let nation = of_nations(&[5, 5, 5, 4, 4, 3, 3, 2, 1]);
        let (pots, meets): (Vec<Vec<usize>>, Vec<Vec<usize>>) = ((0..4).map(|p| (8 * p..8 * p + 8).collect()).collect(), (0..32).map(|v| (0..32).filter(|w| w % 8 == v % 8 && *w != v).collect()).collect());
        let rule = vec![nation.iter().map(|n| (*n, 1)).collect::<Apart>()];
        for seed in 0..60 {
            assert_eq!(seat(&pots, &meets, &rule, None, &dice(seed)).1, 0, "draw {seed}");
        }
        // two of one label together, one of another
        let label: Apart = (0..32).map(|k| if k % 2 == 0 { (0, 2) } else { (1 + k as u32 / 6, 1) }).collect();
        assert_eq!(seat(&pots, &meets, &[label], None, &dice(3)).1, 0);
        // ties between the first ones of eight groups and the second ones: never of the same group
        let group: Apart = (0..16).map(|k| (k as u32 % 8, 1)).collect();
        let (pots, meets): (Vec<Vec<usize>>, Vec<Vec<usize>>) = (vec![(0..8).collect(), (8..16).collect()], (0..16).map(|v| vec![(v + 8) % 16]).collect());
        let (clubs, left) = seat(&pots, &meets, &[group], None, &dice(4));
        assert!(left == 0 && (0..8).all(|t| clubs[t] % 8 != clubs[t + 8] % 8 && clubs[t] < 8));
        // as they come when nothing is against the rules: nobody moves
        let none: Apart = (0..16).map(|k| (k as u32, 1)).collect();
        assert_eq!(seat(&pots, &meets, &[none, vec![(u32::MAX, 1); 16]], None, &|_| panic!("a draw")), ((0..16).collect(), 0));
    }
}
