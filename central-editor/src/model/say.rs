//! The values of a file in words: for the summaries, the differences and the tips.

use super::bracket::{bracket, counted, legs_in_words, stretch, THIRD};
use super::project::{club_name, Project};
use super::stages::{ordinal, words, Names};
use super::tree::word;
use crate::hub::json::Json;
use crate::hub::lang::{pick, Lang};
use crate::hub::rounds::from_easter;
use crate::hub::schema::competition::{BY_NATION_NAME, BY_ROUND, BY_YEAR, ENTRANT, FROM, SOURCE, STAGE, VARIANT};
use crate::hub::schema::words::{option, CONFEDERATIONS, KEYS, ROUND_NAMES, ROUND_YEARS, SENTENCES, SLOTS, WEEKDAYS};
use crate::hub::schema::{self, Code, Field, Kind, Text2, Word};

/// A number with a dot, or a comma, at each thousand.
pub fn grouped(n: i64, lang: Lang) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(if lang == Lang::En { ',' } else { '.' });
        }
        out.push(d);
    }
    if n < 0 { format!("-{out}") } else { out }
}

pub fn money(n: i64, lang: Lang) -> String {
    match n {
        -1 => pick(lang, "a share of the fund", "uma parte do fundo").to_string(),
        n => format!("£ {}", grouped(n, lang)),
    }
}

/// What a file of the library says in a sentence, in the language; any other text as it is.
pub fn sentence(text: &str, lang: Lang) -> &str {
    SENTENCES.iter().find(|w| w.0 == text).map_or(text, |w| pick(lang, w.0, w.1))
}

/// What the JSON reader says of a text it cannot read, in the language: "',' or '}' expected (line 3, column 2)".
pub fn unreadable(error: &str, lang: Lang) -> String {
    const PT: &[(&str, &str)] = &[
        ("end of text", "o arquivo acaba no meio"), ("text after the value", "há texto depois do fim"), ("unterminated string", "falta a aspa que fecha um texto"),
        ("a member's name in quotes expected", "falta o nome de um campo entre aspas"), ("':' expected", "falta \":\""), ("',' or ']' expected", "falta \",\" ou \"]\""),
        ("',' or '}' expected", "falta \",\" ou \"}\""), ("bad value", "valor inválido"), ("bad literal", "palavra inválida"), ("bad escape", "barra invertida inválida num texto"),
        ("bad \\u", "código \\u inválido"), ("bad UTF-8", "texto fora do UTF-8"), ("too deep", "níveis demais"), ("member ", "campo "), (" repeated", " repetido"),
        (" (line ", " (linha "), (", column ", ", coluna "),
    ];
    if lang == Lang::En { error.to_string() } else { PT.iter().fold(error.to_string(), |s, (en, pt)| s.replace(en, pt)) }
}

/// A number with what it counts, or the sentence in its place: "4 teams", "3 to 4 teams" for a list, "5 or 6 teams".
pub fn amount(v: &Json, one: &str, many: &str, lang: Lang) -> Option<String> {
    let each = || v.arr().iter().filter_map(Json::int);
    match (v.int().or(each().min()), each().max()) {
        (Some(a), Some(b)) if a < b => Some(format!("{a} {} {b} {many}", pick(lang, "to", "a"))),
        (Some(n), _) => Some(counted(n, one, many)),
        _ => v.str().map(|s| format!("{} {many}", sentence(s, lang))),
    }
}

/// The name of a number of a closed set; the number itself when it has none.
pub fn code(codes: &[Code], n: i64, lang: Lang) -> String {
    codes.iter().find(|c| c.0 == n).map_or_else(|| format!("{} {n}", pick(lang, "number", "número")), |c| pick(lang, c.1, c.2).to_string())
}

/// A set of places: "1st to 4th", "1st, 2nd and 5th", "from the 6th down", "all".
pub fn positions(v: &Json, lang: Lang) -> String {
    let n = |n: i64| ordinal(n, lang);
    let Some(ranges) = schema::positions(v) else { return v.str().unwrap_or("?").to_string() };
    let parts: Vec<String> = ranges.iter().map(|r| match *r {
        (1, None) => pick(lang, "all", "todos").to_string(),
        (a, None) => format!("{} {} {}", pick(lang, "from the", "do"), n(a), pick(lang, "down", "em diante")),
        (a, Some(b)) if a == b => n(a),
        (a, Some(b)) => format!("{} {} {}", n(a), pick(lang, "to", "ao"), n(b)),
    }).collect();
    // places that run on are one range
    let single: Vec<i64> = ranges.iter().filter(|r| r.1 == Some(r.0)).map(|r| r.0).collect();
    if single.len() == ranges.len() && single.len() > 2 && single.windows(2).all(|w| w[1] == w[0] + 1) {
        return format!("{} {} {}", n(single[0]), pick(lang, "to", "ao"), n(single[single.len() - 1]));
    }
    join(&parts, lang)
}

