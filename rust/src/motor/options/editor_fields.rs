//! What the editor (`opt_editor`) can change of a person and of a club: each field with its name, where the game keeps it, how it is typed
//! and how it is shown. Writing a field touches nothing but it, so that a draft can be put in the game while a screen is drawn and taken
//! back; what has to follow a change that counts is in `opt_editor`. The fields of a club take its record where the others take the one
//! of a person (`whose`).
use super::central_gate::language;
use super::central_names::text as from_game;
use super::opt_club::{today, tr};
use super::*;
use cm0102_central::rounds::Day;
use std::sync::LazyLock;

#[derive(Clone, Copy)]
pub(crate) enum Size {
    I8,
    I16,
    I32,
    I64,
}

/// What a link of a record goes to.
#[derive(Clone, Copy)]
pub(crate) enum To {
    Club,
    Person,
    Colour,
}

/// Where the game keeps a value.
#[derive(Clone, Copy)]
pub(crate) enum At {
    /// In the sheet of a player, in the one of who works without playing, in the record of a person, in the contract a player has.
    Sheet(u32, Size),
    Work(u32, Size),
    Person(u32, Size),
    Contract(u32, Size),
    /// In what he likes and dislikes, and in the record of a club: a link, whose number is the value (-1 for none).
    Liked(u32, To),
    Linked(u32, To),
    /// In the record of a club, in that of its ground, in its books, in the row of its board.
    Club(u32, Size),
    Ground(u32, Size),
    Books(u32, Size),
    Board(u32, Size),
    /// Read and written by routines of its own, which touch nothing else.
    Own(unsafe fn(Staff) -> Option<i64>, unsafe fn(Staff, i64)),
}

/// How a value is typed and shown.
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    /// A whole number, from one to another.
    Number(i64, i64),
    /// An attribute of 1 to 20 as the screens show it, by its number in the game: some are kept against the ability of the player.
    Rating(u32),
    /// One of those no screen shows, by its number in `opt_interface::hidden_attribute`.
    Hidden(u32),
    /// An attribute of who works without playing, by its number in the game: some are kept against his ability.
    Craft(u32),
    /// One of a list, each value with its name, and the name of what there is now.
    List(unsafe fn(Staff) -> Vec<(i64, String)>, unsafe fn(Staff) -> String),
    /// The places of a player: a list of the ratings of each one, which are fields of their own.
    Places,
    /// The number of his shirt.
    Shirt,
    /// How fit he is, in the hundred.
    Percent,
    /// The pay of a week, shown for the period and in the currency of the settings; an amount of money in it, or one there may be none of.
    Wage,
    Money,
    Bonus,
    /// The day he was born and the one his contract ends, as year × 1000 + the day of the year from 0.
    Born,
    Expiry,
    /// A country, by its three letters; the second one there may be none of.
    Country,
    Second,
    /// A name: the row it has in the table of the first names, of the second ones or of the common ones.
    Name(u32),
    /// A club or a person, by the name; there may be none.
    Club,
    Someone,
    /// One of the colours of the game.
    Colour,
    /// Yes or no, and what the game keeps for a yes.
    Yes(i64),
    /// An amount that may be below zero, what a club may spend on players, and an entry of its books (the game's words for its line and its
    /// column).
    Cash,
    Funds,
    Entry(u32, u32),
}

impl Kind {
    /// Whether it is typed; the others are chosen from a list.
    pub(crate) fn typed(self) -> bool {
        !matches!(self, Kind::List(..) | Kind::Places | Kind::Colour | Kind::Yes(_))
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Field {
    /// Its name in the save, never given to another.
    pub(crate) key: &'static str,
    /// Its name on the screen, and the one at the head of a column; the game has its own for the attributes it shows.
    name: [[&'static str; 2]; 2],
    pub(crate) kind: Kind,
    at: At,
}

const THE_GAMES: [[&str; 2]; 2] = [["", ""]; 2];

const fn rating(key: &'static str, number: u32, at: u32) -> Field {
    Field { key, name: THE_GAMES, kind: Kind::Rating(number), at: At::Sheet(at, Size::I8) }
}

const fn twenty(key: &'static str, name: [&'static str; 2], short: [&'static str; 2], at: At) -> Field {
    Field { key, name: [name, short], kind: Kind::Number(1, 20), at }
}

const fn sheet(at: u32) -> At {
    At::Sheet(at, Size::I8)
}

const fn person(at: u32) -> At {
    At::Person(at, Size::I8)
}

const fn fame(key: &'static str, name: [&'static str; 2], at: At) -> Field {
    Field { key, name: [name; 2], kind: Kind::Number(1, 10_000), at }
}

const fn craft(key: &'static str, number: u32, at: u32) -> Field {
    Field { key, name: THE_GAMES, kind: Kind::Craft(number), at: At::Work(at, Size::I8) }
}

const fn work(key: &'static str, name: [&'static str; 2], at: u32) -> Field {
    Field { key, name: [name; 2], kind: Kind::Number(1, 20), at: At::Work(at, Size::I8) }
}

/// Whether the teams of who works without playing play in a way: the words of the game for it, or nothing.
const fn habit(key: &'static str, name: [&'static str; 2], now: unsafe fn(Staff) -> String, at: u32) -> Field {
    Field { key, name: [name; 2], kind: Kind::List(yes_or_no, now), at: At::Work(at, Size::I8) }
}

const fn liked(key: &'static str, name: [&'static str; 2], kind: Kind, at: u32) -> Field {
    Field { key, name: [name; 2], kind, at: At::Liked(at, if matches!(kind, Kind::Club) { To::Club } else { To::Person }) }
}

const fn linked(key: &'static str, name: [&'static str; 2], kind: Kind, at: u32) -> Field {
    Field { key, name: [name; 2], kind, at: At::Linked(at, match kind { Kind::Club => To::Club, Kind::Someone => To::Person, _ => To::Colour }) }
}

const fn plainly(key: &'static str, name: [&'static str; 2], kind: Kind, at: At) -> Field {
    Field { key, name: [name; 2], kind, at }
}

const fn own(key: &'static str, name: [[&'static str; 2]; 2], kind: Kind, read: unsafe fn(Staff) -> Option<i64>, write: unsafe fn(Staff, i64)) -> Field {
    Field { key, name, kind, at: At::Own(read, write) }
}

const fn bonus(key: &'static str, name: [&'static str; 2], at: u32) -> Field {
    Field { key, name: [name; 2], kind: Kind::Bonus, at: At::Contract(at, Size::I32) }
}

/// Every field: of a person, of a club, and the entries of its books. A draft is written in this order.
pub(crate) static FIELDS: LazyLock<Vec<Field>> = LazyLock::new(|| OF_PEOPLE.iter().chain(OF_CLUBS).copied().chain(entries()).chain([FUNDS]).collect());

/// Whether a field is of a club.
pub(crate) fn of_a_club(k: u32) -> bool {
    k >= (OF_PEOPLE.len() as u32)
}

/// Whose a number of a draft is: a person's or, below zero, a club's.
pub(crate) unsafe fn whose(who: i32) -> Staff {
    if who < 0 { Staff(club_at((-1 - who) as i32).addr()) } else { staff_at(who as i32) }
}

/// The number of who has a field, as `whose` takes it.
pub(crate) unsafe fn number_of(k: u32, of: Staff) -> i32 {
    let id = read_i32(of.addr());
    if of_a_club(k) { -1 - id } else { id }
}

/// What a club may spend on players, the last of them all: it hangs on what the club has and on what its books say of the season.
const FUNDS: Field = Field { key: "funds", name: THE_GAMES, kind: Kind::Funds, at: At::Own(read_extra, write_extra) };

/// Those of a club.
static OF_CLUBS: &[Field] = {
    use At::{Board, Books, Ground};
    &[
        plainly("club_reputation", ["Reputation", "Reputação"], Kind::Number(1, 10_000), At::Club(club::REPUTATION, Size::I16)),
        plainly("club_status", ["Status", "Estatuto"], Kind::List(standings, standing_now), At::Club(club::PROFESSIONAL_STATUS, Size::I8)),
        plainly("plc", ["Public company", "Capital aberto"], Kind::Yes(1), At::Club(club::PLC, Size::I8)),
        plainly("training_ground", ["Training ground (16+: academy)", "Centro de treino (16+: base)"], Kind::Number(1, 20), At::Club(club::TRAINING, Size::I8)),
        plainly("attendance", ["Average attendance", "Público médio"], Kind::Number(0, 200_000), At::Club(club::ATTENDANCE, Size::I32)),
        plainly("min_attendance", ["Minimum attendance", "Público mínimo"], Kind::Number(0, 200_000), At::Club(club::MIN_ATTENDANCE, Size::I32)),
        plainly("max_attendance", ["Maximum attendance", "Público máximo"], Kind::Number(0, 200_000), At::Club(club::MAX_ATTENDANCE, Size::I32)),
        linked("rival", ["Rival", "Rival"], Kind::Club, club::RIVAL1),
        linked("rival_2", ["Rival (2)", "Rival (2)"], Kind::Club, club::RIVAL1 + 4),
        linked("rival_3", ["Rival (3)", "Rival (3)"], Kind::Club, club::RIVAL1 + 8),
        linked("idol", ["Favourite person", "Ídolo"], Kind::Someone, club::FAV_STAFF1),
        linked("idol_2", ["Favourite person (2)", "Ídolo (2)"], Kind::Someone, club::FAV_STAFF1 + 4),
        linked("idol_3", ["Favourite person (3)", "Ídolo (3)"], Kind::Someone, club::FAV_STAFF1 + 8),
        linked("unwanted", ["Disliked person", "Pessoa rejeitada"], Kind::Someone, club::DIS_STAFF1),
        linked("unwanted_2", ["Disliked person (2)", "Pessoa rejeitada (2)"], Kind::Someone, club::DIS_STAFF1 + 4),
        linked("unwanted_3", ["Disliked person (3)", "Pessoa rejeitada (3)"], Kind::Someone, club::DIS_STAFF1 + 8),
        linked("home_text", ["Home kit: text", "Uniforme 1: letras"], Kind::Colour, club::FORE_COLOUR1),
        linked("home_shirt", ["Home kit: shirt", "Uniforme 1: camisa"], Kind::Colour, club::BACK_COLOUR1),
        linked("away_text", ["Away kit: text", "Uniforme 2: letras"], Kind::Colour, club::FORE_COLOUR2),
        linked("away_shirt", ["Away kit: shirt", "Uniforme 2: camisa"], Kind::Colour, club::BACK_COLOUR2),
        linked("third_text", ["Third kit: text", "Uniforme 3: letras"], Kind::Colour, club::FORE_COLOUR3),
        linked("third_shirt", ["Third kit: shirt", "Uniforme 3: camisa"], Kind::Colour, club::BACK_COLOUR3),
        plainly("own_stadium", ["Owns its ground", "Dono do estádio"], Kind::Yes(1), At::Club(club::OWN_STADIUM, Size::I8)),
        plainly("capacity", ["Capacity", "Capacidade"], Kind::Number(1_500, 125_000), Ground(stadium::CAPACITY, Size::I32)),
        plainly("seats", ["Seats", "Lugares sentados"], Kind::Number(0, 125_000), Ground(stadium::SEATING_CAPACITY, Size::I32)),
        plainly("expansion", ["Can expand to", "Pode crescer até"], Kind::Number(0, 125_000), Ground(stadium::EXPANSION_CAPACITY, Size::I32)),
        plainly("roof", ["Retractable roof", "Teto retrátil"], Kind::Yes(255), Ground(stadium::COVERED, Size::I8)),
        plainly("heating", ["Under-soil heating", "Aquecimento do gramado"], Kind::Yes(255), Ground(stadium::UNDER_SOIL_HEATING, Size::I8)),
        plainly("board_confidence", ["Board confidence", "Confiança da diretoria"], Kind::Number(1, 10_000), Board(board_record::CONFIDENCE, Size::I16)),
        plainly("supporters_confidence", ["Supporters' confidence", "Confiança da torcida"], Kind::Number(1, 10_000), Board(board_record::SUPPORTERS_CONFIDENCE, Size::I16)),
        Field { key: "bank_balance", name: THE_GAMES, kind: Kind::Cash, at: Books(finance::BALANCE, Size::I64) },
    ]
};

