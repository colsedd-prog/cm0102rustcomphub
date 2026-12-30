//! The file a saved game has of the object of a competition (`<name>_<row>.tmp`, CM0102/docs/MAPA_SAVE.en.md, 6), read whole before the
//! game does: the game reads it without asking, by the class it has for the competition, and a career of another version of the
//! game has other classes and other shapes. Little endian; a club is its ID.
use std::ops::Range;

/// A table or a knockout: the one the season starts with, or a stage.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub table: bool,
    pub clubs: usize,
    pub rounds: usize,
    /// The round robins of a table.
    pub legs: i64,
    /// The ties of each round of a knockout.
    pub ties: Vec<usize>,
}

/// What the file says of the shape of a season.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    pub year: i32,
    /// Whether the season is set up, and whether it is over.
    pub active: bool,
    pub closed: bool,
    pub own: Part,
    /// How many stages the season has in all, and the ones already made.
    pub stage_count: usize,
    pub stages: Vec<Part>,
    /// Who entered a cup: the book of its entrants or, without one, the clubs of its knockout. Beside each, how late it comes in, as the game writes
    /// it there: `lateness` puts them in order.
    pub entered: Vec<(i32, u8)>,
    /// How many places of its knockout still have no club.
    pub empty: usize,
    /// Where the data of its class is.
    class: Range<usize>,
    /// Whether that is the list of a cup with groups, as the hub's own have.
    list: bool,
    /// Whether the file ends without the book it counts.
    no_book: bool,
    /// Where how many stages the season has is.
    count_at: usize,
}

/// The data the classes of the game have of their own: so many bytes, then a list of fixtures (0x4f bytes), so many bytes and a list of
/// clubs.
#[derive(Clone, Copy)]
struct Class {
    first: usize,
    fixtures: Option<usize>,
    clubs: bool,
}

const fn bytes(first: usize) -> Class {
    Class { first, fixtures: None, clubs: false }
}

const fn clubs_after(first: usize) -> Class {
    Class { first, fixtures: None, clubs: true }
}

/// The classes of the original's cups, then its leagues' (tools/tmp_competicao.py names each).
const CUPS: [Class; 7] = [bytes(0), bytes(1), bytes(4), bytes(3), bytes(10), clubs_after(1), clubs_after(3)];
const LEAGUES: [Class; 15] = [bytes(0), clubs_after(0), bytes(1), bytes(4), bytes(8), bytes(11), bytes(16), bytes(22), bytes(48), bytes(50), bytes(84), bytes(164), clubs_after(1),
    Class { first: 0, fixtures: Some(5), clubs: false }, Class { first: 1, fixtures: Some(4), clubs: true }];

struct Reader<'b> {
    all: &'b [u8],
    at: usize,
}