/// "a, b and c"
pub fn join(parts: &[String], lang: Lang) -> String {
    match parts {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} {} {last}", most.join(", "), pick(lang, "and", "e")),
    }
}

/// The places as the player types them ("1-4", "1, 2, 5", "6..", "all"), read and written.
pub fn positions_text(v: &Json, lang: Lang) -> String {
    match v {
        Json::Arr(a) => a.iter().filter_map(Json::int).map(|n| n.to_string()).collect::<Vec<_>>().join(", "),
        Json::Num(_) => v.int().map(|n| n.to_string()).unwrap_or_default(),
        Json::Str(s) if s == "all" => pick(lang, "all", "todos").to_string(),
        Json::Str(s) => s.split_once("..").filter(|(a, b)| !a.is_empty() && !b.is_empty()).map_or(s.clone(), |(a, b)| format!("{a}-{b}")),
        _ => String::new(),
    }
}

pub fn positions_of(text: &str) -> Option<Json> {
    let text = text.trim().to_lowercase().replace('–', "-").replace(" - ", "-");
    if ["all", "todos", "todas"].contains(&text.as_str()) {
        return Some("all".into());
    }
    let whole = |s: &str| s.trim().parse::<i64>().ok().filter(|n| (1..=512).contains(n));
    let range = |s: &str| s.split_once("..").or(s.split_once('-')).map(|(a, b)| (a.trim().to_string(), b.trim().to_string()));
    let parts: Vec<&str> = text.split([',', ' ', ';']).filter(|p| !p.is_empty()).collect();
    if let (1, Some((a, b))) = (parts.len(), range(&text)) {
        return match (whole(&a), whole(&b)) {
            (Some(x), Some(y)) if x <= y => Some(format!("{x}..{y}").into()),
            (Some(x), None) if b.is_empty() => Some(format!("{x}..").into()),
            (None, Some(y)) if a.is_empty() => Some(format!("..{y}").into()),
            _ => None,
        };
    }
    let mut out: Vec<Json> = Vec::new();
    for p in parts {
        match range(p) {
            Some((a, b)) => out.extend((whole(&a)?..=whole(&b)?).map(Json::from)),
            None => out.push(whole(p)?.into()),
        }
    }
    (!out.is_empty()).then(|| out.into())
}

const MONTHS: [(&str, &str); 12] = [("January", "janeiro"), ("February", "fevereiro"), ("March", "março"), ("April", "abril"), ("May", "maio"), ("June", "junho"),
    ("July", "julho"), ("August", "agosto"), ("September", "setembro"), ("October", "outubro"), ("November", "novembro"), ("December", "dezembro")];

/// The name of a month, from 1.
pub fn month(m: u8, lang: Lang) -> &'static str {
    let m = MONTHS[(m.clamp(1, 12) - 1) as usize];
    pick(lang, m.0, m.1)
}