/// The entries of the books: each line of the income and of the expenditure, in the four columns of the game.
fn entries() -> impl Iterator<Item = Field> {
    let wide = |at: u32| if [finance::MONTH_PLAYERS_SOLD, finance::MONTH_PLAYERS_BOUGHT].contains(&at) { Size::I64 } else { Size::I32 };
    [("income", LEDGER_INCOME_ROWS), ("expenditure", LEDGER_EXPENDITURE_ROWS)].into_iter().flat_map(move |(side, rows)| {
        rows.into_iter().enumerate().flat_map(move |(line, (label, at, _))| {
            LEDGER_BLOCKS.into_iter().zip(COLUMNS).enumerate().map(move |(column, (block, title))| {
                let key: &'static str = Box::leak(format!("{side}_{line}_{column}").into_boxed_str());
                Field { key, name: THE_GAMES, kind: Kind::Entry(label, title), at: At::Books(at - LEDGER_BLOCKS[0] + block, wide(at)) }
            })
        })
    })
}
/// The game's words for the columns: this month, the last one, this year and the last one.
pub(crate) const COLUMNS: [u32; 4] = [0x98fb5c, 0x98fb50, 0x98fb44, 0x98fb38];

/// Those of a person. The abilities and the places come first: the attributes hang on them.
static OF_PEOPLE: &[Field] = {
    use non_player as w;
    use player_sheet as s;
    use preferences as l;
    &[
        Field { key: "potential", name: [["Potential ability", "Capacidade potencial"], ["Pot", "Pot"]], kind: Kind::Number(10, 200), at: At::Sheet(s::POTENTIAL_ABILITY, Size::I16) },
        Field { key: "ability", name: [["Current ability", "Capacidade atual"], ["Abi", "Cap"]], kind: Kind::Number(1, 200), at: At::Sheet(s::CURRENT_ABILITY, Size::I16) },
        twenty("goalkeeper", ["Goalkeeper", "Goleiro"], ["GK", "GO"], sheet(s::GOALKEEPER)),
        twenty("sweeper", ["Sweeper", "Líbero"], ["SW", "LIB"], sheet(s::SWEEPER)),
        twenty("defender", ["Defender", "Defensor"], ["D", "D"], sheet(s::DEFENDER)),
        twenty("defensive_midfielder", ["Defensive midfielder", "Meio defensivo"], ["DM", "MD"], sheet(s::DEFENSIVE_MIDFIELDER)),
        twenty("midfielder", ["Midfielder", "Meio-campo"], ["M", "M"], sheet(s::MIDFIELDER)),
        twenty("attacking_midfielder", ["Attacking midfielder", "Meio ofensivo"], ["AM", "MO"], sheet(s::ATTACKING_MIDFIELDER)),
        twenty("attacker", ["Attacker", "Atacante"], ["S", "A"], sheet(s::ATTACKER)),
        twenty("wing_back", ["Wing back", "Ala"], ["WB", "Ala"], sheet(s::WING_BACK)),
        twenty("free_role", ["Free role", "Jogador livre"], ["FR", "JL"], sheet(s::FREE_ROLE)),
        twenty("right_side", ["Right side", "Lado direito"], ["R", "D"], sheet(s::RIGHT_SIDE)),
        twenty("left_side", ["Left side", "Lado esquerdo"], ["L", "E"], sheet(s::LEFT_SIDE)),
        twenty("central", ["Centre", "Centro"], ["C", "C"], sheet(s::CENTRAL)),
        rating("acceleration", 1, s::ACCELERATION),
        rating("aggression", 2, s::AGGRESSION),
        rating("agility", 3, s::AGILITY),
        rating("anticipation", 4, s::ANTICIPATION),
        rating("balance", 5, s::BALANCE),
        rating("bravery", 6, s::BRAVERY),
        rating("creativity", 7, s::VISION),
        rating("crossing", 8, s::CROSSING),
        rating("decisions", 9, s::DECISIONS),
        Field { key: "determination", name: THE_GAMES, kind: Kind::Rating(10), at: person(staff::DETERMINATION) },
        rating("dribbling", 11, s::DRIBBLING),
        rating("finishing", 12, s::FINISHING),
        rating("flair", 13, s::FLAIR),
        rating("handling", 14, s::HANDLING),
        rating("heading", 15, s::HEADING),
        rating("influence", 16, s::LEADERSHIP),
        rating("jumping", 17, s::JUMPING),
        rating("long_shots", 18, s::LONG_SHOTS),
        rating("marking", 19, s::MARKING),
        rating("off_the_ball", 20, s::MOVEMENT),
        rating("pace", 21, s::PLAYER_PACE),
        rating("passing", 22, s::PASSING),
        rating("positioning", 23, s::POSITIONING),
        rating("reflexes", 24, s::REFLEXES),
        rating("set_pieces", 25, s::FREE_KICKS),
        rating("stamina", 26, s::STAMINA),
        rating("strength", 27, s::STRENGTH),
        rating("tackling", 28, s::TACKLING),
        rating("teamwork", 29, s::TEAMWORK),
        rating("technique", 30, s::TECHNIQUE),
        rating("work_rate", 31, s::WORK_RATE),
        Field { key: "one_on_ones", name: [["One on ones", "Um contra um"], ["1v1", "1x1"]], kind: Kind::Hidden(8), at: sheet(s::ONE_ON_ONES) },
        Field { key: "penalties", name: [["Penalties", "Pênaltis"], ["Pen", "Pên"]], kind: Kind::Hidden(9), at: sheet(s::PENALTIES) },
        twenty("consistency", ["Consistency", "Regularidade"], ["Con", "Reg"], sheet(s::CONSISTENCY)),
        twenty("big_matches", ["Important matches", "Jogos decisivos"], ["Imp", "Dec"], sheet(s::IMPORTANT_MATCHES)),
        twenty("dirtiness", ["Dirtiness", "Jogo sujo"], ["Dir", "Suj"], sheet(s::DIRTINESS)),
        twenty("injury_proneness", ["Injury proneness", "Propensão a lesão"], ["Inj", "Les"], sheet(s::INJURY_PRONENESS)),
        twenty("natural_fitness", ["Natural fitness", "Preparo natural"], ["Fit", "Pre"], sheet(s::NATURAL_FITNESS)),
        twenty("versatility", ["Versatility", "Versatilidade"], ["Ver", "Ver"], sheet(s::VERSATILITY)),
        twenty("corners", ["Corners", "Escanteios"], ["Cor", "Esc"], sheet(s::CORNERS)),
        twenty("left_foot", ["Left foot", "Pé esquerdo"], ["LF", "PE"], sheet(s::LEFT_FOOT)),
        twenty("right_foot", ["Right foot", "Pé direito"], ["RF", "PD"], sheet(s::RIGHT_FOOT)),
        fame("home_reputation", ["Home reputation", "Reputação no país"], At::Sheet(s::HOME_REPUTATION, Size::I16)),
        fame("reputation", ["Current reputation", "Reputação atual"], At::Sheet(s::CURRENT_REPUTATION, Size::I16)),
        fame("world_reputation", ["World reputation", "Reputação mundial"], At::Sheet(s::WORLD_REPUTATION, Size::I16)),
        twenty("adaptability", ["Adaptability", "Adaptabilidade"], ["Ada", "Ada"], person(staff::ADAPTABILITY)),
        twenty("ambition", ["Ambition", "Ambição"], ["Amb", "Amb"], person(staff::AMBITION)),
        twenty("loyalty", ["Loyalty", "Lealdade"], ["Loy", "Lea"], person(staff::LOYALTY)),
        twenty("pressure", ["Pressure", "Pressão"], ["Prs", "Prs"], person(staff::PRESSURE)),
        twenty("professionalism", ["Professionalism", "Profissionalismo"], ["Pro", "Pro"], person(staff::PROFESSIONALISM)),
        twenty("sportsmanship", ["Sportsmanship", "Esportividade"], ["Spo", "Esp"], person(staff::SPORTSMANSHIP)),
        twenty("temperament", ["Temperament", "Temperamento"], ["Tem", "Tem"], person(staff::TEMPERAMENT)),
        own("foot", [["Preferred Foot", "Pé Preferido"], ["Foot", "Pé"]], Kind::List(feet, foot_now), read_feet, write_feet),
        Field { key: "morale", name: [["Morale", "Moral"]; 2], kind: Kind::List(morales, morale_now), at: sheet(s::PLAYER_MORALE) },
        own("condition", [["Condition", "Condição"], ["Cond.", "Cond."]], Kind::Percent, read_fitness, write_fitness),
        own("places", [["Position", "Posição"]; 2], Kind::Places, no_value, leave_it),
        own("born", [["Date of birth", "Data de nascimento"], ["Born", "Nasc."]], Kind::Born, read_born, write_born),
        own("nation", [["Nationality", "Nacionalidade"], ["Nat.", "Nac."]], Kind::Country, read_nation, write_nation),
        own("second_nation", [["Second nationality", "Segunda nacionalidade"], ["2nd", "2ª"]], Kind::Second, read_second_nation, write_second_nation),
        own("caps", [["International caps", "Jogos pela seleção"], ["Caps", "Sel."]], Kind::Number(0, 255), read_caps, write_caps),
        own("goals", [["International goals", "Gols pela seleção"], ["Goals", "Gols"]], Kind::Number(0, 255), read_goals, write_goals),
        own("wage", [["Wages", "Salário"], ["Basic Wage", "Salário"]], Kind::Wage, read_wage, write_wage),
        own("expires", [["Contract ends", "Fim do contrato"], ["Contract Expiry", "Fim do contrato"]], Kind::Expiry, read_expiry, write_expiry),
        own("squad_status", [["Squad status", "Situação no elenco"], ["Squad Status", "Situação"]], Kind::List(statuses, status_now), read_status, write_status),
        own("number", [["Shirt number", "Número da camisa"], ["Shirt", "Camisa"]], Kind::Shirt, read_number, write_number),
        own("clause", [["Release clause", "Cláusula de saída"], ["Releases", "Cláusulas"]], Kind::List(clauses, clause_now), read_clause, write_clause),
        Field { key: "release_fee", name: [["Release fee", "Valor da cláusula"]; 2], kind: Kind::Money, at: At::Contract(contract::RELEASE_FEE, Size::I32) },
        bonus("goal_bonus", ["Goal bonus", "Prêmio por gol"], contract::GOAL_BONUS),
        bonus("assist_bonus", ["Assist bonus", "Prêmio por assistência"], contract::ASSIST_BONUS),
        bonus("clean_sheet_bonus", ["Clean sheet bonus", "Prêmio por não sofrer gol"], contract::CLEAN_SHEET_BONUS),
        own("listed", [["Transfer list", "Lista de transferência"], ["Listed", "Lista"]], Kind::List(lists, listed_now), read_listed, write_listed),
        // who works without playing: his abilities first, for the same reason
        Field { key: "work_potential", name: [["Potential ability", "Capacidade potencial"]; 2], kind: Kind::Number(1, 200), at: At::Work(w::POTENTIAL_ABILITY, Size::I16) },
        Field { key: "work_ability", name: [["Current ability", "Capacidade atual"]; 2], kind: Kind::Number(1, 200), at: At::Work(w::CURRENT_ABILITY, Size::I16) },
        craft("coaching_goalkeepers", 2, w::COACHING_GKS),
        craft("coaching", 3, w::COACHING),
        craft("judging_ability", 5, w::JUDGEMENT),
        craft("judging_potential", 6, w::JUDGING_POTENTIAL),
        craft("discipline", 7, w::DISCIPLINE),
        craft("man_management", 8, w::MAN_HANDLING),
        craft("motivating", 9, w::MOTIVATING),
        craft("physiotherapy", 10, w::PHYSIOTHERAPY),
        craft("tactical_knowledge", 11, w::TACTICS),
        craft("youngsters", 12, w::YOUNGSTERS),
        fame("work_home_reputation", ["Home reputation", "Reputação no país"], At::Work(w::HOME_REPUTATION, Size::I16)),
        fame("work_reputation", ["Current reputation", "Reputação atual"], At::Work(w::CURRENT_REPUTATION, Size::I16)),
        fame("work_world_reputation", ["World reputation", "Reputação mundial"], At::Work(w::WORLD_REPUTATION, Size::I16)),
        work("attacking", ["Attacking play", "Jogo ofensivo"], w::ATTACKING),
        work("directness", ["Direct play", "Jogo direto"], w::DIRECTNESS),
        work("free_roles", ["Free roles", "Funções livres"], w::FREE_ROLES),
        work("business", ["Business acumen", "Tino comercial"], w::BUSINESS),
        work("interference", ["Interference", "Interferência"], w::INTERFERENCE),
        work("patience", ["Patience", "Paciência"], w::PATIENCE),
        work("resources", ["Resources", "Recursos"], w::RESOURCES),
        Field { key: "coaching_style", name: [["Coaching Style", "Estilo de Treino"]; 2], kind: Kind::List(coachings, coaching_now), at: At::Work(w::COACHING_TECHNIQUE, Size::I8) },
        Field { key: "formation", name: [["Preferred Formation", "Tática Preferida"]; 2], kind: Kind::List(formations, formation_now), at: At::Work(w::FORMATION, Size::I8) },
        own("style", [["Preferred Style", "Estilo de Jogo Preferido"]; 2], Kind::List(styles, style_now), read_style, write_style),
        habit("pressing", ["Closing down", "Pressão na saída de bola"], pressing_now, w::PRESSING),
        habit("offside", ["Offside trap", "Linha de impedimento"], offside_now, w::OFFSIDE),
        habit("man_marking", ["Man marking", "Marcação individual"], marking_now, w::MARKING),
        own("first_name", [["First name", "Nome"]; 2], Kind::Name(0), read_first_name, write_first_name),
        own("second_name", [["Second name", "Sobrenome"]; 2], Kind::Name(1), read_second_name, write_second_name),
        own("common_name", [["Common name", "Nome comum"]; 2], Kind::Name(2), read_common_name, write_common_name),
        liked("liked_club", ["Favourite club", "Clube favorito"], Kind::Club, l::STAFF_FAVOURITE_CLUBS1),
        liked("liked_club_2", ["Favourite club (2)", "Clube favorito (2)"], Kind::Club, l::STAFF_FAVOURITE_CLUBS1 + 4),
        liked("liked_club_3", ["Favourite club (3)", "Clube favorito (3)"], Kind::Club, l::STAFF_FAVOURITE_CLUBS1 + 8),
        liked("disliked_club", ["Disliked club", "Clube rejeitado"], Kind::Club, l::STAFF_DISLIKED_CLUBS1),
        liked("disliked_club_2", ["Disliked club (2)", "Clube rejeitado (2)"], Kind::Club, l::STAFF_DISLIKED_CLUBS1 + 4),
        liked("disliked_club_3", ["Disliked club (3)", "Clube rejeitado (3)"], Kind::Club, l::STAFF_DISLIKED_CLUBS1 + 8),
        liked("liked_person", ["Favourite person", "Pessoa favorita"], Kind::Someone, l::STAFF_FAVOURITE_STAFF1),
        liked("liked_person_2", ["Favourite person (2)", "Pessoa favorita (2)"], Kind::Someone, l::STAFF_FAVOURITE_STAFF1 + 4),
        liked("liked_person_3", ["Favourite person (3)", "Pessoa favorita (3)"], Kind::Someone, l::STAFF_FAVOURITE_STAFF1 + 8),
        liked("disliked_person", ["Disliked person", "Pessoa rejeitada"], Kind::Someone, l::STAFF_DISLIKED_STAFF1),
        liked("disliked_person_2", ["Disliked person (2)", "Pessoa rejeitada (2)"], Kind::Someone, l::STAFF_DISLIKED_STAFF1 + 4),
        liked("disliked_person_3", ["Disliked person (3)", "Pessoa rejeitada (3)"], Kind::Someone, l::STAFF_DISLIKED_STAFF1 + 8),
    ]
};