impl<'b> Reader<'b> {
    fn take(&mut self, n: usize) -> Option<&'b [u8]> {
        let out = self.all.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(out)
    }

    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }

    fn i16(&mut self) -> Option<i16> {
        self.take(2).map(|b| i16::from_le_bytes([b[0], b[1]]))
    }

    fn i32(&mut self) -> Option<i32> {
        self.take(4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// A count of records of a size, and the records.
    fn list(&mut self, size: usize) -> Option<&'b [u8]> {
        let n = usize::try_from(self.i32()?).ok()?;
        self.take(n.checked_mul(size)?)
    }

    fn count(&mut self) -> Option<usize> {
        usize::try_from(self.i16()?).ok()
    }

    /// The statistics of the competition (`Comp_Stats`).
    fn stats(&mut self) -> Option<()> {
        self.take(4)?;
        self.list(0x76)?;
        self.take(4)?;
        self.list(0x2d)?;
        self.take(0x64 + 2 * 0x269 + 10 + 0x5c + 4)?;
        let n = usize::try_from(self.i32()?).ok()?;
        self.take(4 + n.checked_mul(0x1c)?).map(|_| ())
    }

    fn class(&mut self, class: Class) -> Option<()> {
        self.take(class.first)?;
        if let Some(after) = class.fixtures {
            self.list(0x4f)?;
            self.take(after)?;
        }
        if class.clubs {
            self.list(4)?;
        }
        Some(())
    }

    /// The averages of a table (the pointer as the memory had it) that both kinds of file have.
    fn averages(&mut self) -> Option<()> {
        let (there, n) = (self.i32()? != 0, self.count()?);
        self.take(if there { n * 0x13 } else { 0 }).map(|_| ())
    }

    /// The rounds, the teams and the ties of a knockout.
    fn knockout(&mut self, rounds: usize, clubs: usize) -> Option<Part> {
        let table = self.take(rounds * 0x68)?;
        self.take(clubs * 6)?;
        let ties: Vec<usize> = table.chunks_exact(0x68).map(|r| usize::try_from(i16::from_le_bytes([r[0x1a], r[0x1b]])).ok()).collect::<Option<_>>()?;
        self.take(0x35 * ties.iter().sum::<usize>())?;
        Some(Part { table: false, clubs, rounds, legs: 0, ties })
    }

    /// The rounds and the rows of a table; `games`: how many each club plays, -1 for all.
    fn table(&mut self, rounds: usize, clubs: usize, legs: i64, games: i16) -> Option<Part> {
        self.take(rounds * 0x41)?;
        self.averages()?;
        if clubs > 0 {
            self.take(clubs * 0x3b)?;
            if self.i32()? != 0 {
                self.take(clubs * (clubs - 1) * 0xe)?; // against each of the others
            }
            if self.i32()? != 0 {
                self.take(clubs * usize::try_from(if games == -1 { (clubs as i64 - 1) * legs } else { games as i64 }).ok()?)?; // the place after each round
            }
        }
        Some(Part { table: true, clubs, rounds, legs, ties: Vec::new() })
    }

    /// The stages already made; how many the season has.
    fn stages(&mut self) -> Option<(usize, Vec<Part>)> {
        let (count, current) = (self.i32()?, self.i32()?);
        self.u8()?;
        let made = usize::try_from(current.checked_add(1)?).ok().filter(|n| *n <= 256)?;
        let one = |r: &mut Self| match r.u8()? {
            1 => {
                r.take(2)?;
                let again = r.count()?;
                r.take(2 * again + 8)?;
                let (rounds, clubs) = (r.count()?, r.count()?);
                r.take(20)?;
                r.knockout(rounds, clubs)
            }
            2 => {
                r.take(4 + 9)?;
                let games = r.i16()?;
                r.take(3)?;
                let (legs, clubs) = (r.i16()? as i64, r.count()?);
                r.take(10)?;
                let rounds = r.count()?;
                r.take(26)?;
                r.table(rounds, clubs, legs, games)
            }
            _ => None,
        };
        let stages = (0..made).map(|_| one(self)).collect::<Option<Vec<Part>>>()?;
        Some((usize::try_from(count).ok()?, stages))
    }

    fn whole(all: &'b [u8], class: Class, league: bool) -> Option<Saved> {
        let mut r = Reader { all, at: 0x50 };
        if r.i32()? != 0 {
            r.stats()?;
        }
        let from = r.at;
        r.class(class)?;
        let own_data = from..r.at;
        let (closed, active, year, own);
        let (mut entered, mut empty) = (Vec::new(), 0);
        let teams = |bytes: &[u8]| -> Vec<(i32, u8)> { bytes.chunks_exact(6).map(|t| (i32::from_le_bytes([t[0], t[1], t[2], t[3]]), t[4])).collect() };
        if league {
            r.take(2 + 2 + 1 + 4 + 4 + 8)?;
            let games = r.i16()?;
            r.take(3)?;
            closed = r.i32()? != 0;
            r.take(4 + 1 + 1 + 2 + 2)?;
            active = r.i32()? != 0;
            r.take(1)?;
            let (legs, clubs) = (r.i16()? as i64, r.count()?);
            year = r.i16()? as i32;
            r.take(1 + 1 + 2 + 4)?;
            let rounds = r.count()?;
            r.take(3 + 4 + 4 + 2 + 2 + 2 + 4 + 4 + 4)?;
            own = r.table(rounds, clubs, legs, games)?;
        } else {
            r.take(4 + 3)?;
            closed = r.i32()? != 0;
            r.take(4 + 1 + 1)?;
            active = r.i32()? != 0;
            r.take(1)?;
            let (rounds, clubs) = (r.count()?, r.count()?);
            year = r.i16()? as i32;
            r.take(2 + 1 + 2 + 4 + 4)?;
            r.averages()?;
            r.take(4)?;
            let from = r.at + rounds * 0x68;
            own = r.knockout(rounds, clubs)?;
            entered = teams(&all[from..from + clubs * 6]);
            empty = entered.iter().filter(|e| e.0 < 0).count();
        }
        let count_at = r.at;
        let (stage_count, stages) = r.stages()?;
        let (room, held) = (r.count()?, r.count()?);
        let no_book = r.at == all.len() && room.max(held) > 0;
        if !no_book {
            let book = r.take(room * 6)?;
            if !league && held > 0 {
                entered = teams(&book[..held.min(room) * 6]);
            }
        }
        (r.at == all.len()).then_some(Saved { year, active, closed, own, stage_count, stages, entered, empty, class: own_data, list: league && class.clubs && class.first == 0 && class.fixtures.is_none(), no_book, count_at })
    }
}