/// 29 in February: a date of a file holds for every year.
pub fn days_of_month(m: u8) -> i64 {
    match m {
        2 => 29,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// The groups of nations of the original.
const GROUPS: [Word; 13] = [
    ("hispanic_america", "Hispanic America", "América hispânica"), ("central_america", "Central America", "América Central"), ("caribbean", "Caribbean", "Caribe"),
    ("mercosur", "Mercosur", "Mercosul"), ("lusophone", "Portuguese-speaking", "De língua portuguesa"), ("nordic", "Nordic countries", "Países nórdicos"), ("efta", "EFTA", "EFTA"),
    ("eea", "European Economic Area", "Espaço Econômico Europeu"), ("british_isles", "British Isles", "Ilhas Britânicas"), ("former_yugoslavia", "Former Yugoslavia", "Antiga Iugoslávia"),
    ("commonwealth", "Commonwealth", "Comunidade das Nações"), ("arab", "Arab countries", "Países árabes"), ("cotonou", "Cotonou Agreement", "Acordo de Cotonu"),
];

/// Whether the value has members or items of its own, too many for a line of words.
fn many(kind: Kind, v: &Json) -> bool {
    by_name(v).is_none() && matches!(schema::chosen(kind, v), Kind::Group(_) | Kind::Patch(_) | Kind::List(_) | Kind::Map(..))
}

/// What is told only by its name in the database.
fn by_name(v: &Json) -> Option<&str> {
    v.get("db").str().filter(|_| v.members().iter().all(|m| m.0.starts_with("db")))
}

pub struct Say<'a> {
    pub p: &'a Project,
    pub lang: Lang,
    /// The names of the stages of the file by their numbers, as the diagram has them.
    pub stages: &'a [(i64, String, i64)],
    /// Whether the file is a league.
    pub league: bool,
}

impl Say<'_> {
    fn t(&self, en: &'static str, pt: &'static str) -> &'static str {
        pick(self.lang, en, pt)
    }

    pub fn place(&self, place: &str) -> String {
        let stage = |n| self.stages.iter().find(|s| s.0 == n).map(|s| (s.1.clone(), s.2));
        words(place, &Names { stage: &stage, comp: &|id| self.comp(id), league: self.league, short: false, lang: self.lang })
    }

    /// The name of a competition by its file's id, or by the number of the database the converted files use ("@381").
    /// "bra_nat_third:0" is one of its stages. What an option is for may also be a nation, all the ones whose id starts so
    /// ("eng_*") or, with "!", the ones left out.
    pub fn comp(&self, id: &str) -> String {
        if let Some((id, stage)) = id.split_once(':') {
            let stages = self.p.file(id).map(|f| bracket(f, &|id| id.to_string(), self.lang).numbers).unwrap_or_default();
            let name = stages.into_iter().find(|s| s.0.to_string() == stage).map_or(stage.to_string(), |s| s.1);
            return format!("{}: {name}", self.comp(id));
        }
        if let Some(out) = id.strip_prefix('!') {
            return format!("{} {}", self.t("except", "menos"), self.comp(out));
        }
        if let Some(start) = id.strip_suffix('*') {
            return if start.is_empty() { self.t("all", "todas").to_string() } else { format!("{} {}", self.t("all of", "todas de"), self.comp(start.trim_end_matches('_'))) };
        }
        match id.strip_prefix('@').and_then(|n| n.parse::<i32>().ok()) {
            Some(n) => self.p.db.as_ref().and_then(|db| db.comps.iter().find(|c| c.id == n)).map_or(id.to_string(), |c| c.name.clone()),
            None => self.p.name(&if self.p.file(id).is_some() { id.to_string() } else { format!("nation:{id}") }),
        }
    }

    /// The key of a map in words: a competition by its id, or by what comes after the confederation in it
    /// ("champions_league"); "the others"; else the key with what the keys are: "14 clubs", "Round 2".
    pub fn key(&self, what: Text2, k: &str) -> String {
        // a group of nations is no competition, though one may have its name
        if what == ("Group", "Grupo") {
            return GROUPS.iter().find(|g| g.0 == k).map_or_else(|| k.replace('_', " "), |g| self.t(g.1, g.2).to_string());
        }
        let ids = || CONFEDERATIONS.iter().map(|c| format!("{}_{k}", c.0));
        if let Some(id) = std::iter::once(k.to_string()).chain(ids()).find(|id| self.p.file(id).is_some()) {
            return self.p.name(&id);
        }
        let name = self.t(what.0, what.1);
        match (KEYS.iter().find(|w| w.0 == k), k.parse::<i64>()) {
            (Some(w), _) => self.t(w.1, w.2).to_string(),
            _ if what == BY_YEAR || what == BY_NATION_NAME => k.to_string(),
            (_, Ok(n)) if what == BY_ROUND => format!("{name} {}", n + 1),
            _ if what.0.ends_with('s') => format!("{k} {}", name.to_lowercase()),
            _ => format!("{name} {k}"),
        }
    }

    /// The hub's title for an option of the library, until it gets a name here.
    pub fn option(&self, key: &str, v: &Json) -> Option<&'static str> {
        let same = |o: &Json| o.get("name") == v.get("name") && (o.get("label") == v.get("label") || v.get("label").str() == Some(""));
        let title = option(key, v.get("name").str()?)?;
        self.p.entry(key)?.original.as_ref()?.get("presets").arr().iter().any(same).then(|| self.t(title.0, title.1))
    }

    /// A value in a few words.
    pub fn value(&self, kind: Kind, v: &Json) -> String {
        let kind = schema::chosen(kind, v);
        if !schema::shape(kind, v) {
            return if v.is_null() { "–".to_string() } else { super::changes::short(v, 40) };
        }
        match kind {
            Kind::Money => money(v.int().unwrap_or(0), self.lang),
            Kind::Int(..) => v.int().unwrap_or(0).to_string(),
            Kind::Nth(..) => v.int().unwrap_or(0).saturating_add(1).to_string(),
            Kind::Bool | Kind::Switch(_) => if v.bool().unwrap_or(v.int() != Some(0)) { self.t("yes", "sim") } else { self.t("no", "não") }.to_string(),
            Kind::Choice(w) => word(w, v.str().unwrap_or(""), self.lang).to_string(),
            Kind::Code(c) => code(c, v.int().unwrap_or(0), self.lang),
            Kind::Bits(c) => {
                let n = v.int().unwrap_or(0);
                let on: Vec<String> = c.iter().filter(|c| c.0 != 0 && n & c.0 == c.0).map(|c| self.t(c.1, c.2).to_string()).collect();
                if on.is_empty() { self.t("none", "nenhuma").to_string() } else { on.join(", ") }
            }
            Kind::Comp => self.comp(v.str().unwrap_or("")),
            Kind::Nation => self.p.name(&format!("nation:{}", v.str().unwrap_or(""))),
            Kind::Side => self.place(v.str().unwrap_or("")),
            Kind::Positions => positions(v, self.lang),
            Kind::Club => club_name(v).unwrap_or("?").to_string(),
            Kind::Tuple(f) => f.iter().zip(v.arr()).map(|(f, x)| self.member(f, x)).collect::<Vec<_>>().join(" / "),
            Kind::List(item) => {
                let a = v.arr();
                match a.len() {
                    1..=6 if !many(*item, &a[0]) => a.iter().map(|x| self.value(*item, x)).collect::<Vec<_>>().join(", "),
                    n => self.items(n),
                }
            }
            Kind::Group(f) => by_name(v).map(str::to_string).or_else(|| self.day(v)).unwrap_or_else(|| self.members(f, v)),
            Kind::Map(what, item) => match v.members() {
                m if m.first().is_none_or(|x| many(*item, &x.1)) => self.items(m.len()),
                m => m.iter().take(4).map(|(k, x)| format!("{}: {}", self.key(what, k), self.value(*item, x))).collect::<Vec<_>>().join(", "),
            },
            Kind::Patch(own) => {
                let lines = || own.iter().chain(schema::patched("world"));
                let named: Vec<&str> = v.members().iter().filter_map(|(k, _)| lines().find(|f| f.key == k)).map(|f| f.label(self.lang)).collect();
                named.join(", ")
            }
            Kind::Null(n) => self.t(n.0, n.1).to_string(),
            _ if v.is_null() => "–".to_string(),
            _ => v.str().map_or_else(|| super::changes::short(v, 40), |s| sentence(s, self.lang).to_string()),
        }
    }

    /// A day of the season, by its date or by a rule: "01/03 (2nd year)", "2nd Sunday of April".
    fn day(&self, v: &Json) -> Option<String> {
        let day = match (v.get("nth").int(), v.get("month").int()) {
            (Some(n), Some(m)) => {
                let day = word(WEEKDAYS, v.get("weekday").str()?, self.lang);
                format!("{} {} {} {}", ordinal(n, self.lang), if self.lang == Lang::En { day.to_string() } else { day.to_lowercase() }, self.t("of", "de"), month(m as u8, self.lang))
            }
            _ => v.get("date").str()?.to_string(),
        };
        let only = v.members().iter().all(|m| ["nth", "weekday", "month", "date", "year"].contains(&m.0.as_str()));
        only.then(|| v.get("year").int().map_or(day.clone(), |y| format!("{day} ({})", code(ROUND_YEARS, y, self.lang).to_lowercase())))
    }

    fn items(&self, n: usize) -> String {
        if n == 0 { self.t("none", "nenhum").to_string() } else { counted(n as i64, self.t("item", "item"), self.t("items", "itens")) }
    }

    /// The value of a member, with what null means for it.
    pub fn member(&self, f: &Field, v: &Json) -> String {
        match f.null {
            Some(n) if v.is_null() => self.t(n.0, n.1).to_string(),
            _ => self.value(f.kind, v),
        }
    }

    /// The first members of a group, those of a single value before the others: "Points for a win: 3 · Points for a draw: 1".
    fn members(&self, fields: &[Field], v: &Json) -> String {
        let shown = fields.iter().filter(|f| v.has(f.key) && !matches!(f.kind, Kind::Fixed));
        let (others, single): (Vec<&Field>, Vec<&Field>) = shown.partition(|f| many(f.kind, v.get(f.key)));
        single.into_iter().chain(others).take(3).map(|f| format!("{}: {}", f.label(self.lang), self.member(f, v.get(f.key)))).collect::<Vec<_>>().join(" · ")
    }

    /// "sat 19/08", "19/08 (2nd year)"
    pub fn date(&self, v: &Json) -> String {
        let day = v.get("weekday").str().map(|w| format!("{} ", word(WEEKDAYS, w, self.lang).chars().take(3).collect::<String>().to_lowercase()));
        let date = v.get("date").str().unwrap_or("?");
        let by_easter = from_easter(date).map(|n| match n {
            0 => self.t("Easter Sunday", "domingo de Páscoa").to_string(),
            n if n < 0 => format!("{} {}", counted(-n as i64, self.t("day", "dia"), self.t("days", "dias")), self.t("before Easter", "antes da Páscoa")),
            n => format!("{} {}", counted(n as i64, self.t("day", "dia"), self.t("days", "dias")), self.t("after Easter", "depois da Páscoa")),
        });
        format!("{}{}", day.unwrap_or_default(), by_easter.unwrap_or(date.to_string()))
    }

    /// A round of a league: "sat 19/08 · Afternoon · 2 moved".
    pub fn league_round(&self, v: &Json) -> String {
        let mut out = vec![self.date(v)];
        out.extend(v.get("slot").str().map(|s| word(SLOTS, s, self.lang).to_lowercase()));
        let moved = v.get("tv").arr().len();
        if moved > 0 {
            out.push(format!("{moved} {}", self.t("on TV", "na TV")));
        }
        out.join(" · ")
    }

    /// A knockout round: "Final · sun 17/05 · 2 teams · one match".
    pub fn cup_round(&self, v: &Json) -> String {
        let mut out: Vec<String> = v.get("name").int().filter(|n| *n != 0).map(|n| code(ROUND_NAMES, n, self.lang)).into_iter().collect();
        if !v.get("match").is_null() {
            out.push(self.date(v.get("match")));
        }
        out.extend(v.at("teams.0").int().filter(|n| *n > 0).map(|n| counted(n, self.t("team", "time"), self.t("teams", "times"))));
        out.extend(v.at("pairing.1").int().map(|n| if n == 2 { self.t("two legs", "ida e volta") } else { self.t("one match", "jogo único") }.to_string()));
        out.join(" · ")
    }

    /// A stage, after its name: "2 groups · 4 teams in each · home and away", "4 rounds, the last one: Final".
    pub fn stage(&self, v: &Json) -> String {
        let mut out = Vec::new();
        if v.get("type").str() == Some("groups") {
            out.push(match v.get("count").str() {
                Some(s) => format!("{}: {}", self.t("groups", "grupos"), sentence(s, self.lang)),
                None => counted(super::stages::group_count(v), self.t("group", "grupo"), self.t("groups", "grupos")),
            });
            out.extend(amount(v.get("size"), self.t("team in each", "time em cada"), self.t("teams in each", "times em cada"), self.lang));
        }
        out.extend(v.get("legs").int().filter(|n| *n > 0).map(|n| legs_in_words(n, self.lang)));
        out.extend(stretch(v, self.lang));
        let rounds = v.get("rounds").arr();
        match rounds {
            [] => {}
            [one] => out.push(self.cup_round(one)),
            many => {
                let last = many.iter().rev().filter_map(|r| r.get("name").int()).find(|n| *n != 0 && !THIRD.contains(n));
                let last = last.map(|n| format!(", {}: {}", self.t("the last one", "a última"), code(ROUND_NAMES, n, self.lang)));
                out.push(format!("{} {}{}", many.len(), self.t("rounds", "rodadas"), last.unwrap_or_default()));
            }
        }
        if v.get("type").is_null() {
            out.push(self.t("without a type: only the game's own code knows it", "sem tipo: só o código do próprio jogo a conhece").to_string());
        }
        if !super::stages::played(v) {
            out.push(self.t("not played, only in the calendar", "não é jogada, só está no calendário").to_string());
        }
        out.join(" · ")
    }

    /// Where a line of entrants comes from, in words.
    fn from(&self, v: &Json) -> String {
        match v {
            Json::Str(_) => self.value(FROM, v),
            Json::Arr(a) => a.iter().map(|x| self.from(x)).collect::<Vec<_>>().join(" + "),
            Json::Obj(_) => {
                let field = |k: &str| SOURCE.iter().find(|f| f.key == k).map(|f| self.value(f.kind, v.get(k)));
                let mut out: Vec<String> = Vec::new();
                for k in ["db", "nation", "confederation", "divisions", "role", "nations"] {
                    if v.has(k) {
                        out.extend(field(k));
                    }
                }
                if v.has("not") {
                    out.extend(field("not").map(|n| format!("{} {n}", self.t("any but", "qualquer uma, menos"))));
                }
                out.extend(self.ranked(v));
                if v.get("outside_divisions").bool() == Some(true) {
                    out.push(self.t("clubs without a division", "clubes sem divisão").to_string());
                }
                out.join(", ")
            }
            _ => String::new(),
        }
    }

    /// "countries 1st to 4th of the UEFA ranking, but for Russia"
    fn ranked(&self, v: &Json) -> Option<String> {
        let nth = |i: usize| v.get("rank").at(&i.to_string()).int();
        let (a, b) = (nth(0)?, nth(1).unwrap_or(nth(0)?));
        let nth = |n| ordinal(n, self.lang);
        let who = if a == b { format!("{} {}", self.t("country", "país"), nth(a)) } else { format!("{} {} {} {}", self.t("countries", "países"), nth(a), self.t("to", "a"), nth(b)) };
        let of = v.get("of").str().unwrap_or("").to_uppercase();
        let ranking = match self.lang {
            Lang::En => format!("{who} of the {of} ranking"),
            Lang::Pt => format!("{who} do ranking da {of}"),
        };
        let out: Vec<String> = v.get("without").arr().iter().filter_map(Json::str).map(|n| self.p.name(&format!("nation:{n}"))).collect();
        Some(if out.is_empty() { ranking } else { format!("{ranking}, {} {}", self.t("but for", "menos"), join(&out, self.lang)) })
    }

    /// The place of the last edition a source takes its club from.
    fn placed(&self, v: &Json) -> Option<&'static str> {
        let places = [("winner", "Champion", "Campeão"), ("runner_up", "Runner-up", "Vice"), ("third", "Third", "Terceiro")];
        places.into_iter().find(|p| v.get(p.0).bool() == Some(true)).map(|p| self.t(p.1, p.2))
    }

    /// When a change by year holds: "From 2003 to 2005", "Even years".
    pub fn when(&self, v: &Json) -> String {
        let year = |k: &str| v.get(k).int();
        let mut when = match (year("from"), year("until")) {
            (Some(a), Some(b)) if a == b => format!("{} {a}", self.t("In", "Em")),
            (Some(a), Some(b)) => format!("{} {a} {} {b}", self.t("From", "De"), self.t("to", "a")),
            (Some(a), None) => format!("{} {a}", self.t("From", "A partir de")),
            (None, Some(b)) => format!("{} {b}", self.t("Until", "Até")),
            _ => String::new(),
        };
        if let Some(line) = VARIANT.iter().find(|f| f.key == "when" && v.has("when")) {
            let only = self.value(line.kind, v.get("when"));
            when = if when.is_empty() { only } else { format!("{when}, {}", only.to_lowercase()) };
        }
        when
    }

    /// A change by year: "From 2003 to 2005 · Rules, Calendar".
    pub fn variant(&self, v: &Json) -> String {
        let what: Vec<&str> = v.members().iter().filter(|(k, _)| !["from", "until", "when"].contains(&k.as_str()))
            .map(|(k, _)| VARIANT.iter().chain(schema::root("competition")).chain(schema::root("nation")).chain(STAGE).find(|f| f.key == k).map_or(k.as_str(), |f| f.label(self.lang))).collect();
        [self.when(v), what.join(", ")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
    }

    /// A line of the entrants as a sentence: "1st to 4th: Brazilian Serie A · from round 2".
    pub fn entrant(&self, v: &Json) -> String {
        let clubs = v.get("clubs").arr();
        let from = self.from(v.get("from"));
        let mut head = if !clubs.is_empty() {
            let names: Vec<&str> = clubs.iter().filter_map(club_name).take(3).collect();
            let more = if clubs.len() > 3 { "…" } else { "" };
            format!("{}: {}{more}", counted(clubs.len() as i64, self.t("club", "clube"), self.t("clubs", "clubes")), names.join(", "))
        } else if let Some(who) = self.placed(v).filter(|_| !from.is_empty()) {
            format!("{who}: {from}")
        } else if let Some(x) = v.find("if_same_club") {
            let who = self.placed(x).map_or(String::new(), |w| format!("{w}: "));
            format!("{who}{} · {}", self.from(x.get("from")), self.t("when one club won both", "quando um clube venceu as duas"))
        } else if v.get("holder").bool() == Some(true) {
            self.t("The holder", "O atual campeão").to_string()
        } else if v.has("positions") {
            format!("{}: {from}", capital(&positions(v.get("positions"), self.lang)))
        } else {
            from
        };
        if head.is_empty() {
            // a rule of its own: what it is called
            head = v.members().iter().find_map(|(k, x)| ENTRANT.iter().find(|f| f.key == k && !matches!(f.kind, Kind::Fixed)).map(|f| match x {
                Json::Bool(_) => f.label(self.lang).to_string(),
                _ => format!("{}: {}", f.label(self.lang), self.value(f.kind, x)),
            })).unwrap_or_else(|| self.t("New line", "Linha nova").to_string());
        }
        let mut out = vec![head];
        for (k, en, pt) in [("nation", "clubs of", "clubes de"), ("count", "how many:", "quantos:"), ("max", "at most", "no máximo"), ("fill_to", "up to", "até completar"), ("round", "enters in round", "entra na fase"), ("from_year", "from", "a partir de"), ("until", "until", "até"), ("if_year", "only in", "só em"), ("unless_year", "not in", "menos em")] {
            if v.has(k) && !v.get(k).is_null() {
                let kind = ENTRANT.iter().find(|f| f.key == k).map_or(Kind::Fixed, |f| f.kind);
                out.push(format!("{} {}", self.t(en, pt), self.value(kind, v.get(k))));
            }
        }
        if v.get("season").str() == Some("first") {
            out.push(self.t("first season only", "só na primeira temporada").to_string());
        }
        out.join(" · ")
    }
}