/// The fields of the places, in the order of the list of a position: where he plays, then, from `SIDES` on, on what side.
pub(crate) const PLACES: core::ops::Range<u32> = 2..14;
pub(crate) const SIDES: u32 = 11;
/// What a place is worth when it is his, and when it is not; from `PLAYS_THERE` on the game says he plays there.
pub(crate) const HIS: i64 = 20;
pub(crate) const NOT_HIS: i64 = 1;
pub(crate) const PLAYS_THERE: i64 = 15;

/// Two fields that one of a list writes at once, the first one eight bits up: the last of the three that was changed counts.
pub(crate) const BOTH: [(&str, [&str; 2]); 2] = [("foot", ["left_foot", "right_foot"]), ("style", ["attacking", "directness"])];

/// A field by its key (one that is not in the list is a programming error).
pub(crate) fn field(key: &str) -> u32 {
    FIELDS.iter().position(|f| f.key == key).unwrap_or_else(|| panic!("no field {key}")) as u32
}

impl At {
    unsafe fn address(self, p: Staff) -> Option<(u32, Size)> {
        let (record, at, size) = match self {
            At::Sheet(at, size) => (p.player().addr(), at, size),
            At::Work(at, size) => (p.non_player().addr(), at, size),
            At::Person(at, size) => (p.addr(), at, size),
            At::Contract(at, size) => (terms_of_a_player(p).addr(), at, size),
            At::Club(at, size) => (p.addr(), at, size),
            At::Ground(at, size) => (Club(p.addr()).stadium().addr(), at, size),
            At::Books(at, size) => (books_of(Club(p.addr())).addr(), at, size),
            At::Board(at, size) => (board_row_of(read_usize(G_MANAGER_MANAGER), Club(p.addr())), at, size),
            At::Liked(..) | At::Linked(..) | At::Own(..) => return None,
        };
        (record != 0).then_some((record + at, size))
    }

    unsafe fn read(self, p: Staff) -> Option<i64> {
        match self {
            At::Own(read, _) => return read(p),
            At::Liked(at, _) => return (p.staff_preferences() != 0).then(|| number_at(p.staff_preferences() + at)),
            At::Linked(at, _) => return Some(number_at(p.addr() + at)),
            _ => {}
        }
        self.address(p).map(|(at, size)| match size {
            Size::I8 => read_i8(at) as i64,
            Size::I16 => read_i16(at) as i64,
            Size::I32 => read_i32(at) as i64,
            Size::I64 => read_i64(at),
        })
    }

    unsafe fn write(self, p: Staff, v: i64) {
        match self {
            At::Own(_, write) => return write(p, v),
            At::Liked(at, to) => return write_usize(p.staff_preferences() + at, to.record(v)),
            At::Linked(at, to) => return write_usize(p.addr() + at, to.record(v)),
            _ => {}
        }
        match self.address(p) {
            Some((at, Size::I8)) => write_u8(at, v as u8),
            Some((at, Size::I16)) => write_i16(at, v as i16),
            Some((at, Size::I32)) => write_i32(at, v as i32),
            Some((at, Size::I64)) => write_i64(at, v),
            None => {}
        }
    }
}

impl To {
    /// The record of a number; none below zero.
    unsafe fn record(self, v: i64) -> u32 {
        match self {
            _ if v < 0 => 0,
            To::Club => club_at(v as i32).addr(),
            To::Person => staff_at(v as i32).addr(),
            To::Colour => colour_at(v),
        }
    }
}

/// The number of the record a link goes to; -1 for none.
unsafe fn number_at(link: u32) -> i64 {
    match read_usize(link) {
        0 => -1,
        record => read_i32(record) as i64,
    }
}

/// The game's words from a routine that writes them (which has a bar where a line must not be cut).
pub(crate) unsafe fn said_by(write: impl FnOnce(u32)) -> String {
    let mut words = [0u8; 2000];
    write(words.as_mut_ptr() as u32);
    from_game(words.as_ptr() as u32).replace('|', " ").trim().to_string()
}

/// His contract with the club he belongs to; null without one.
pub(crate) unsafe fn terms_of(p: Staff) -> Contract {
    Contract(exe::contract_manager_get_contract(read_usize(G_CONTRACT_MANAGER), p))
}