impl Saved {
    /// Reads a file; `None` for one that no class of the game closes exactly. (A class does not say itself: of two that close, both have the same
    /// numbers, and what differs between them stays out of the hub's own.)
    pub fn read(file: &[u8]) -> Option<Saved> {
        CUPS.iter().map(|c| (c, false)).chain(LEAGUES.iter().map(|c| (c, true))).find_map(|(class, league)| Reader::whole(file, *class, league))
    }

    /// Whether it is a cup that nobody is in yet.
    pub fn nobody(&self) -> bool {
        !self.own.table && self.empty == self.own.clubs
    }

    /// The same file for a class of the hub's: without the data of the game's own classes or, for a cup with groups, with a list of so many
    /// clubs (`groups`), all of them in the groups already; and with so many stages in all (`stages`), the ones already made among them.
    pub fn for_the_hub(&self, file: &[u8], groups: Option<usize>, stages: usize) -> Vec<u8> {
        let list = match groups {
            Some(_) if self.list && self.class.len() > 4 => file[self.class.clone()].to_vec(),
            Some(n) => (n as u32).to_le_bytes().into_iter().chain(std::iter::repeat_n(0xff, 4 * n)).collect(),
            None => Vec::new(),
        };
        let mut out = [&file[..self.class.start], &list[..], &file[self.class.end..]].concat();
        let count_at = self.count_at - self.class.len() + list.len();
        out[count_at..count_at + 4].copy_from_slice(&(stages.max(self.stages.len()) as u32).to_le_bytes());
        if self.no_book {
            let end = out.len();
            out[end - 4..].fill(0);
        }
        out
    }
}