/// The first letter as a capital.
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_typed_and_said() {
        for (text, json, said) in [
            ("1-4", "\"1..4\"", "1º ao 4º"),
            ("1, 2, 5", "[1, 2, 5]", "1º, 2º e 5º"),
            ("1-3, 6", "[1, 2, 3, 6]", "1º, 2º, 3º e 6º"),
            ("6..", "\"6..\"", "do 6º em diante"),
            ("todos", "\"all\"", "todos"),
            ("3 - 5", "\"3..5\"", "3º ao 5º"),
            ("7", "[7]", "7º"),
        ] {
            let v = positions_of(text).unwrap();
            assert_eq!(v, Json::parse(json).unwrap(), "{text}");
            assert_eq!(positions(&v, Lang::Pt), said);
            assert_eq!(positions_of(&positions_text(&v, Lang::Pt)), Some(v), "{text}: typed again");
        }
        assert_eq!(positions(&Json::parse("[1, 2, 3, 4]").unwrap(), Lang::En), "1st to 4th");
        for wrong in ["", "4-1", "x", "0", "1, x"] {
            assert_eq!(positions_of(wrong), None, "{wrong}");
        }
        assert_eq!((grouped(1234567, Lang::Pt), grouped(-900, Lang::En)), ("1.234.567".to_string(), "-900".to_string()));
    }

    /// Every fault of a text has its words in Portuguese.
    #[test]
    fn a_text_that_is_not_json() {
        for (text, said) in [
            ("{\"a\": ", "o arquivo acaba no meio (linha 1, coluna 7)"),
            ("{\n\"a\": 1\n\"b\": 2}", "falta \",\" ou \"}\" (linha 3, coluna 1)"),
            ("{\"a\": 1, \"a\": 2}", "campo \"a\" repetido (linha 1, coluna 13)"),
            ("{} x", "há texto depois do fim (linha 1, coluna 4)"),
            ("{a: 1}", "falta o nome de um campo entre aspas (linha 1, coluna 2)"),
            ("[1, x]", "valor inválido (linha 1, coluna 5)"),
            ("[\"\\q\"]", "barra invertida inválida num texto (linha 1, coluna 4)"),
        ] {
            assert_eq!(unreadable(&Json::parse(text).unwrap_err(), Lang::Pt), said, "{text}");
        }
    }

    /// A line of entrants says who and from where.
    fn is_whole(said: &str) -> bool {
        !said.is_empty() && !said.trim_end().ends_with(':') && !said.starts_with(" ·") && !said.contains(":  ") && !said.contains("null")
    }

    /// Every line of the catalogue too, and nothing says "null".
    #[test]
    fn the_catalogue_in_words() {
        fn files(folder: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                if e.path().is_dir() { files(&e.path(), out) } else { out.push(e.path()) }
            }
        }
        let (p, mut all) = (Project::new(), Vec::new());
        files(std::path::Path::new("../central/catalogo"), &mut all);
        let (mut wrong, mut lines) = (Vec::new(), 0);
        for f in all.iter().filter_map(|at| super::super::project::read_file(at).ok()) {
            for lang in [Lang::En, Lang::Pt] {
                let say = Say { p: &p, lang, stages: &[], league: false };
                for e in f.get("entrants").arr() {
                    let said = say.entrant(e);
                    lines += 1;
                    if !is_whole(&said) {
                        wrong.push(format!("{}: {said}: {}", f.get("id").text(), e.text()));
                    }
                }
            }
        }
        assert!(lines > 1000 && wrong.is_empty(), "{lines} {}: {:#?}", wrong.len(), &wrong[..wrong.len().min(12)]);
        for (lang, line, null) in [(Lang::En, "1st to 4th: countries 1st to 4th of the UEFA ranking", "Reserves: No limit, 14: 8"), (Lang::Pt, "1º ao 4º: países 1º a 4º do ranking da UEFA", "Reservas: Sem limite, 14: 8")] {
            let say = Say { p: &p, lang, stages: &[], league: false };
            assert_eq!(say.entrant(&Json::parse(r#"{"from": {"rank": [1, 4], "of": "uefa"}, "positions": [1, 2, 3, 4]}"#).unwrap()), line);
            let squad = Json::parse(r#"{"kind": "nation", "squad": {"non_eu_squad_by_division": {"reserve": null, "14": 8}}}"#).unwrap();
            let f = schema::find(&squad, "squad.non_eu_squad_by_division").unwrap();
            let said = say.value(f.kind, squad.at("squad.non_eu_squad_by_division"));
            assert!(!said.contains("null") && said.starts_with(null.split(',').next().unwrap()), "{said}");
        }
    }

    /// Every line of the library has its words: nothing panics and nothing is empty.
    #[test]
    fn the_library_in_words() {
        let p = Project::new();
        for lang in [Lang::En, Lang::Pt] {
            for (key, f) in p.files() {
                let say = Say { p: &p, lang, stages: &[], league: false };
                let root = schema::root(f.get("kind").str().unwrap());
                for (k, v) in f.members() {
                    if let Some(line) = root.iter().find(|x| x.key == k) {
                        say.member(line, v);
                    }
                }
                for e in f.get("entrants").arr() {
                    let said = say.entrant(e);
                    assert!(is_whole(&said), "{key}: {said}: {}", e.text());
                }
                for s in f.get("stages").arr() {
                    say.stage(s);
                }
            }
        }
        let say = Say { p: &p, lang: Lang::En, stages: &[], league: false };
        let e = Json::parse(r#"{"from": "eng_prm", "positions": [1, 2, 3], "round": 2, "until": 2005}"#).unwrap();
        assert_eq!(say.entrant(&e), "1st to 3rd: English Premier Division · enters in round 2 · until 2005");
        let e = Json::parse(r#"{"if_same_club": {"from": "eng_prm", "runner_up": true}}"#).unwrap();
        assert_eq!(say.entrant(&e), "Runner-up: English Premier Division · when one club won both");
        let e = Json::parse(r#"{"from": "continental main cup", "place": "first of its zone"}"#).unwrap();
        let pt = Say { p: &p, lang: Lang::Pt, stages: &[], league: false };
        assert_eq!((say.entrant(&e).as_str(), pt.entrant(&e).as_str()), ("Main cup of the continent", "Principal copa do continente"));
        assert_eq!(pt.value(Kind::Fixed, e.get("place")), "o primeiro da zona dele");
        let e = Json::parse(r#"{"from": {"nation": "por", "divisions": [{"db": "Portuguese Third Division"}, "none"]}, "fill_to": 128}"#).unwrap();
        assert_eq!(pt.entrant(&e), "Portugal, Portuguese Third Division, Sem divisão · até completar 128");
        for (day, en, br) in [(r#"{"nth": 2, "weekday": "sun", "month": 4}"#, "2nd Sunday of April", "2º domingo de abril"), (r#"{"date": "01/03", "year": 1}"#, "01/03 (second year)", "01/03 (2º ano)")] {
            let v = Json::parse(day).unwrap();
            assert_eq!((say.day(&v).as_deref(), pt.day(&v).as_deref()), (Some(en), Some(br)));
        }
        for (what, k, said) in [(BY_YEAR, "2001", "2001"), (BY_YEAR, "other", "The others"), (BY_ROUND, "0", "Round 1"), (("Clubs", "Clubes"), "14", "14 clubs"), (("Cup", "Copa"), "uefa_cup", "UEFA Cup")] {
            assert_eq!(say.key(what, k), said);
        }
        for (id, said) in [("*", "todas"), ("eng_*", "todas de England"), ("!eng_*", "menos todas de England"), ("spa", "Spain"), ("!spa_first", "menos Spanish First Division")] {
            assert_eq!(pt.comp(id), said);
        }
        let groups = p.file("fifa_wcq_europe").unwrap().at("stages.0");
        assert_eq!(pt.stage(groups), "grupos: 9, 8 ou 7, conforme os países isentos · 5 ou 6 times em cada · 10 rodadas");
        for (key, at, said) in [("eng_fa_cup", "stages.0", "9 rounds, the last one: Final"), ("fifa_world_cup", "stages.1", "5 rounds, the last one: Final")] {
            assert_eq!(say.stage(p.file(key).unwrap().at(at)), said);
        }
        let v = Json::parse(r#"{"from": 2003, "rules": {}, "calendar": {}}"#).unwrap();
        assert_eq!(say.variant(&v), "From 2003 · Rules, Calendar");
        let r = Json::parse(r#"{"name": 150, "match": {"date": "17/05", "year": 1, "weekday": "sun"}, "teams": [2, 1, 0, 0], "pairing": [0, 1, 0]}"#).unwrap();
        assert_eq!(say.cup_round(&r), "Final · sun 17/05 · 2 teams · one match");
    }
}