/// The same of who plays; who works without playing has less in his.
unsafe fn terms_of_a_player(p: Staff) -> Contract {
    if p.player().is_null() { Contract(0) } else { terms_of(p) }
}

/// The club of that contract.
pub(crate) unsafe fn owner_of(c: Contract) -> Club {
    if c.is_null() { Club(0) } else { club_at(read_i32(c.addr() + contract::CLUB) as i32) }
}

/// The loan by which somebody is at a club; null when he is not lent to it.
pub(super) unsafe fn loan_to(club: Club, p: Staff) -> Contract {
    let loan = Contract(exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), p));
    if !loan.is_null() && p.club_job() == club { loan } else { Contract(0) }
}

/// What a loan says in the place of a field of his contract.
pub(super) unsafe fn said_of_a_loan(k: u32, loan: Contract) -> String {
    match FIELDS[k as usize].key {
        "wage" => said_by(|out| staff_contract_format_wage_text(loan, out, 0, 2)),
        "expires" => said_by(|out| staff_contract_format_end_date_text(loan, out)),
        "squad_status" => said_by(|out| langlib_text(out, status_name((loan.squad_status() >> 4) as u32), &[])),
        _ => "-".to_string(),
    }
}

// The values read and written by routines of their own.

unsafe fn no_value(p: Staff) -> Option<i64> {
    (!p.player().is_null()).then_some(0)
}

unsafe fn leave_it(_: Staff, _: i64) {}

/// The two feet in one value: the left one, then the right one.
unsafe fn read_feet(p: Staff) -> Option<i64> {
    let sheet = p.player().addr();
    (sheet != 0).then(|| (read_u8(sheet + player_sheet::LEFT_FOOT) as i64) << 8 | read_u8(sheet + player_sheet::RIGHT_FOOT) as i64)
}

unsafe fn write_feet(p: Staff, v: i64) {
    let sheet = p.player().addr();
    write_u8(sheet + player_sheet::LEFT_FOOT, (v >> 8) as u8);
    write_u8(sheet + player_sheet::RIGHT_FOOT, v as u8);
}

unsafe fn foot_now(p: Staff) -> String {
    said_by(|out| profile_extra_row_text(0xff, p, out))
}

/// What the game calls each pair of feet, from the left one alone to the right one alone.
unsafe fn feet(p: Staff) -> Vec<(i64, String)> {
    let now = read_feet(p).unwrap_or(0);
    let mut all = Vec::new();
    for v in [20 << 8 | 1, 20 << 8 | 10, 20 << 8 | 20, 10 << 8 | 20, 1 << 8 | 20] {
        write_feet(p, v);
        all.push((v, foot_now(p)));
    }
    write_feet(p, now);
    all
}

unsafe fn morale_now(p: Staff) -> String {
    said_by(|out| contract_manager_write_morale_text(p.addr(), out, 200))
}

/// The words of the game for the morale, each in the middle of its own.
unsafe fn morales(p: Staff) -> Vec<(i64, String)> {
    let at = p.player().addr() + player_sheet::PLAYER_MORALE;
    let now = read_u8(at);
    let mut all = Vec::new();
    for v in [20, 16, 13, 10, 6, 2] {
        write_u8(at, v);
        all.push((v as i64, morale_now(p)));
    }
    write_u8(at, now);
    all
}

unsafe fn body(p: Staff) -> u32 {
    physical_record(read_usize(G_INJURY), read_usize(p.addr()))
}
/// The most of each half of how fit somebody is.
const FIT: i64 = 10_000;

/// The practice, the rest and the weariness in one value.
unsafe fn read_fitness(p: Staff) -> Option<i64> {
    let half = |at: u32| read_u16(body(p) + at) as i64;
    (!p.player().is_null()).then(|| half(physical_record::FORM) << 32 | half(physical_record::CONDITION) << 16 | half(physical_record::FATIGUE))
}

unsafe fn write_fitness(p: Staff, v: i64) {
    for (at, half) in [(physical_record::FORM, v >> 32), (physical_record::CONDITION, v >> 16), (physical_record::FATIGUE, v)] {
        write_u16(body(p) + at, half as u16);
    }
}

/// A date of the game as year × 1000 + the day of the year from 0, and back.
unsafe fn read_day(at: u32) -> i64 {
    read_u16(at + 2) as i64 * 1000 + read_i16(at) as i64
}

unsafe fn write_day(at: u32, v: i64) {
    exe::new_date(at, (v % 1000) as u32, (v / 1000) as u32);
}

/// The day he was born, which is who he is when his record goes to somebody else.
pub(crate) unsafe fn read_born(p: Staff) -> Option<i64> {
    Some(read_day(p.addr() + staff::DATE_OF_BIRTH))
}

/// The age goes with it: the game has it worked out for the day.
unsafe fn write_born(p: Staff, v: i64) {
    write_day(p.addr() + staff::DATE_OF_BIRTH, v);
    p.set_age(exe::database_get_staff_age(p, G_CURRENT_DATE as *const u16) as i16);
}

unsafe fn nation_id(n: Nation) -> i64 {
    if n.is_null() { -1 } else { read_i32(n.addr()) as i64 }
}

unsafe fn nation_of_id(id: i64) -> Nation {
    if id < 0 { Nation(0) } else { central_people::nation_at(id as u32) }
}

unsafe fn read_nation(p: Staff) -> Option<i64> {
    Some(nation_id(p.nation()))
}

unsafe fn write_nation(p: Staff, v: i64) {
    p.set_nation(nation_of_id(v));
}

unsafe fn read_second_nation(p: Staff) -> Option<i64> {
    Some(nation_id(p.second_nation()))
}

unsafe fn write_second_nation(p: Staff, v: i64) {
    p.set_second_nation(nation_of_id(v));
}

unsafe fn read_caps(p: Staff) -> Option<i64> {
    Some(p.int_apps() as i64)
}

unsafe fn write_caps(p: Staff, v: i64) {
    p.set_int_apps(v as u8);
}

unsafe fn read_goals(p: Staff) -> Option<i64> {
    Some(p.int_goals() as i64)
}

unsafe fn write_goals(p: Staff, v: i64) {
    p.set_int_goals(v as u8);
}

unsafe fn read_wage(p: Staff) -> Option<i64> {
    let c = terms_of(p);
    (!c.is_null()).then(|| read_i32(c.addr() + contract::WAGE) as i64)
}

unsafe fn write_wage(p: Staff, v: i64) {
    write_i32(terms_of(p).addr() + contract::WAGE, v as i32);
    write_i32(p.addr() + staff::WAGE, v as i32);
}

/// The day a contract ends, with its type over it: one that rolls on, or has ended, becomes a normal one again with a day.
unsafe fn read_expiry(p: Staff) -> Option<i64> {
    let c = terms_of(p);
    (!c.is_null()).then(|| (c.contract_type() as i64) << 32 | read_day(c.addr() + contract::CONTRACT_EXPIRES))
}

unsafe fn write_expiry(p: Staff, v: i64) {
    let c = terms_of(p);
    write_day(c.addr() + contract::CONTRACT_EXPIRES, v & 0xffff_ffff);
    write_day(p.addr() + staff::DATE_EXPIRES_CLUB, v & 0xffff_ffff);
    c.set_contract_type((v >> 32) as u8);
}

unsafe fn read_status(p: Staff) -> Option<i64> {
    let c = terms_of_a_player(p);
    (!c.is_null()).then(|| (c.squad_status() >> 4) as i64)
}

/// The other half of the byte is how well he speaks the language.
unsafe fn write_status(p: Staff, v: i64) {
    let c = terms_of(p);
    c.set_squad_status(c.squad_status() & 0xf | (v as u8) << 4);
}

fn status_name(k: u32) -> u32 {
    SQUAD_STATUS_NAMES.get(k as usize).copied().unwrap_or(SQUAD_STATUS_NOT_NEEDED)
}

unsafe fn status_now(p: Staff) -> String {
    said_by(|out| langlib_text(out, status_name(read_status(p).unwrap_or(0) as u32), &[]))
}

unsafe fn statuses(p: Staff) -> Vec<(i64, String)> {
    let young = p.age() as i8 <= 23;
    let mut all = Vec::new();
    for k in (1..=7u32).filter(|k| young || !matches!(k, 5 | 6)) {
        all.push((k as i64, said_by(|out| langlib_text(out, status_name(k), &[]))));
    }
    all
}

/// The club whose shirt he wears, when it has numbers.
pub(crate) unsafe fn shirt_of(p: Staff) -> Option<Club> {
    let club = p.club_job();
    let numbered = !club.is_null() && !terms_of_a_player(p).is_null() && exe::squad_manager_club_uses_squad_numbers(read_usize(G_SQUAD_MANAGER), club, 0) != 0;
    numbered.then_some(club)
}

/// The number somebody has at a club, for a match: his own one, or the one of the loan he is there by.
pub(super) unsafe fn number_at_club(p: Staff, club: Club) -> i64 {
    (exe::squad_manager_get_squad_number(read_usize(G_SQUAD_MANAGER), p, club) as i64).abs()
}

/// Who is lent to another club and keeps a number for when he comes back.
unsafe fn who_keeps(club: Club, n: i64) -> Option<Staff> {
    opt_editor::squad_of(club).into_iter().find(|q| exe::contract_manager_get_loan_contract(read_usize(G_CONTRACT_MANAGER), *q) != 0 && q.club_job() != club && number_at_club(*q, club) == n)
}

/// (Below zero the club has already told the league of it.)
unsafe fn read_number(p: Staff) -> Option<i64> {
    shirt_of(p).map(|club| exe::squad_manager_get_squad_number(read_usize(G_SQUAD_MANAGER), p, club) as i64)
}

unsafe fn write_number(p: Staff, v: i64) {
    if let Some(club) = shirt_of(p) {
        exe::squad_manager_set_squad_number(read_usize(G_SQUAD_MANAGER), p, club, v as i8 as u8 as u32);
    }
}

/// The five clauses, one byte each: not there, there, or in force.
unsafe fn read_clause(p: Staff) -> Option<i64> {
    let c = terms_of_a_player(p);
    (!c.is_null()).then(|| (0..5).map(|k| (read_u8(c.addr() + contract::NON_PROMOTION_RC + k) as i64) << (8 * k)).sum())
}

unsafe fn write_clause(p: Staff, v: i64) {
    let c = terms_of(p);
    (0..5).for_each(|k| write_u8(c.addr() + contract::NON_PROMOTION_RC + k, (v >> (8 * k)) as u8));
}

unsafe fn clause_now(p: Staff) -> String {
    let (c, now) = (terms_of(p), read_clause(p).unwrap_or(0));
    let words = said_by(|out| _ = staff_contract_get_release_clause_abbreviation(c, out, 200));
    write_clause(p, now); // (the routine that names them may write)
    words
}