/// How late a club comes into a cup by the number beside it in the book: in a stage after the first knockout (7), in the last round of it
/// (8, or 3 when it has no stages), in another round (13; 1 among the clubs of a knockout), or in the first.
pub fn lateness(code: u8) -> u8 {
    match code { 7 => 3, 8 | 3 => 2, 13 | 1 => 1, _ => 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table of a season as the files have it: its rounds, its rows and what each club has of the others.
    fn table(rounds: usize, clubs: usize) -> Vec<u8> {
        let mut out = vec![0; 0x41 * rounds + 6 + 0x3b * clubs];
        if clubs > 0 {
            out.extend(1i32.to_le_bytes().into_iter().chain(vec![0; clubs * (clubs - 1) * 0xe]));
            out.extend([0; 4]);
        }
        out
    }

    fn knockout(ties: &[i16], clubs: usize) -> Vec<u8> {
        let mut out: Vec<u8> = ties.iter().flat_map(|n| { let mut r = [0; 0x68]; r[0x1a..0x1c].copy_from_slice(&n.to_le_bytes()); r }).collect();
        out.extend(vec![0; 6 * clubs + 0x35 * ties.iter().sum::<i16>() as usize]);
        out
    }

    fn words(of: &[i16]) -> Vec<u8> {
        of.iter().flat_map(|n| n.to_le_bytes()).collect()
    }

    /// A league of 2027 with one table more and a knockout of four, of six stages, with the data of its class `own`.
    fn league(own: &[u8], book: &[u8]) -> Vec<u8> {
        let mut f = vec![0u8; 0x54];
        f.extend(own);
        f.extend([0; 21]);
        f.extend(words(&[5]));
        f.extend([0; 3 + 4 + 10]);
        f.extend(1i32.to_le_bytes());
        f.extend([0]);
        f.extend(words(&[1, 6, 2027]));
        f.extend([0; 8]);
        f.extend(words(&[5]));
        f.extend([0; 29]);
        f.extend(table(5, 6));
        f.extend([6, 0, 0, 0, 1, 0, 0, 0, 0]);
        f.extend([2]);
        f.extend(words(&[6, 5]));
        f.extend([0; 9]);
        f.extend(words(&[5]));
        f.extend([0; 3]);
        f.extend(words(&[1, 6]));
        f.extend([0; 10]);
        f.extend(words(&[5]));
        f.extend([0; 26]);
        f.extend(table(5, 6));
        f.extend([1]);
        f.extend(words(&[4, 2, 2, 1]));
        f.extend([0; 8]);
        f.extend(words(&[2, 4]));
        f.extend([0; 20]);
        f.extend(knockout(&[2, 1], 4));
        f.extend(book);
        f
    }

    #[test]
    fn a_league_with_stages() {
        let six = Part { table: true, clubs: 6, rounds: 5, legs: 1, ties: Vec::new() };
        let plain = league(&[], &[0; 4]);
        let read = Saved::read(&plain).unwrap();
        assert_eq!((read.year, read.active, read.closed, read.stage_count, &read.own), (2027, true, false, 6, &six));
        assert_eq!(read.stages, [six, Part { table: false, clubs: 4, rounds: 2, legs: 0, ties: vec![2, 1] }]);
        assert_eq!(read.for_the_hub(&plain, None, 6), plain);
        // the data of another class goes out, and a book that is only counted counts nothing
        let other = league(&[1; 16], &[3, 0, 2, 0]);
        assert_eq!(Saved::read(&other).unwrap().for_the_hub(&other, None, 6), plain);
        // the stages are as many as the season of the hub has, never fewer than the ones made
        for (asked, there) in [(9, 9), (0, 2)] {
            let again = Saved::read(&read.for_the_hub(&plain, None, asked)).unwrap();
            assert_eq!((again.stage_count, &again.stages), (there, &read.stages));
        }
        // a cup with groups has its own list, or one of so many empty places
        let list = league(&[1, 0, 0, 0, 7, 0, 0, 0], &[0; 4]);
        assert_eq!(Saved::read(&list).unwrap().for_the_hub(&list, Some(12), 6), list);
        let made = Saved::read(&plain).unwrap().for_the_hub(&plain, Some(12), 6);
        assert_eq!((made.len(), &made[0x54..0x5c]), (plain.len() + 52, &[12, 0, 0, 0, 0xff, 0xff, 0xff, 0xff][..]));
        assert!(Saved::read(&made).unwrap().list);
    }

    #[test]
    fn a_cup_of_a_class_of_its_own() {
        let cup = |own: &[u8]| {
            let mut f = vec![0u8; 0x54];
            f.extend(own);
            f.extend([0; 7]);
            f.extend(1i32.to_le_bytes());
            f.extend([0; 6]);
            f.extend(1i32.to_le_bytes());
            f.extend([0]);
            f.extend(words(&[2, 4, 2026]));
            f.extend([0; 13 + 6 + 4]);
            f.extend(knockout(&[2, 1], 4));
            f.extend([0, 0, 0, 0, 0xff, 0xff, 0xff, 0xff, 0, 0, 0, 0, 0]);
            f
        };
        let read = Saved::read(&cup(&[9, 9, 9])).unwrap();
        assert_eq!((read.year, read.active, read.closed, read.own.table, &read.own.ties, read.stages.len()), (2026, true, true, false, &vec![2, 1], 0));
        assert_eq!((&read.entered, read.nobody()), (&vec![(0, 0); 4], false));
        // the book of who enters, two of the three places it has room for
        let with_a_book = [&cup(&[])[..cup(&[]).len() - 4], &words(&[3, 2]), &7i32.to_le_bytes(), &[7, 0], &9i32.to_le_bytes(), &[0, 0], &[0; 6]].concat();
        assert_eq!(Saved::read(&with_a_book).unwrap().entered, [(7, 7), (9, 0)]);
        assert_eq!(read.for_the_hub(&cup(&[9, 9, 9]), None, 0), cup(&[]));
        assert!(Saved::read(&cup(&[])[..200]).is_none(), "one cut short is none");
    }
}