/// The clauses his club and his age allow: a least fee, going down, not going up, both, and a job as a manager.
unsafe fn clauses(p: Staff) -> Vec<(i64, String)> {
    let (club, now) = (owner_of(terms_of(p)), read_clause(p).unwrap_or(0));
    let mut all = vec![(0, tr("None", "Nenhuma").to_string())];
    for (v, of) in [(1i64 << 8, &[1i8][..]), (1 << 24, &[3]), (1, &[0]), (1 << 24 | 1, &[0, 3]), (1 << 32, &[4])] {
        if v == now || of.iter().all(|k| staff_contract_is_clause_allowed(p, club, *k) != 0) {
            write_clause(p, v);
            all.push((v, clause_now(p)));
        }
    }
    write_clause(p, now);
    all
}

/// Whether he is for sale, asked to be, or is to be lent (the other bit says who works out his price).
const LISTED: u8 = 0xb;

unsafe fn read_listed(p: Staff) -> Option<i64> {
    let c = terms_of_a_player(p);
    (!c.is_null()).then(|| (c.transfer_status() & LISTED) as i64)
}

unsafe fn write_listed(p: Staff, v: i64) {
    let c = terms_of(p);
    c.set_transfer_status(c.transfer_status() & !LISTED | v as u8);
}

unsafe fn lists(_: Staff) -> Vec<(i64, String)> {
    let all = [(0, tr("Not listed", "Fora das listas")), (1, tr("Listed by the club", "À venda pelo clube")), (8, tr("Listed by request", "À venda a pedido dele")), (2, tr("Listed for loan", "Para empréstimo"))];
    all.map(|(v, words)| (v, words.to_string())).into()
}

unsafe fn listed_now(p: Staff) -> String {
    let now = read_listed(p).unwrap_or(0);
    lists(p).into_iter().find(|(v, _)| *v == if now & 1 != 0 { 1 } else { now }).map_or(String::new(), |(_, words)| words)
}

// A club.

/// Its books. (A second team has those of the first one.)
pub(crate) unsafe fn books_of(c: Club) -> Finance {
    Finance(exe::financetable_get_club_finance(read_usize(G_FINANCE_TABLE), c))
}

const STANDINGS: [[&str; 2]; 3] = [["Professional", "Profissional"], ["Semi-professional", "Semiprofissional"], ["Amateur", "Amador"]];

unsafe fn standings(_: Staff) -> Vec<(i64, String)> {
    STANDINGS.iter().enumerate().map(|(n, words)| (n as i64 + 1, tr(words[0], words[1]).to_string())).collect()
}

unsafe fn standing_now(p: Staff) -> String {
    STANDINGS.get((Club(p.addr()).professional_status() as u32).wrapping_sub(1) as usize).map_or("-", |words| tr(words[0], words[1])).to_string()
}

const COLOUR: u32 = 0x3a;

unsafe fn colour_at(v: i64) -> u32 {
    read_usize(G_COLOUR_TABLE) + v as u32 * COLOUR
}

/// The name of a colour: the database has it in English, a word and a number.
unsafe fn colour_called(v: i64) -> String {
    let name = from_game(colour_at(v) + 4);
    let words = [("Black", "Preto"), ("White", "Branco"), ("Grey", "Cinza"), ("Red", "Vermelho"), ("Orange", "Laranja"), ("Yellow", "Amarelo"), ("Green", "Verde"), ("Blue", "Azul"), ("Purple", "Roxo"),
        ("Brown", "Marrom"), ("Pink", "Rosa"), ("Gold", "Dourado"), ("Amber", "Âmbar"), ("Cyan", "Ciano")];
    words.into_iter().find_map(|(en, pt)| Some(format!("{}{}", tr(en, pt), name.strip_prefix(en)?))).unwrap_or(name)
}

unsafe fn colours() -> Vec<(i64, String)> {
    let mut all: Vec<(i64, String)> = (0..read_i32(LOAD_DB_COLOUR_COUNT) as i64).map(|v| (v, colour_called(v))).filter(|(_, name)| !name.is_empty()).collect();
    all.sort_by_key(|(_, name)| plain(name));
    all
}

/// What a club may spend on players now.
unsafe fn funds_of(c: Club) -> i64 {
    exe::finance_get_transfer_budget(books_of(c), 0, 0, 0u32, 1, 0)
}

/// What its board granted it besides. A club whose league is not in the career has no more than what it has in the bank, and a second team
/// what the first one has (`Finance::get_transfer_budget`).
unsafe fn read_extra(p: Staff) -> Option<i64> {
    let division = purse_of(p).division();
    let played = !division.is_null() && read_usize(read_usize(G_COMP_OBJECT_TABLE) + read_i32(division.addr()) as u32 * 4) != 0;
    played.then(|| read_i32(board_row_of(read_usize(G_MANAGER_MANAGER), purse_of(p)) + board_record::EXTRA_FUNDS_GRANTED) as i64)
}

unsafe fn write_extra(p: Staff, v: i64) {
    write_i32(board_row_of(read_usize(G_MANAGER_MANAGER), purse_of(p)) + board_record::EXTRA_FUNDS_GRANTED, v as i32);
}

/// The club whose money it is.
unsafe fn purse_of(p: Staff) -> Club {
    club_at(books_of(Club(p.addr())).club_id() as i32)
}

// Who works without playing.

/// The words of the game at an address of its texts.
pub(crate) unsafe fn words_at(at: u32) -> String {
    said_by(|out| langlib_text(out, at, &[0xad9c64])) // (some have a note for who translates in the place of a text)
}

/// What his sheet has at a place.
unsafe fn at_work(p: Staff, at: u32) -> i8 {
    read_i8(p.non_player().addr() + at)
}

/// The values of a list, with what the game would say of each: each is written and what there was put back.
unsafe fn each_said(p: Staff, at: u32, values: impl Iterator<Item = i8>, now: unsafe fn(Staff) -> String) -> Vec<(i64, String)> {
    let (at, mut all) = (p.non_player().addr() + at, Vec::new());
    let was = read_i8(at);
    for v in values {
        write_i8(at, v);
        all.push((v as i64, now(p)));
    }
    write_i8(at, was);
    all
}

unsafe fn coaching_now(p: Staff) -> String {
    match at_work(p, non_player::COACHING_TECHNIQUE) {
        ..=5 => words_at(0xa862e4), // "Fitness-based"
        15.. => words_at(0xa862d4), // "Technique-based"
        _ => words_at(0xa862a4), // "General"
    }
}

unsafe fn coachings(p: Staff) -> Vec<(i64, String)> {
    each_said(p, non_player::COACHING_TECHNIQUE, [3, 10, 18].into_iter(), coaching_now)
}

/// (As `profile_tab_formation` names them.)
unsafe fn formation_now(p: Staff) -> String {
    const NAMES: [u32; 9] = [0xa85d34, 0xa85d2c, 0xa85d24, 0xa85d1c, 0xa85d14, 0xa85d0c, 0xa85d00, 0xa85cf8, 0xa85cf0];
    let n = at_work(p, non_player::FORMATION) as u32;
    NAMES.get(n.wrapping_sub(1) as usize).map_or("-".to_string(), |at| words_at(*at))
}

unsafe fn formations(p: Staff) -> Vec<(i64, String)> {
    each_said(p, non_player::FORMATION, 1..=9, formation_now)
}

/// How his teams attack and how directly, in one value.
unsafe fn read_style(p: Staff) -> Option<i64> {
    (!p.non_player().is_null()).then(|| (at_work(p, non_player::ATTACKING) as i64) << 8 | at_work(p, non_player::DIRECTNESS) as i64)
}

unsafe fn write_style(p: Staff, v: i64) {
    let sheet = p.non_player().addr();
    write_i8(sheet + non_player::ATTACKING, (v >> 8) as i8);
    write_i8(sheet + non_player::DIRECTNESS, v as i8);
}

unsafe fn style_now(p: Staff) -> String {
    profile_style_text(at_work(p, non_player::ATTACKING), at_work(p, non_player::DIRECTNESS));
    from_game(JOB_TEXT).trim().to_string()
}

unsafe fn styles(p: Staff) -> Vec<(i64, String)> {
    let (now, mut all) = (read_style(p).unwrap_or(0), Vec::new());
    for attacking in [18, 10, 3] {
        for direct in [18, 10, 3] {
            let v = attacking << 8 | direct;
            write_style(p, v);
            all.push((v, style_now(p)));
        }
    }
    write_style(p, now);
    all
}

/// From here on the game says that his teams play so.
const HABIT: i8 = 15;

unsafe fn yes_or_no(_: Staff) -> Vec<(i64, String)> {
    vec![(18, tr("Yes", "Sim").to_string()), (5, tr("No", "Não").to_string())]
}

unsafe fn habit_now(p: Staff, at: u32) -> String {
    if at_work(p, at) >= HABIT { tr("Yes", "Sim") } else { tr("No", "Não") }.to_string()
}

unsafe fn pressing_now(p: Staff) -> String {
    habit_now(p, non_player::PRESSING)
}

unsafe fn offside_now(p: Staff) -> String {
    habit_now(p, non_player::OFFSIDE)
}

unsafe fn marking_now(p: Staff) -> String {
    habit_now(p, non_player::MARKING)
}

// The names, which are rows of three tables that people and referees share.

/// How many rows the load of a database leaves free after each table (`load_db_size_linked`), for the names somebody types. None with the
/// editor off: nothing of the game is in another place then, and the careers of the tests are the same to the last number.
pub(crate) fn name_room() -> i32 {
    if opt_editor::on() { 1000 } else { 0 }
}
const NAME_ROW: u32 = 0x3c;
/// The most letters of a name.
const NAME_LETTERS: u32 = 50;
/// Each table, its count, and what comes after it.
const NAMES: [(u32, u32, u32); 3] = [(G_FIRST_NAME_TABLE, LOAD_DB_FIRST_NAME_COUNT, G_SECOND_NAME_TABLE), (G_SECOND_NAME_TABLE, LOAD_DB_SECOND_NAME_COUNT, G_COMMON_NAME_TABLE),
    (G_COMMON_NAME_TABLE, G_COMMON_NAME_COUNT, G_CITY_TABLE)];

unsafe fn name_at(which: u32, row: i64) -> u32 {
    read_usize(NAMES[which as usize].0) + row as u32 * NAME_ROW
}

unsafe fn row_of_name(which: u32, at: u32) -> i64 {
    ((at - read_usize(NAMES[which as usize].0)) / NAME_ROW) as i64
}

unsafe fn read_first_name(p: Staff) -> Option<i64> {
    (p.first_name() != 0).then(|| row_of_name(0, p.first_name()))
}

unsafe fn write_first_name(p: Staff, v: i64) {
    p.set_first_name(name_at(0, v));
}

unsafe fn read_second_name(p: Staff) -> Option<i64> {
    (p.second_name() != 0).then(|| row_of_name(1, p.second_name()))
}

unsafe fn write_second_name(p: Staff, v: i64) {
    p.set_second_name(name_at(1, v));
}

unsafe fn read_common_name(p: Staff) -> Option<i64> {
    (p.common_name() != 0).then(|| row_of_name(2, p.common_name()))
}

unsafe fn write_common_name(p: Staff, v: i64) {
    p.set_common_name(name_at(2, v));
}

/// The row of a name: one that has it already, or a new one; `None` when there is no room for it. (The rows of the human managers are
/// theirs alone: the game writes over them.)
unsafe fn row_for(which: u32, words: &str) -> Option<i64> {
    let (table, counted, next) = NAMES[which as usize];
    let mut letters = cm0102_central::database::bytes(words); // (it ends in zero)
    letters.truncate(NAME_LETTERS as usize);
    if letters.last() != Some(&0) {
        letters.push(0);
    }
    let count = read_i32(counted) as i64;
    let humans: Vec<u32> = (1..=16).map(|k| staff_at(read_i32(G_STAFF_COUNT) as i32 - k)).map(|h| [h.first_name(), h.second_name(), h.common_name()][which as usize]).collect();
    let same = |at: u32| letters.iter().enumerate().all(|(k, b)| read_u8(at + (k as u32)) == *b);
    if let Some(row) = (0..count).find(|row| same(name_at(which, *row)) && (letters.len() == 1 || !humans.contains(&name_at(which, *row)))) {
        return Some(row);
    }
    if read_u32(G_DATABASE_SHARED_ALLOC_MODE) == 0 || count >= ((read_usize(next) - read_usize(table)) / NAME_ROW) as i64 {
        return None;
    }
    let at = name_at(which, count);
    core::ptr::write_bytes(at as *mut u8, 0, NAME_ROW as usize);
    core::ptr::copy_nonoverlapping(letters.as_ptr(), at as *mut u8, letters.len());
    write_i32(at + names::ID, count as i32);
    write_i32(at + names::NATION, -1);
    write_i8(at + names::WEIGHT, -1); // (nobody the game makes up gets it)
    write_i32(counted, count as i32 + 1);
    Some(count)
}

// Clubs and people by their names.

unsafe fn club_name(c: Club) -> String {
    from_game(c.addr() + club::SHORT_NAME)
}

/// How well a name answers to what was typed: the same, with a word that begins so, or having it.
fn likeness(name: &str, sought: &str) -> Option<u32> {
    name.contains(sought).then(|| if name == sought { 0 } else if name.starts_with(sought) || name.split([' ', '-', '.']).any(|word| word.starts_with(sought)) { 1 } else { 2 })
}

/// The clubs a name may be of, the likeliest first: how well it answers, then the best known one.
pub(crate) unsafe fn clubs_named(words: &str) -> Vec<Club> {
    let sought = plain(words);
    if sought.is_empty() {
        return Vec::new();
    }
    let clubs = read_i32(G_CLUB_COUNT) - 2 * read_i32(G_NATION_COUNT); // (the national sides are the last ones)
    let mut all: Vec<(u32, i32, Club)> = (0..clubs).map(|id| club_at(id as i32)).filter_map(|c| {
        let names = [club_name(c), from_game(c.addr() + club::NAME)];
        let like = names.iter().filter_map(|name| likeness(&plain(name), &sought)).min()?;
        Some((like, -(c.reputation() as i32), c))
    }).collect();
    all.sort_by_key(|(like, fame, _)| (*like, *fame));
    all.into_iter().map(|(.., c)| c).collect()
}

/// The people a name may be of, in the same way.
pub(crate) unsafe fn people_named(words: &str, asked: impl Fn(Staff) -> bool) -> Vec<Staff> {
    let sought = plain(words);
    if sought.len() < 2 {
        return Vec::new();
    }
    let named = |p: &Staff| p.classification() != 6 && p.first_name() != 0 && p.second_name() != 0; // (the others are places left free)
    let mut all: Vec<(u32, i32, Staff)> = (0..read_i32(G_STAFF_COUNT) - 16).map(|id| staff_at(id as i32)).filter(|p| named(p) && asked(*p)).filter_map(|p| {
        let like = likeness(&plain(&said_by(|out| _ = exe::database_format_staff_name(p, out, 200, 1))), &sought)?;
        let fame = if p.player().is_null() { if p.non_player().is_null() { 0 } else { p.non_player().current_reputation() as i32 } } else { p.player().current_reputation() as i32 };
        Some((like, -fame, p))
    }).collect();
    all.sort_by_key(|(like, fame, _)| (*like, *fame));
    all.into_iter().map(|(.., p)| p).collect()
}

// What is typed and what is shown.

/// The day of a value of `read_day`, and back.
pub(super) fn day_of(v: i64) -> Day {
    Day::new(1, 1, (v / 1000) as i32).plus((v % 1000) as i32)
}

pub(super) fn day_value(day: Day) -> i64 {
    day.year() as i64 * 1000 + (day - Day::new(1, 1, day.year())) as i64
}

/// A whole amount as people write it: 85000, 85.000, R$ 85 mil, 1,5m.
pub(super) fn amount_in(words: &str) -> Option<i64> {
    let words = words.to_lowercase().replace(' ', "");
    let from = words.find(|c: char| c.is_ascii_digit()).filter(|k| !words[..*k].ends_with('-'))?; // (what may be below zero is for `signed_in`)
    let digits: String = words[from..].chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ',')).collect();
    let after = &words[from + digits.len()..];
    let times = match after.chars().next() {
        Some('k') => 1e3,
        Some('b') => 1e9,
        Some('m') if after.starts_with("mil") && !after.starts_with("milh") && !after.starts_with("mill") => 1e3,
        Some('m') => 1e6,
        _ => 1.0,
    };
    let whole = |text: &str| text.chars().filter(char::is_ascii_digit).collect::<String>();
    // the last point or comma is of a fraction when what follows it is no group of three
    let last = digits.rfind(['.', ',']).filter(|k| digits.len() - k != 4 || times > 1.0);
    let number: f64 = last.map_or(whole(&digits), |k| format!("{}.{}", whole(&digits[..k]), whole(&digits[k..]))).parse().ok()?;
    Some((number * times).round() as i64)
}

/// The same with what is below zero, as -5000 or (5000).
fn signed_in(words: &str) -> Option<i64> {
    let below = words.split(|c: char| c.is_ascii_digit()).next().is_some_and(|before| before.contains(['-', '(']));
    amount_in(&words.replace(['-', '('], "")).map(|n| if below { -n } else { n })
}

/// A day as the game writes it (30.6.29) or with the whole year; two figures of a year are of the past for a birth.
pub(super) fn day_in(words: &str, born: bool, now: Day) -> Option<Day> {
    let n: Vec<i32> = words.split(|c: char| !c.is_ascii_digit()).filter(|n| !n.is_empty()).map(|n| n.parse().ok()).collect::<Option<_>>()?;
    let [d, m, y] = n[..] else { return None };
    let century = now.year() - now.year() % 100;
    let y = match y {
        0..=99 if born && century + y > now.year() => century - 100 + y,
        0..=99 => century + y,
        _ => y,
    };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(1900..3000).contains(&y) {
        return None;
    }
    let day = Day::new(d, m, y);
    (day.date() == (d, m, y)).then_some(day)
}

/// Small letters without their accents, to look for a name.
pub(crate) fn plain(words: &str) -> String {
    let bare = |c: char| match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        c => c,
    };
    words.trim().to_lowercase().chars().map(bare).collect()
}

/// The nation of three letters, or of a name, or of how it begins.
unsafe fn nation_in(words: &str) -> Option<i64> {
    let sought = plain(words);
    let all: Vec<(i64, [String; 2])> = (0..read_i32(G_NATION_COUNT) as i64).map(|id| (id, nation_of_id(id).addr()))
        .map(|(id, n)| (id, [nation::THREE_LETTER_NAME, nation::SHORT_NAME].map(|at| plain(&from_game(n + at))))).collect();
    let is = |of: &dyn Fn(&[String; 2]) -> bool| all.iter().find(|(_, names)| of(names)).map(|n| n.0);
    is(&|n| n[0] == sought).or_else(|| is(&|n| n[1] == sought)).or_else(|| is(&|n| sought.len() >= 3 && n[1].starts_with(&sought)))
}

/// How many times the pay of a week is in the period the settings show it for.
pub(super) unsafe fn weeks() -> i64 {
    match game_option_flags() {
        o if o & STATS_VIEW_WAGES_PER_WEEK != 0 => 1,
        o if o & STATS_VIEW_WAGES_PER_MONTH != 0 => 4,
        _ => 52,
    }
}

/// An amount the game keeps, in the currency of the settings, and back.
pub(super) unsafe fn in_the_currency(amount: i64) -> i64 {
    (amount as f64 * read_f64(CURRENCY_RATE)).round() as i64
}

unsafe fn from_the_currency(amount: i64) -> f64 {
    amount as f64 / read_f64(CURRENCY_RATE)
}

/// The amount the game shows nearest to one of the currency of the settings.
pub(super) unsafe fn pounds(amount: i64) -> i64 {
    let low = from_the_currency(amount).floor() as i64;
    let off = |raw: &i64| ((*raw as f64 * read_f64(CURRENCY_RATE)) as i64 - amount).abs();
    [low, low + 1].into_iter().min_by_key(off).unwrap_or(low)
}

/// How far from the ability the game keeps an attribute.
const LIMIT: i64 = 125;
/// The most of a week's pay, of an amount and of the years of a contract. (And nobody plays for nothing: the game divides by what he gets.)
pub(super) const MOST_WAGE: i64 = 1_000_000;
pub(super) const MOST_MONEY: i64 = 2_000_000_000;
const MOST_YEARS: i32 = 15;

impl Field {
    /// Whether it goes with the contract he has: another contract has its own.
    pub(crate) fn of_the_contract(&self) -> bool {
        matches!(self.at, At::Contract(..)) || matches!(self.key, "wage" | "expires" | "squad_status" | "number" | "clause" | "listed")
    }

    /// Where it is in the sheet of a player, for one that is no more than that.
    pub(crate) fn in_the_sheet(&self) -> Option<u32> {
        if let At::Sheet(at, _) = self.at { Some(at) } else { None }
    }

    /// Whether it is of the sheet of who works without playing.
    pub(crate) fn of_his_work(&self) -> bool {
        matches!(self.at, At::Work(..)) || self.key == "style"
    }

    /// Its name in the language of the game, or the short one of the head of a column.
    pub(crate) unsafe fn name(&self, short: bool) -> String {
        match self.kind {
            Kind::Rating(n) => said_by(|out| _ = exe::database_get_player_attribute_name(n, out, 100, short as u32)),
            Kind::Craft(n) => said_by(|out| _ = exe::database_get_non_player_attribute_name(n, out, 100, short as u32)),
            Kind::Entry(line, column) => format!("{}, {}", words_at(line), words_at(column)),
            Kind::Cash => words_at(0x98fadc),
            Kind::Funds => words_at(0x98fac8),
            _ => self.name[short as u32 as usize][language() as u32 as usize].to_string(),
        }
    }

    /// Whether the person has it.
    pub(crate) unsafe fn is_of(&self, p: Staff) -> bool {
        self.at.read(p).is_some()
    }

    /// The value as the game keeps it, and writing it.
    pub(crate) unsafe fn kept(&self, p: Staff) -> i64 {
        self.at.read(p).unwrap_or(0)
    }

    pub(crate) unsafe fn keep(&self, p: Staff, raw: i64) {
        self.at.write(p, raw);
    }

    /// What there is now, as it is typed or chosen.
    pub(crate) unsafe fn now(&self, p: Staff) -> i64 {
        let raw = self.kept(p);
        match self.kind {
            Kind::Rating(n) if !p.player().is_null() => exe::staff_compute_player_attribute(p, p.player(), n) as i8 as i64,
            Kind::Craft(n) => exe::staff_get_non_player_attribute(p, n) as i64,
            Kind::Hidden(k) => opt_interface::hidden_attribute(k, p) as i8 as i64,
            Kind::Percent => (exe::injury_get_condition(read_usize(G_INJURY), p, 1) as i64).clamp(0, 100),
            Kind::Expiry => raw & 0xffff_ffff,
            Kind::Shirt => raw.abs(),
            Kind::Yes(yes) if raw != 0 => yes,
            Kind::Funds => funds_of(Club(p.addr())),
            _ => raw,
        }
    }

    /// What there is to choose from, for one that is not typed.
    pub(crate) unsafe fn choices(&self, p: Staff) -> Vec<(i64, String)> {
        match self.kind {
            Kind::List(all, _) => all(p),
            Kind::Colour => colours(),
            Kind::Yes(yes) => vec![(yes, tr("Yes", "Sim").to_string()), (0, tr("No", "Não").to_string())],
            _ => Vec::new(),
        }
    }

    /// What the game is to keep for a value typed or chosen, with the abilities and the places he has now.
    pub(crate) unsafe fn to_keep(&self, p: Staff, v: i64) -> i64 {
        let raw = self.kept(p);
        match self.kind {
            Kind::Rating(_) | Kind::Hidden(_) | Kind::Craft(_) => self.rating_to_keep(p, v),
            Kind::Percent => FIT << 32 | (v * FIT / 100) << 16 | if v == 100 { 0 } else { raw & 0xffff },
            Kind::Expiry => match raw >> 32 {
                kind if matches!(kind & 0x3f, 1 | 3) => (kind & 0xc0 | 2) << 32 | v,
                kind => kind << 32 | v,
            },
            // a number the league was told of goes on so, and the clubs of the computer always tell it
            Kind::Shirt => {
                let told = raw < 0 || shirt_of(p).is_some_and(|club| exe::human_manager_is_human_club(club, 0, 1, 0, 0) == 0);
                if told { -v } else { v }
            }
            Kind::Number(..) if self.key == "goalkeeper" && v >= PLAYS_THERE => HIS, // (the game knows no half a goalkeeper)
            Kind::Yes(_) if v != 0 && raw != 0 => raw, // (it is a yes already)
            Kind::Funds => self.extra_to_keep(p, v),
            _ => v,
        }
    }

    /// The one that makes the screens show a number of 1 to 20: the same it has when it does, or one in the middle of those that do. (A
    /// match knows no top of 20, so for that one it is a little over the least that shows it.) When none does, for an ability too high
    /// for a low number, the one that comes nearest.
    unsafe fn rating_to_keep(&self, p: Staff, v: i64) -> i64 {
        let old = self.kept(p);
        let shows = |raw: i64| {
            self.keep(p, raw);
            self.now(p)
        };
        let all: Vec<(i64, i64)> = (-LIMIT..=LIMIT).map(|raw| (raw, shows(raw))).collect();
        if shows(old) == v { old } else { nearest(&all, v).unwrap_or(old) }
    }

    /// What the board has to have granted besides for the funds to be so much: they go up with it, though not as much in every country, and
    /// have a floor and a ceiling.
    unsafe fn extra_to_keep(&self, p: Staff, v: i64) -> i64 {
        let old = self.kept(p);
        let gives = |extra: i64| {
            self.keep(p, extra);
            self.now(p)
        };
        reach(gives, v, old)
    }

    pub(crate) unsafe fn shown(&self, p: Staff) -> String {
        if !self.is_of(p) {
            return "-".to_string();
        }
        let raw = self.kept(p);
        match self.kind {
            Kind::List(_, now) => now(p),
            Kind::Places => said_by(|out| _ = exe::database_format_player_positions(p.player().addr(), out, 200, 1)),
            Kind::Percent if exe::injury_get_player_injury_status(read_usize(G_INJURY), p) == 2 => tr("Inj", "Les").to_string(),
            Kind::Wage => {
                let c = terms_of(p);
                said_by(|out| staff_contract_format_wage_text(c, out, 0, 2))
            }
            Kind::Money => opt_club::money(raw, 6),
            Kind::Bonus if raw < 0 => "-".to_string(),
            Kind::Bonus => opt_club::money(raw, 0xa),
            Kind::Born => said_by(|out| _ = exe::date_get_short_date_string(p.addr() + staff::DATE_OF_BIRTH, out, 200, 0xff)),
            Kind::Expiry => {
                let c = terms_of(p);
                said_by(|out| staff_contract_format_end_date_text(c, out))
            }
            Kind::Country | Kind::Second if raw < 0 => "-".to_string(),
            Kind::Country | Kind::Second => from_game(nation_of_id(raw).addr() + nation::THREE_LETTER_NAME),
            Kind::Shirt if raw == 0 => "-".to_string(),
            Kind::Club | Kind::Someone | Kind::Colour if raw < 0 => "-".to_string(),
            Kind::Colour => colour_called(raw),
            Kind::Yes(_) => if raw != 0 { tr("Yes", "Sim") } else { tr("No", "Não") }.to_string(),
            Kind::Cash | Kind::Funds | Kind::Entry(..) => sum(self.now(p)),
            Kind::Club => club_name(club_at(raw as i32)),
            Kind::Someone => said_by(|out| _ = exe::database_format_staff_name(staff_at(raw as i32), out, 200, 1)),
            Kind::Name(which) => match from_game(name_at(which, raw)) {
                name if name.is_empty() => "-".to_string(),
                name => name,
            },
            _ => self.now(p).to_string(),
        }
    }

    /// For one that holds a colour, that colour and the ink that is read over it.
    pub(crate) unsafe fn paint(&self, p: Staff) -> Option<(u32, u32)> {
        let raw = self.kept(p);
        if !matches!(self.kind, Kind::Colour) || raw < 0 {
            return None;
        }
        let [r, g, b] = [colour::RED, colour::GREEN, colour::BLUE].map(|at| read_u8(colour_at(raw) + at) as u32);
        let ink = if r * 3 + g * 6 + b > 1275 { 0 } else { 255 };
        Some((exe::graphics_rgb_to_pixel(r, g, b, 0) as u32, exe::graphics_rgb_to_pixel(ink, ink, ink, 0) as u32))
    }

    /// What it would show with another value.
    pub(crate) unsafe fn shown_as(&self, p: Staff, v: i64) -> String {
        let was = self.kept(p);
        self.keep(p, self.to_keep(p, v));
        let words = self.shown(p);
        self.keep(p, was);
        words
    }

    /// What its place holds to be typed over.
    pub(crate) unsafe fn to_type(&self, p: Staff) -> String {
        let raw = self.kept(p);
        match self.kind {
            Kind::Wage => in_the_currency(raw * weeks()).to_string(),
            Kind::Money | Kind::Bonus => in_the_currency(raw.max(0)).to_string(),
            Kind::Cash | Kind::Funds | Kind::Entry(..) => in_the_currency(self.now(p)).to_string(),
            Kind::Percent => self.now(p).to_string(),
            Kind::Born | Kind::Expiry => {
                let (d, m, y) = day_of(raw & 0xffff_ffff).date();
                format!("{d}.{m}.{y}")
            }
            _ => self.shown(p),
        }
    }

    /// What was typed, as a value of the field, or why it is none.
    pub(crate) unsafe fn meant(&self, p: Staff, words: &str) -> Result<i64, String> {
        let number = || amount_in(words).ok_or_else(|| tr("Type a number.", "Digite um número.").to_string());
        match self.kind {
            Kind::Number(least, most) => number().map(|n| n.clamp(least, most)),
            Kind::Rating(_) | Kind::Hidden(_) | Kind::Craft(_) => number().map(|n| n.clamp(1, 20)),
            Kind::Shirt => number().map(|n| n.clamp(1, 50)).and_then(|n| match shirt_of(p).and_then(|club| who_keeps(club, n)).filter(|q| *q != p) {
                Some(q) => Err(format!("{}: {}", opt_editor::called(q), tr("he is out on loan and keeps that number.", "está emprestado e continua com esse número."))),
                None => Ok(n),
            }),
            Kind::Percent => number().map(|n| n.clamp(1, 100)),
            Kind::Wage => number().map(|n| ((from_the_currency(n) / weeks() as f64).round() as i64).clamp(1, MOST_WAGE)),
            Kind::Money | Kind::Funds | Kind::Entry(..) => number().map(|n| pounds(n).clamp(0, MOST_MONEY)),
            Kind::Cash => signed_in(words).map(|n| pounds(n).clamp(-MOST_MONEY, MOST_MONEY)).ok_or_else(|| tr("Type an amount.", "Digite um valor.").to_string()),
            Kind::Bonus => number().map(|n| if n == 0 { -1 } else { (from_the_currency(n).round() as i64).clamp(1, MOST_WAGE) }),
            Kind::Born => match day_in(words, true, today()) {
                Some(day) if (14 * 366..100 * 365).contains(&(today() - day)) => Ok(day_value(day)),
                Some(_) => Err(tr("He must be at least 14.", "Ele precisa ter 14 anos ou mais.").to_string()),
                None => Err(tr("Type the day, the month and the year, as in 15.11.97.", "Digite dia, mês e ano, como em 15.11.97.").to_string()),
            },
            Kind::Expiry => match day_in(words, false, today()) {
                Some(day) if (1..366 * MOST_YEARS).contains(&(day - today())) && day_value(day) > read_day(terms_of(p).addr() + contract::DATE_STARTED) => Ok(day_value(day)),
                Some(_) => Err(tr("A contract must end after today and within 15 years.", "O contrato termina depois de hoje e em até 15 anos.").to_string()),
                None => Err(tr("Type the day, the month and the year, as in 30.6.29.", "Digite dia, mês e ano, como em 30.6.29.").to_string()),
            },
            Kind::Second if matches!(words.trim(), "" | "-" | "0") => Ok(-1),
            Kind::Country | Kind::Second => nation_in(words).ok_or_else(|| tr("No such country: type its three letters, as in BRA.", "Não há esse país: digite as três letras, como em BRA.").to_string()),
            Kind::Club | Kind::Someone if matches!(words.trim(), "" | "-" | "0") => Ok(-1),
            Kind::Club => clubs_named(words).iter().find(|c| c.addr() != p.addr()).map(|c| read_i32(c.addr()) as i64).ok_or_else(|| tr("No club has that name.", "Não há clube com esse nome.").to_string()),
            Kind::Someone => people_named(words, |other| other != p).first().map(|other| read_i32(other.addr()) as i64).ok_or_else(|| tr("Nobody has that name.", "Não há ninguém com esse nome.").to_string()),
            Kind::Name(which) => match words.trim() {
                "" | "-" if which < 2 => Err(tr("The name cannot be empty.", "O nome não pode ficar vazio.").to_string()),
                words => row_for(which, if words == "-" { "" } else { words }).ok_or_else(|| tr("There is no room for a new name in this session: save the game and load it again.", "Não há lugar para um nome novo nesta sessão: salve e carregue o jogo.").to_string()),
            },
            Kind::List(..) | Kind::Places | Kind::Colour | Kind::Yes(_) => Err(String::new()),
        }
    }

    /// What it takes, for who is about to type it.
    pub(crate) unsafe fn takes(&self) -> String {
        let period = match weeks() {
            1 => tr("per week", "por semana"),
            4 => tr("per month", "por mês"),
            _ => tr("per year", "por ano"),
        };
        let range = |least: i64, most: i64| format!("{} {least} {} {most}", tr("from", "de"), tr("to", "a"));
        match self.kind {
            Kind::Number(least, most) => range(least, most),
            Kind::Rating(_) | Kind::Hidden(_) | Kind::Craft(_) => range(1, 20),
            Kind::Shirt => range(1, 50),
            Kind::Name(2) => tr("shown instead of the other two, or - for none", "no lugar dos outros dois, ou - para nenhum").to_string(),
            Kind::Name(_) => tr("as long as it fits", "o que couber no campo").to_string(),
            Kind::Club => tr("the name of the club, or - for none", "o nome do clube, ou - para nenhum").to_string(),
            Kind::Someone => tr("the name of the person, or - for nobody", "o nome da pessoa, ou - para ninguém").to_string(),
            Kind::Percent => range(1, 100),
            Kind::Wage => format!("{}, {period}", tr("in the game's currency", "na moeda do jogo")),
            Kind::Money | Kind::Funds | Kind::Entry(..) => tr("in the game's currency", "na moeda do jogo").to_string(),
            Kind::Cash => tr("in the game's currency, -5000 for a debt", "na moeda do jogo, -5000 para dívida").to_string(),
            Kind::Bonus => tr("in the game's currency, 0 for none", "na moeda do jogo, 0 para nenhum").to_string(),
            Kind::Born | Kind::Expiry => tr("day.month.year", "dia.mês.ano").to_string(),
            Kind::Country => tr("its three letters, as in BRA", "as três letras, como em BRA").to_string(),
            Kind::Second => tr("its three letters, or - for none", "as três letras, ou - para nenhuma").to_string(),
            Kind::List(..) | Kind::Places | Kind::Colour | Kind::Yes(_) => tr("choose from the list", "escolha na lista").to_string(),
        }
    }
}

/// An amount as the finances of the game show it: below zero, between parentheses.
pub(crate) unsafe fn sum(amount: i64) -> String {
    let words = opt_club::money(amount.abs(), opt_club::WHOLE);
    if amount < 0 { format!("({words})") } else { words }
}

/// The value that `gives` so much, which grows with it between a floor and a ceiling: the nearest to `old` that gives the floor or the
/// ceiling when what is asked is out of them, for what is spent or sold afterwards to count.
fn reach(gives: impl Fn(i64) -> i64, v: i64, old: i64) -> i64 {
    let (first, last) = (i32::MIN as i64, i32::MAX as i64);
    let (floor, ceiling) = (gives(first), gives(last));
    let v = v.clamp(floor, ceiling);
    if gives(old) == v {
        return old;
    }
    // the first that gives so much or more
    let least = |v: i64| {
        let (mut least, mut most) = (first, last);
        while least < most {
            let middle = (least + most).div_euclid(2);
            if gives(middle) < v { least = middle + 1 } else { most = middle }
        }
        least
    };
    if v == floor { least(v + 1) - 1 } else { least(v) }
}

/// Of what each kept value shows, the one to keep for `v`.
fn nearest(all: &[(i64, i64)], v: i64) -> Option<i64> {
    let good: Vec<i64> = all.iter().filter(|(_, shown)| *shown == v).map(|(raw, _)| *raw).collect();
    match good[..] {
        [] => all.iter().min_by_key(|(_, shown)| (shown - v).abs()).map(|(raw, _)| *raw),
        [first, .., last] if v == 20 => Some((first + 5).min(last)),
        [first, .., last] if v == 1 => Some((last - 5).max(first)),
        _ => Some(good[good.len() / 2]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_has_its_own_key_and_place() {
        for (k, f) in FIELDS.iter().enumerate() {
            assert_eq!(field(f.key), k as u32, "{} twice", f.key);
            assert!(matches!(f.kind, Kind::Rating(_) | Kind::Craft(_) | Kind::Entry(..) | Kind::Cash | Kind::Funds) || f.name.iter().flatten().all(|n| !n.is_empty()), "{} has no name", f.key);
        }
        for (both, each) in BOTH {
            assert!(each.iter().all(|key| field(key) != field(both)));
        }
        assert_eq!((FIELDS[PLACES.start as usize].key, FIELDS[(PLACES.end - 1) as usize].key, FIELDS[SIDES as usize].key), ("goalkeeper", "central", "right_side"));
        let mut numbers: Vec<u32> = FIELDS.iter().filter_map(|f| if let Kind::Rating(n) = f.kind { Some(n) } else { None }).collect();
        numbers.sort_unstable();
        assert_eq!(numbers, (1..=31).collect::<Vec<u32>>(), "every attribute of the game's screen");
        assert_eq!((of_a_club(field("disliked_person_3")), of_a_club(field("club_reputation")), FIELDS.iter().filter(|f| matches!(f.kind, Kind::Entry(..))).count()), (false, true, 72));
        // the last line of the expenditure, last year: twenty bytes after the others of its column
        assert!(matches!(FIELDS[field("expenditure_8_3") as usize].at, At::Books(at, Size::I32) if at == finance::LAST_SEASON_TOTALS + finance::MONTH_OTHER_COSTS - finance::MONTH_PLAYERS_BOUGHT));
    }

    #[test]
    fn amounts_as_people_write_them() {
        let of = |words: &str| amount_in(words);
        assert_eq!(["85000", "85.000", "R$ 85.000", "85k", "85 mil", "85,0k"].map(of), [Some(85_000); 6]);
        assert_eq!(["1500000", "1.500.000", "1,5m", "1.5M", "1,5 milhões", "1.5 million"].map(of), [Some(1_500_000); 6]);
        assert_eq!([of("20"), of("99%"), of("1.250"), of("0"), of(""), of("-"), of("abc"), of("-5")], [Some(20), Some(99), Some(1250), Some(0), None, None, None, None]);
        assert_eq!(["-5000", "R$ -5.000", "(5000)", "5000"].map(signed_in), [Some(-5000), Some(-5000), Some(-5000), Some(5000)]);
        assert_eq!(["-5000", "(R$ 5.000)", "5 mil", "-1,5m"].map(signed_in), [Some(-5000), Some(-5000), Some(5000), Some(-1_500_000)]);
    }

    #[test]
    fn an_amount_with_a_floor_and_a_ceiling() {
        // a base of -300, a floor of 0 and a ceiling of 1000
        let gives = |extra: i64| (extra - 300).clamp(0, 1000);
        assert_eq!([500, 1000, 5000, 0, -7].map(|v| reach(gives, v, 2_000_000)), [800, 2_000_000, 2_000_000, 300, 300], "what gives it already stays");
        assert_eq!((reach(gives, 5000, 0), reach(gives, 0, 0), reach(|_| 7, 9, 3)), (1300, 0, 3), "at the edge, and never beyond it");
    }

    #[test]
    fn days_as_the_game_writes_them() {
        let now = Day::new(26, 6, 2026);
        let of = |words: &str, born: bool| day_in(words, born, now).map(|d| d.date());
        assert_eq!((of("30.6.29", false), of("30/6/2029", false), of("15.11.97", true), of("1.2.08", true)), (Some((30, 6, 2029)), Some((30, 6, 2029)), Some((15, 11, 1997)), Some((1, 2, 2008))));
        assert_eq!([of("31.2.29", false), of("30.13.29", false), of("30.6", false), of("0.1.29", false), of("", true), of("1.1.99999", false)], [None; 6]);
        for day in [(1, 1, 2024), (29, 2, 2024), (31, 12, 2025)] {
            let day = Day::new(day.0, day.1, day.2);
            assert_eq!(day_of(day_value(day)).date(), day.date());
        }
        assert_eq!((day_value(Day::new(1, 1, 2030)), day_value(Day::new(31, 12, 2028))), (2_030_000, 2_028_365));
    }

    #[test]
    fn a_number_is_kept_so_that_the_screens_show_it() {
        // an ability of 180 shows no less than 4
        let shown = |raw: i64| ((raw + 125) / 14 + 4).min(20);
        let all: Vec<(i64, i64)> = (-125..=125).map(|raw| (raw, shown(raw))).collect();
        assert!((4..=20).all(|v| shown(nearest(&all, v).unwrap()) == v));
        assert_eq!((nearest(&all, 1), nearest(&all, 20)), (Some(-125), Some(104)), "the nearest there is, and a little over the least that shows 20");
    }

    #[test]
    fn a_name_answers_to_what_was_typed() {
        assert_eq!([likeness("palmeiras", "palmeiras"), likeness("palmeiras", "palm"), likeness("las palmas", "palm"), likeness("empalme", "palm"), likeness("santos", "palm")], [Some(0), Some(1), Some(1), Some(2), None]);
    }

    #[test]
    fn a_name_without_its_accents() {
        assert_eq!((plain(" São Tomé "), plain("CÔTE D'IVOIRE")), ("sao tome".to_string(), "cote d'ivoire".to_string()));
    }
}
