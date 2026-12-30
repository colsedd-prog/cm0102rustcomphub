//! The members of a nation's file.

use super::competition::{ABOUT, BY_COMPETITION, BY_DIVISION, COMP_REF, DAY_OFF, PERIOD, PRESET, VARIANT};
use super::words::*;
use super::Kind::*;
use super::{f, Field, Kind, Word};

pub static NATION: &[Field] = &[
    f("format", "Format", "Formato", "The mark of the hub's files", "A marca dos arquivos da central", Fixed),
    f("version", "Version", "Versão", "The version of the format", "A versão do formato", Fixed),
    f("kind", "Kind of file", "Tipo de arquivo", "Competition, nation or pack", "Competição, país ou pacote", Fixed),
    f("id", "File", "Arquivo", "The name by which the other files cite this nation", "O nome pelo qual os outros arquivos citam este país", Fixed),
    f("source", "Source", "Origem", "Where the values come from: the original game or a season", "De onde vêm os valores: o jogo original ou uma temporada", Text),
    f("status", "What is missing", "O que falta", "What the file does not describe yet", "O que o arquivo ainda não descreve", Fixed),
    f("label", "Name in the hub", "Nome na central", "Shown in the lists in place of the database's name", "Aparece nas listas no lugar do nome da base", Text),
    f("playable", "New playable nation", "País jogável novo", "A nation the original game does not let you play", "Um país que o jogo original não deixa jogar", Bool),
    f("like", "The rest as in", "O resto como em", "The nation of the original game whose transfer, squad and discipline rules this one takes where its file says nothing", "O país do jogo original de quem este pega as regras de transferência, elenco e disciplina que o arquivo não diz", Nation).null("The file says it all", "O arquivo diz tudo"),
    f("identity", "Identity", "Identidade", "Which nation of the database this is", "Qual país da base é este", Group(IDENTITY)).always(),
    f("roles", "Main competitions", "Competições principais", "What the game takes as the top league and the cups", "O que o jogo toma como a primeira divisão e as copas", Group(ROLES_OF_NATION)),
    f("competitions", "Competitions", "Competições", "The competitions set up with the nation, in this order", "As competições montadas com o país, nesta ordem", List(&Group(&[
        f("id", "Competition", "Competição", "The file of the competition", "O arquivo da competição", Comp).always(),
        f("extra_division", "Only with the extra division", "Só com a divisão extra", "Set up only when the nation is chosen with its extra division", "Montada só quando o país é escolhido com a divisão extra", Bool),
    ]))),
    f("lower_divisions_name", "Choice of the lower divisions", "Opção das divisões a mais", "The name of the choice beside the nation, on the screen of the leagues, that also loads the competitions marked \"only with the extra division\"",
        "O nome da opção ao lado do país, na escolha das ligas, que carrega também as competições marcadas \"só com a divisão extra\"", TEXT_IN_TWO),
    f("menu", "Menu of competitions", "Menu de competições", "How the menus of the game list the competitions of the nation; what is not in it comes after it", "Como os menus do jogo listam as competições do país; o que não está nele vem depois", List(&MENU_ROW)),
    f("competition_count", "Number of competitions", "Número de competições", "How many competitions the original sets up", "Quantas competições o original monta", Group(COUNT)),
    f("clubs", "Clubs", "Clubes", "The clubs of a new nation; all the nation's when there is no list", "Os clubes de um país novo; todos os do país quando não há lista", List(&CLUB_OR_NAME)),
    f("b_teams", "Second teams", "Segundos times", "Which club is the second team of which, and what it may not do", "Que clube é o segundo time de qual, e o que ele não pode fazer", Group(B_TEAMS)),
    f("clubs_abroad", "Clubs in another nation's leagues", "Clubes na liga de outro país", "Clubs that play the leagues of one nation and are of another in the rest", "Clubes que jogam as ligas de um país e são de outro no resto", List(&Group(&[
        f("clubs", "Clubs", "Clubes", "Which clubs", "Quais clubes", List(&CLUB_OR_NAME)).always(),
        f("league_of", "Leagues of", "Ligas de", "The nation whose leagues they play", "O país cujas ligas eles jogam", Nation),
        f("cups_of", "Cups of", "Copas de", "The nation whose cups they play; without it, the one of their league", "O país cujas copas eles jogam; sem ele, o da liga", ONE_NATION),
        f("continental_places_of", "Continental places of", "Vagas continentais de", "The nation whose places in the continental cups they take; without it, the one of their league", "O país cujas vagas nas copas continentais eles ocupam; sem ele, o da liga", ONE_NATION),
    ]))),
    f("club_swaps", "Clubs that change divisions", "Clubes que trocam de divisão", "Two clubs, each in the place of the other when a career begins", "Dois clubes, cada um no lugar do outro quando uma carreira começa", List(&Group(&[
        f("clubs", "Clubs", "Clubes", "The two clubs", "Os dois clubes", List(&CLUB_OR_NAME)).always(),
        f("state", "In the state leagues", "Nos estaduais", "The places in the state leagues, and not in the national divisions", "Os lugares nos campeonatos estaduais, e não nas divisões nacionais", Bool),
    ]))),
    f("season", "Season", "Temporada", "When the season starts and ends", "Quando a temporada começa e termina", Group(SEASON)),
    f("transfers", "Transfers", "Transferências", "Windows, loans and signing limits", "Janelas, empréstimos e limites de contratação", Group(TRANSFERS)),
    f("squad", "Squad", "Elenco", "Foreigners, the bench and who may play", "Estrangeiros, o banco e quem pode jogar", Group(SQUAD)),
    f("discipline", "Discipline", "Disciplina", "The disciplinary bodies: cards and bans", "Os órgãos disciplinares: cartões e suspensões", List(&Group(DISCIPLINE))),
    f("awards", "Individual awards", "Prêmios individuais", "The awards of the players and of the managers, in the place of the game's list for the nation; a new nation has the ones written here", "Os prêmios dos jogadores e dos técnicos, no lugar da lista do jogo para o país; um país novo tem os escritos aqui", List(&Group(AWARD))),
    f("banned_dates", "Days without matches", "Dias sem jogos", "No match is played on these days", "Nenhum jogo é marcado nestes dias", List(&OneOf(&[DAY_OFF, PERIOD]))),
    f("national_team_dates", "National-team dates", "Datas de seleções", "The days the national teams play; without it, those of the continent", "Os dias em que as seleções jogam; sem isto, os do continente", List(&OneOf(&[DAY_OFF, PERIOD]))),
    f("calendar_roles", "Calendar of the nation", "Calendário do país", "Weekends, Christmas, registration and reserves", "Fins de semana, Natal, inscrição e reservas", Group(CALENDAR_ROLES)),
    f("key_row", "Row of the original", "Linha do original", "The nation's row in the original's table", "A linha do país na tabela do original", Fixed),
    f("variants", "Changes by year", "Mudanças por ano", "Blocks that replace the file's from a year on", "Blocos que substituem os do arquivo a partir de um ano", List(&Patch(VARIANT))),
    f("presets", "Ready-made options", "Opções prontas", "Named sets of values that can be applied", "Conjuntos de valores com nome que podem ser aplicados", List(&Group(PRESET))),
    f("exe", "Link to the original", "Ligação com o original", "Addresses of the original program; changed only by the generators", "Endereços do programa original; só os geradores mudam", Fixed),
    f("extra", "Kept as it came", "Guardado como veio", "Values without a field in the format yet", "Valores ainda sem campo no formato", Fixed),
    f("notes", "Notes", "Notas", "Notes of whoever made the file", "Notas de quem fez o arquivo", Fixed),
    f("about", "About it", "Sobre ele", "What a person who chooses the country's files reads: from when its rules are, what is not as in reality", "O que lê quem escolhe os arquivos do país: de quando são as regras, o que não é como na realidade", Group(ABOUT)),
    // the presets for the competitions of a nation write these
    f("rules", "Rules of its competitions", "Regras das competições", "Rules a ready-made option gives to the competitions of the nation", "Regras que uma opção pronta dá às competições do país", Group(super::competition::RULES)),
];

/// Second teams: each rule is on unless it is turned off.
static B_TEAMS: &[Field] = &[
    f("pairs", "Pairs", "Pares", "The first team and its second one; or the pairs the game knows, of Germany, Portugal and Spain", "O time principal e o segundo dele; ou os pares que o jogo conhece, da Alemanha, da Espanha e de Portugal",
        OneOf(&[Choice(&[("database", "The ones the game knows", "Os que o jogo conhece")]), List(&Tuple(&[
            f("first", "First team", "Time principal", "The club, or only its name in the database", "O clube, ou só o nome dele na base", CLUB_OR_NAME).always(),
            f("second", "Second team", "Segundo time", "The club, or only its name in the database", "O clube, ou só o nome dele na base", CLUB_OR_NAME).always(),
        ]))])).always(),
    f("never_above", "Never above", "Nunca acima", "It never plays in the division of its first team, nor above it: another club goes up in its place", "Nunca joga na divisão do time principal, nem acima dela: outro clube sobe no lugar", Choice(&[("first_team", "Its first team", "Do time principal")])).null("It may", "Pode"),
    f("falls_with_first_team", "Falls with it", "Cai junto", "When the first team comes down to its division it goes down too, and one of the relegated stays", "Quando o time principal cai para a divisão dele, ele cai também, e um dos rebaixados fica", Bool),
    f("in_cups", "In the cups", "Nas copas", "Whether it plays the cups of the country", "Se joga as copas do país", Bool),
    f("first_team_without_league_takes_the_place", "The first team takes its place", "O principal toma o lugar dele", "At the start of a career, a first team the database left out of the leagues plays in the place of its second one", "No começo da carreira, o time principal que a base deixou fora das ligas joga no lugar do segundo time", Bool),
];

/// Nations: each by its file or by its name in the database, or many by a group (`nations.rs`).
pub const NATIONS: Kind = List(&OneOf(&[Choice(crate::nations::MADE), Nation, NationName, Group(BY_NAME)]));

/// One of them.
pub(super) const ONE_NATION: Kind = OneOf(&[Nation, NationName, Group(BY_NAME)]);

const BY_NAME: &[Field] = &[
    f("db", "Nation in the database", "País na base", "The name the database gives it", "O nome que a base dá a ele", NationName).always(),
    f("aliases", "Other names", "Outros nomes", "Names in other databases, tried in this order", "Nomes em outras bases, procurados nesta ordem", List(&Text)),
];


/// A row of a menu (`menu.rs`): a competition, or a submenu with rows of its own; "-" is a line.
pub static MENU_ROW: Kind = OneOf(&[Choice(&[(crate::menu::LINE, "A line", "Uma linha")]), Comp, Group(&[
    f("comp", "Competition", "Competição", "The file of the competition", "O arquivo da competição", Comp),
    f("label", "Text in the menu", "Texto no menu", "In place of the short name of the competition", "No lugar do nome curto da competição", TEXT_IN_TWO),
    f("hidden", "Out of the menu", "Fora do menu", "The competition is played and does not show in the menus", "A competição é jogada e não aparece nos menus", Bool),
    f("menu", "Submenu", "Submenu", "The name of the submenu", "O nome do submenu", TEXT_IN_TWO),
    f("items", "Rows of the submenu", "Linhas do submenu", "What it lists, in this order", "O que ele lista, nesta ordem", List(&MENU_ROW)),
])]);

/// The menus between nations, by their names (`menu::BETWEEN`).
static BETWEEN: Kind = Choice(&[
    ("world_cup", "World Cup", "Copa do Mundo"), ("international", "International", "Internacional"), ("world_clubs", "Worldwide Club", "Clubes do mundo"),
    ("uefa", "Europe", "Europa"), ("conmebol", "South America", "América do Sul"), ("concacaf", "North America", "América do Norte"),
    ("afc", "Asia", "Ásia"), ("caf", "Africa", "África"), ("ofc", "Oceania", "Oceania"),
]);

/// A row of the menu that has all the others: a nation, a menu between nations, or a submenu of them.
static MAIN_ROW: Kind = OneOf(&[Choice(&[(crate::menu::LINE, "A line", "Uma linha")]), BETWEEN, Nation, Group(&[
    f("nation", "Nation", "País", "The file of the nation", "O arquivo do país", Nation),
    f("group", "Between nations", "Entre países", "The competitions between nations of a continent or of the world", "As competições entre países de um continente ou do mundo", BETWEEN),
    f("label", "Text in the menu", "Texto no menu", "In place of its own name", "No lugar do nome dele", TEXT_IN_TWO),
    f("hidden", "Out of the menu", "Fora do menu", "It does not show in the menu", "Não aparece no menu", Bool),
    f("menu", "Submenu", "Submenu", "The name of the submenu", "O nome do submenu", TEXT_IN_TWO),
    f("items", "Rows of the submenu", "Linhas do submenu", "What it lists, in this order", "O que ele lista, nesta ordem", List(&MAIN_ROW)),
])]);

/// Of the world's file.
pub static MENUS: Field = f("menus", "Menus of competitions", "Menus de competições", "The menu with all the nations, and those of the competitions between nations", "O menu com todos os países, e os das competições entre países", Group(&[
    f("main", "All of them", "O geral", "The nations and the continents, in this order and in these submenus", "Os países e os continentes, nesta ordem e nestes submenus", List(&MAIN_ROW)),
    f("world_cup", "World Cup", "Copa do Mundo", "The rows of this menu", "As linhas deste menu", List(&MENU_ROW)),
    f("international", "International", "Internacional", "The rows of this menu", "As linhas deste menu", List(&MENU_ROW)),
    f("world_clubs", "Worldwide Club", "Clubes do mundo", "The rows of this menu", "As linhas deste menu", List(&MENU_ROW)),
    f("uefa", "Europe", "Europa", "The rows of this menu", "As linhas deste menu", List(&MENU_ROW)),
    f("conmebol", "South America", "América do Sul", "The rows of this menu", "As linhas deste menu", List(&MENU_ROW)),
    f("concacaf", "North America", "América do Norte", "The rows of this menu", "As linhas deste menu", List(&MENU_ROW)),
    f("afc", "Asia", "Ásia", "The rows of this menu", "As linhas deste menu", List(&MENU_ROW)),
    f("caf", "Africa", "África", "The rows of this menu", "As linhas deste menu", List(&MENU_ROW)),
    f("ofc", "Oceania", "Oceania", "The rows of this menu", "As linhas deste menu", List(&MENU_ROW)),
]));

/// Of the world's file.
pub static LEAGUE_GROUPS: Field = f("league_groups", "Groups of leagues", "Grupos de ligas", "The buttons over the list of leagues of a new career, each for several of them at once", "Os botões acima da lista de ligas de uma carreira nova, cada um para várias de uma vez", List(&Group(&[
    f("label", "Text of the button", "Texto do botão", "Without it a continent has its name in the game", "Sem ele, um continente fica com o nome dele no jogo", TEXT_IN_TWO),
    f("continent", "Continent", "Continente", "All the leagues of it", "Todas as ligas dele", Choice(CONFEDERATIONS)),
    f("nations", "Nations", "Países", "The ones whose leagues it chooses", "Os que têm as ligas que ele escolhe", List(&Nation)),
])));

/// Of the world's file. ponytail: read-only in the forms, whose dotted paths would cut a name with a dot in it ("2. Division");
/// a form when a path can hold one.
pub static OTHER_NAMES: Field = f("names", "Other names of the database", "Outros nomes da base",
    "For each name the game or a file looks for, by kind (competitions, awards, nations, clubs), the one this database has, or several to be tried",
    "Para cada nome que o jogo ou um arquivo procura, por tipo (competições, prêmios, países, clubes), o que esta base tem, ou vários para tentar", Fixed);

pub static IDENTITY: &[Field] = &[
    f("db", "Nation in the database", "País na base", "The name the database gives it", "O nome que a base dá a ele", NationName),
    f("db_aliases", "Other names", "Outros nomes", "Names in other databases, tried in this order", "Nomes em outras bases, procurados nesta ordem", List(&Text)),
    f("continent", "Continent", "Continente", "Whose competitions its clubs enter", "Em que competições continentais os clubes entram", Choice(CONTINENTS)),
    f("key", "Original key", "Chave original", "The fixed key of the original program", "A chave fixa do programa original", Fixed),
    f("key_text", "Original name", "Nome original", "The name in the original program", "O nome no programa original", Fixed),
];

pub static ROLES_OF_NATION: &[Field] = &[
    f("top_league", "Top league", "Primeira divisão", "The league that gives the champion of the nation", "A liga que dá o campeão do país", Comp).null("None", "Nenhuma"),
    f("main_cup", "Main cup", "Copa principal", "The cup that gives a continental place", "A copa que dá vaga continental", Comp).null("None", "Nenhuma"),
    f("league_cup", "League cup", "Copa da liga", "The second cup of the nation", "A segunda copa do país", Comp).null("None", "Nenhuma"),
    f("super_cup", "Super cup", "Supercopa", "Played between the champions", "Jogada entre os campeões", Comp).null("None", "Nenhuma"),
];

static COUNT: &[Field] = &[
    f("mode", "Counted", "Contagem", "Fixed, or larger with the extra division", "Fixa, ou maior com a divisão extra", Choice(&[("fixed", "Always the same", "Sempre o mesmo"), ("extra_division", "Larger with the extra division", "Maior com a divisão extra")])),
    f("count", "Competitions", "Competições", "How many there are", "Quantas são", Int(0, 64)),
    f("without", "Without the extra division", "Sem a divisão extra", "How many there are", "Quantas são", Int(0, 64)),
    f("with", "With the extra division", "Com a divisão extra", "How many there are", "Quantas são", Int(0, 64)),
    f("guard", "Test of the original", "Teste do original", "How the original knows it", "Como o original sabe", Fixed),
];

// ------------------------------------------------------------------------------------------------ season and transfers

static YEAR: &[Field] = &[
    f("base", "Counted from", "Contado de", "The year the date belongs to", "O ano a que a data pertence", Choice(&[
        ("game", "The year of the game", "O ano do jogo"),
        ("start_date", "The year of the first day", "O ano do primeiro dia"),
        ("start_date_plus_4_weeks", "The year four weeks later", "O ano quatro semanas depois"),
        ("fixed", "A fixed year", "Um ano fixo"),
    ])),
    f("offset", "Years later", "Anos depois", "0 is the same year, 1 is the next", "0 é o mesmo ano, 1 é o seguinte", Int(-1, 2)),
    f("year", "Year", "Ano", "The fixed year", "O ano fixo", Int(0, 2100)),
];

pub static SEASON: &[Field] = &[
    f("start", "First day", "Primeiro dia", "The season starts on this day", "A temporada começa neste dia", Date),
    f("start_weekday", "Weekday of the first day", "Dia da semana do primeiro dia", "The date moves to the nearest such day", "A data vai para o dia desses mais próximo", Choice(WEEKDAYS)).null("The date as it is", "A data como está"),
    f("start_year", "Year of the first day", "Ano do primeiro dia", "The year the first day belongs to", "O ano a que o primeiro dia pertence", Group(YEAR)),
    f("end", "Last day", "Último dia", "The last match day of the season", "O último dia de jogos da temporada", Date),
    f("end_weekday", "Weekday of the last day", "Dia da semana do último dia", "The date moves to the nearest such day", "A data vai para o dia desses mais próximo", Choice(WEEKDAYS)).null("The date as it is", "A data como está"),
    f("end_year", "Year of the last day", "Ano do último dia", "The year the last day belongs to", "O ano a que o último dia pertence", Group(YEAR)),
    f("end_day", "Turnover day", "Dia da virada", "The season is closed and the next one is set up", "A temporada fecha e a seguinte é montada", Date),
    f("season_year", "Year of the season", "Ano da temporada", "The year that names the season", "O ano que dá nome à temporada", Group(YEAR)),
    f("calendar_year", "Inside one year", "Dentro de um ano", "The season starts and ends in the same year", "A temporada começa e termina no mesmo ano", Bool),
    f("year_step", "A new season each year", "Uma temporada por ano", "Whether the year of the season moves at the turnover", "Se o ano da temporada anda na virada", Fixed),
    f("start_moved_4_weeks", "Year four weeks later", "Ano quatro semanas depois", "The year of the season is that of four weeks after the first day", "O ano da temporada é o de quatro semanas depois do primeiro dia", Bool),
    f("unselected", "When the nation is not chosen", "Quando o país não é escolhido", "The dates used when the nation is not played in the career", "As datas usadas quando o país não é jogado na carreira", Group(&[
        f("start", "First day", "Primeiro dia", "The season starts on this day", "A temporada começa neste dia", Date),
        f("start_weekday", "Weekday of the first day", "Dia da semana do primeiro dia", "The date moves to the nearest such day", "A data vai para o dia desses mais próximo", Choice(WEEKDAYS)).null("The date as it is", "A data como está"),
        f("start_next_year", "Starts in the next year", "Começa no ano seguinte", "The first day is of the next year", "O primeiro dia é do ano seguinte", Bool),
        f("end", "Last day", "Último dia", "The last match day of the season", "O último dia de jogos da temporada", Date),
        f("end_weekday", "Weekday of the last day", "Dia da semana do último dia", "The date moves to the nearest such day", "A data vai para o dia desses mais próximo", Choice(WEEKDAYS)).null("The date as it is", "A data como está"),
        f("end_next_year", "Ends in the next year", "Termina no ano seguinte", "The last day is of the next year", "O último dia é do ano seguinte", Bool),
        f("end_day", "Turnover day", "Dia da virada", "The season is closed and the next one is set up", "A temporada fecha e a seguinte é montada", Date),
    ])),
];

static WINDOW: &[Field] = &[
    f("open", "Opens", "Abre", "The first day of the window", "O primeiro dia da janela", Date).always(),
    f("open_moves_to", "Moves to", "Vai para", "The opening moves to the next such weekday", "A abertura vai para o próximo dia da semana desses", Choice(WEEKDAYS)).null("The date as it is", "A data como está").always(),
    f("close", "Closes", "Fecha", "The last day of the window", "O último dia da janela", Date).always(),
    f("close_moves_to", "Moves to", "Vai para", "The closing moves to the next such weekday", "O fechamento vai para o próximo dia da semana desses", Choice(WEEKDAYS)).null("The date as it is", "A data como está").always(),
];

static LOANS: &[Field] = &[
    f("mode", "Loans", "Empréstimos", "When loans are allowed", "Quando empréstimos são permitidos", Choice(&[
        ("always", "At any time", "A qualquer momento"),
        ("window_only", "Only in the windows", "Só nas janelas"),
        ("england", "As in England", "Como na Inglaterra"),
        ("finland", "As in Finland", "Como na Finlândia"),
        ("ireland", "As in Ireland", "Como na Irlanda"),
        ("italy", "As in Italy", "Como na Itália"),
        ("scotland", "As in Scotland", "Como na Escócia"),
        ("spain", "As in Spain", "Como na Espanha"),
    ])),
    f("per_season", "Per season", "Por temporada", "The most loans a club may take in a season", "O máximo de empréstimos que um clube faz por temporada", Int(0, 99)),
    f("season_reset", "Counted from", "Contados desde", "The day the count goes back to zero", "O dia em que a conta volta a zero", Date),
    f("max_other_on_loan", "At the same time", "Ao mesmo tempo", "Other players on loan a club may have", "Outros emprestados que o clube pode ter", Int(0, 99)),
    f("same_division", "Same division", "Mesma divisão", "Loans between clubs of the same division", "Empréstimos entre clubes da mesma divisão", OneOf(&[Bool, Map(BY_COMPETITION, &Bool)])),
    f("same_division_after_league_matches", "Same division: matches", "Mesma divisão: jogos", "Not after this many league matches in the season", "Não depois deste número de jogos da liga na temporada", Int(0, 99)),
    f("serie_c_max_on_loan", "At most in Serie C", "No máximo na Serie C", "Players on loan a Serie C club may have", "Emprestados que um clube da Serie C pode ter", Int(0, 99)),
    f("window_only", "Only in the windows", "Só nas janelas", "No loans outside the windows", "Sem empréstimos fora das janelas", Bool),
    f("windows", "In the windows", "Nas janelas", "Which windows allow loans, from 1", "Quais janelas permitem empréstimos, a partir de 1", List(&Int(1, 12))),
    f("ai_days", "Clubs of the computer", "Clubes do computador", "The part of the year in which they take players on loan; day 0 is the 1st of January", "A parte do ano em que eles pegam jogadores emprestados; o dia 0 é 1º de janeiro", Tuple(&[
        f("from", "From the day", "Do dia", "Day of the year", "Dia do ano", Int(0, 365)),
        f("to", "To the day", "Até o dia", "Day of the year", "Dia do ano", Int(0, 365)),
    ])),
    f("ai_months", "Months for the computer", "Meses para o computador", "The first and the last month in which the computer's clubs lend", "O primeiro e o último mês em que os clubes do computador emprestam", Tuple(&[
        f("first", "From", "De", "Month", "Mês", Int(1, 12)),
        f("last", "To", "Até", "Month", "Mês", Int(1, 12)),
    ])),
    f("refusal", "Message of the refusal", "Mensagem da recusa", "The number of the message in the original", "O número da mensagem no original", Fixed),
];

static LOAN_ENDS: Kind = Choice(&[("any_time", "At any time", "A qualquer momento"), ("window_only", "Only in the windows", "Só nas janelas"), ("not_before_end", "Never before the end", "Nunca antes do fim")]);
static LOAN_PERIODS: Kind = Choice(&[
    ("season_end_month", "Always to the season's end", "Sempre até o fim da temporada"),
    ("next_month_to_season_end", "Any month up to the season's end", "Qualquer mês até o fim da temporada"),
    ("month_plus_3", "Three months or more", "Três meses ou mais"),
    ("month_plus_3_clamped", "Three months or more, within the season", "Três meses ou mais, dentro da temporada"),
    ("season_end", "Up to the season's end", "Até o fim da temporada"),
]);

pub static TRANSFERS: &[Field] = &[
    f("windows", "Transfer windows", "Janelas de transferência", "Players are signed only in these periods", "Só se contrata nestes períodos", List(&Group(WINDOW))),
    f("free_transfer", "Free at the end of the contract", "Livre no fim do contrato", "A player whose contract ended leaves for nothing", "O jogador com contrato vencido sai de graça", Bool),
    f("work_permit", "Work permit", "Visto de trabalho", "Whether a foreigner needs one", "Se o estrangeiro precisa de um", OneOf(&[Bool, Choice(&[("db_region_uk_and_ireland", "If the database has the nation in the UK and Ireland", "Se a base põe o país no Reino Unido e Irlanda")])])).null("Not needed", "Não precisa"),
    f("player_value", "Value of a player", "Valor de um jogador", "Of the usual value, how much the clubs of the nation put on one, in %; without it France, Portugal and South Korea have the game's own", "Do valor de sempre, quanto os clubes do país dão por um, em %; sem ele, França, Portugal e Coreia do Sul têm o do próprio jogo", Int(10, 500)),
    f("loans", "Loans", "Empréstimos", "Who may lend and how many", "Quem pode emprestar e quantos", Group(LOANS)),
    f("loan_end", "End of a loan", "Fim do empréstimo", "When the club may call the player back", "Quando o clube pode chamar o jogador de volta", OneOf(&[LOAN_ENDS, Group(&[
        f("mode", "Rule", "Regra", "When the loan may end", "Quando o empréstimo pode acabar", Choice(&[("not_between", "Not between two dates", "Não entre duas datas"), ("june_or_windows", "In June or in the windows", "Em junho ou nas janelas")])),
        f("from", "From", "De", "First day it may not end", "Primeiro dia em que não pode acabar", Date),
        f("to", "To", "Até", "Last day it may not end", "Último dia em que não pode acabar", Date),
        f("windows", "In the windows", "Nas janelas", "Which windows, from 1", "Quais janelas, a partir de 1", List(&Int(1, 12))),
    ])])),
    f("loan_period", "Length of a loan", "Duração do empréstimo", "The lengths offered for a loan", "As durações oferecidas num empréstimo", OneOf(&[LOAN_PERIODS, Group(&[
        f("mode", "Rule", "Regra", "How the length is set", "Como a duração é definida", Choice(&[("england", "As in England", "Como na Inglaterra"), ("scotland", "As in Scotland", "Como na Escócia")])),
        f("months", "Months", "Meses", "The longest loan, counted from the next month", "O empréstimo mais longo, contado do mês seguinte", Int(1, 36)),
        f("after", "After", "Depois de", "After this day the young players have another rule", "Depois deste dia os jovens têm outra regra", Date),
        f("then", "Then", "Então", "The rule of the young players after that day", "A regra dos jovens depois desse dia", LOAN_PERIODS),
        f("under_age", "Young: under", "Jovem: abaixo de", "A player under this age counts as young", "O jogador abaixo desta idade conta como jovem", Int(0, 100)),
        f("young", "Young players", "Jovens", "The length for the young ones", "A duração para os jovens", LOAN_PERIODS),
        f("others_months", "The others: months", "Os outros: meses", "The longest loan of the others, counted from the next month", "O empréstimo mais longo dos outros, contado do mês seguinte", Int(1, 36)),
    ])])),
    f("signing_limits", "Signing limits", "Limites de contratação", "What may not be done in the later windows; the game takes other numbers, or none", "O que não se pode fazer nas janelas seguintes; o jogo aceita outros números, ou nenhum", Group(&[
        f("window", "In the window", "Na janela", "The window the limit holds in, from 1", "A janela em que o limite vale, a partir de 1", Int(1, 3)),
        f("max_signings", "Signings at most", "Contratações no máximo", "Players a club may sign in it", "Jogadores que o clube pode contratar nela", Int(0, 99)),
        f("max_purchases", "Purchases at most", "Compras no máximo", "Players a club may buy in it", "Jogadores que o clube pode comprar nela", Int(0, 99)),
        f("max_free", "Free players at most", "Livres no máximo", "Free players a club may sign in it", "Jogadores livres que o clube pode contratar nela", Int(0, 99)),
        f("free_only", "Only free players", "Só jogadores livres", "Nobody is bought in it", "Ninguém é comprado nela", Bool),
        f("buyers", "Who may buy", "Quem pode comprar", "Only clubs of these leagues sign players in it", "Só clubes destas ligas contratam nela", List(&Comp)),
        f("from_same_nation", "From clubs of the nation", "De clubes do país", "The divisions a club may buy from", "As divisões de que um clube pode comprar", Choice(&[
            ("more_reputable_division", "Not from a weaker division", "Não de uma divisão mais fraca"),
            ("more_reputable_division_or_first", "From a stronger division, or from the first", "De uma divisão mais forte, ou da primeira"),
        ])),
        f("window_3", "In the third window", "Na terceira janela", "The rule of the third window", "A regra da terceira janela", Choice(&[("first_division_clubs_not_from_belgian_clubs", "Only the first division, and from abroad", "Só a 1ª divisão, e do exterior")])),
        f("non_eu_refused_to", "Foreigners refused to", "Estrangeiros recusados a", "Leagues whose clubs are refused players from outside the Union", "Ligas cujos clubes não recebem jogadores de fora da União", List(&OneOf(&[Choice(&[("no_division", "Clubs in no division", "Clubes sem divisão")]), Comp]))),
        f("refusal", "Message of the refusal", "Mensagem da recusa", "The number of the message in the original", "O número da mensagem no original", Fixed),
        f("purchase_refusal", "Message of the refused purchase", "Mensagem da compra recusada", "The number of the message in the original", "O número da mensagem no original", Fixed),
        f("free_refusal", "Message of the refused free player", "Mensagem do livre recusado", "The number of the message in the original", "O número da mensagem no original", Fixed),
        f("defect", "Defect of the original", "Defeito do original", "A defect kept as in the original", "Um defeito mantido como no original", Fixed),
    ])).null("None", "Nenhum"),
    f("rules_id", "Rules in the original", "Regras no original", "The nation's place in the original's table of rules", "O lugar do país na tabela de regras do original", Fixed),
    f("rules_class", "Rules of another nation", "Regras de outro país", "The nation whose rules are used", "O país cujas regras são usadas", Fixed),
];

// ------------------------------------------------------------------------------------------------ squad

/// A number of players: one for all, or one per competition (of a limit in the squad, the club's division).
const LIMIT: Kind = OneOf(&[Int(0, 100), Map(BY_COMPETITION, &LIMIT_OR_NONE)]);
const LIMIT_OR_NONE: Kind = OneOf(&[Int(0, 100), Null(("No limit", "Sem limite"))]);

/// The same of a competition, over its country's.
pub(super) static AGE_OF_COMPETITION: &[Field] = &[
    AGE_RULE[0],
    f("by", "Counted", "Contagem", "The age on the day of the match, or the one the player reaches in the year of the edition (\"born from 2006\")", "A idade no dia do jogo, ou a que o jogador faz no ano da edição (\"nascidos a partir de 2006\")",
        Choice(&[("day", "On the day of the match", "No dia do jogo"), ("year", "In the year of the edition", "No ano da edição")])),
    f("over", "Over the age", "Acima da idade", "How many may be named for a match; 0 is nobody", "Quantos podem ser relacionados num jogo; 0 é ninguém", Int(0, 20)),
];

static AGE_RULE: &[Field] = &[
    f("age", "Age", "Idade", "Players over this age are limited", "Jogadores acima desta idade são limitados", Int(15, 60)),
    f("over", "Over the age", "Acima da idade", "How many may play", "Quantos podem jogar", LIMIT),
    f("reserves", "In the reserves", "Nos reservas", "The limit in reserve matches", "O limite nos jogos dos reservas", Group(&[
        f("age", "Age", "Idade", "Players over this age are limited", "Jogadores acima desta idade são limitados", Int(15, 60)),
        f("over", "Over the age", "Acima da idade", "How many may play", "Quantos podem jogar", LIMIT),
        f("read_by_engine", "Used by the game", "Usado pelo jogo", "Whether the original reads it", "Se o original lê", Fixed),
    ])),
    f("reserves_of_premier_clubs", "Reserves of the top clubs", "Reservas dos clubes de cima", "The limit in the reserve matches of the top division", "O limite nos jogos de reservas da primeira divisão", Group(&[
        f("age", "Age", "Idade", "Players over this age are limited", "Jogadores acima desta idade são limitados", Int(15, 60)),
        f("over", "Over the age", "Acima da idade", "How many may play", "Quantos podem jogar", LIMIT),
        f("read_by_engine", "Used by the game", "Usado pelo jogo", "Whether the original reads it", "Se o original lê", Fixed),
    ])),
    f("read_by_engine", "Used by the game", "Usado pelo jogo", "Whether the original reads it", "Se o original lê", Fixed),
];

pub(super) const YEARS: Field = f("years", "Years at the club", "Anos no clube", "Counted from the day he joined it", "Contados do dia em que ele chegou", Int(1, 50)).null("Never", "Nunca");
pub(super) const EU_TOO: Field = f("eu_too", "Also the ones of the Union", "Também os da União", "In Europe the original leaves out who is of the European Union, and has no need of it to play", "Na Europa o original deixa de fora quem é da União Europeia, que não precisa disso para jogar", Bool);
pub(super) const COUNTRY_OF: Field = f("country_of", "Which nation", "Qual país", "The one of the club, or the one where its ground is (a Welsh club that plays in England)", "O do clube, ou aquele onde fica o estádio dele (o clube galês que joga na Inglaterra)", Choice(&[("club", "The club's", "O do clube"), ("stadium", "The ground's", "O do estádio")]));
pub(super) const BY_ORIGIN: Field = f("by_origin", "Other years by the origin", "Outros anos pela origem", "By the nationality he has: the first line that has it holds", "Pela nacionalidade que ele tem: vale a primeira linha que a tem", List(&Group(&[
    f("nations", "Nations", "Países", "Where he is from", "De onde ele é", NATIONS).always(),
    f("years", "Years at the club", "Anos no clube", "Counted from the day he joined it", "Contados do dia em que ele chegou", Int(1, 50)).null("Never", "Nunca").first("2").always(),
])));
static NATURALISATION: &[Field] = &[YEARS, EU_TOO, COUNTRY_OF, BY_ORIGIN];

pub static SQUAD: &[Field] = &[
    f("foreigners_squad", "Foreigners in the squad", "Estrangeiros no elenco", "The most foreigners a club may have, one number or one per division; 50 is as good as no limit", "O máximo de estrangeiros do clube, um número ou um por divisão; 50 vale como sem limite", LIMIT).null("No limit", "Sem limite"),
    f("non_eu_squad", "From outside the Union in the squad", "De fora da União no elenco", "The most players from outside the European Union a club may have, one number or one per division", "O máximo de jogadores de fora da União Europeia do clube, um número ou um por divisão", LIMIT).null("No limit", "Sem limite"),
    f("foreigners_named", "Foreigners in the match", "Estrangeiros no jogo", "The most foreigners among the eleven and the bench; one number, or one per competition", "O máximo de estrangeiros entre os onze e o banco; um número, ou um por competição", LIMIT).null("No limit", "Sem limite"),
    f("non_eu_named", "From outside the Union in the match", "De fora da União no jogo", "The most players from outside the Union among the eleven and the bench", "O máximo de jogadores de fora da União entre os onze e o banco", LIMIT).null("No limit", "Sem limite"),
    f("non_eu_squad_by_division", "Outside the Union, by division", "Fora da União, por divisão", "The limit in the squad for each division", "O limite no elenco para cada divisão", Map(BY_COMPETITION, &LIMIT_OR_NONE)).null("The same for all", "O mesmo para todas"),
    f("foreigners_signing", "Foreigners to sign", "Estrangeiros a contratar", "The most a club may have when it signs another", "O máximo que o clube pode ter ao contratar outro", LIMIT),
    f("foreigners_outside_top", "Foreigners below the top league", "Estrangeiros abaixo da primeira divisão", "The most a club of the lower divisions may have", "O máximo dos clubes das divisões de baixo", OneOf(&[LIMIT, Choice(&[("category_b_only", "Only in category B", "Só na categoria B")])])),
    f("reserve_foreigners_named", "Foreigners in a reserve match", "Estrangeiros no jogo dos reservas", "The most foreigners in a reserve match", "O máximo de estrangeiros num jogo dos reservas", Fixed),
    f("subs_named", "Substitutes on the bench", "Reservas no banco", "In every competition of the nation that has no number of its own", "Em todas as competições do país que não têm um número próprio", Int(0, 9)),
    f("subs_used", "Substitutions", "Substituições", "In every competition of the nation that has no number of its own", "Em todas as competições do país que não têm um número próprio", Int(0, 9)),
    f("subs_source", "Bench taken from", "Banco tirado de", "Where the original's numbers were read", "De onde foram lidos os números do original", Fixed),
    f("cup_tied", "Played for another club", "Jogou por outro clube", "Where a player who already played for another club may not play", "Onde não pode jogar quem já jogou por outro clube", Group(&[
        f("mode", "Holds in", "Vale em", "The competitions where he may not play", "As competições em que ele não pode jogar", Choice(&[
            ("none", "Nowhere", "Nenhuma"),
            ("listed", "The competitions listed", "As competições da lista"),
            ("listed_for_rounds", "The ones listed, for some rounds", "As da lista, por algumas fases"),
            ("every_competition", "Every competition", "Todas as competições"),
        ])),
        f("competitions", "Competitions", "Competições", "Where he may not play", "Onde ele não pode jogar", List(&OneOf(&[Comp, Group(COMP_REF)]))),
        f("rounds", "Rounds", "Fases", "For how many rounds", "Por quantas fases", Int(1, 32)),
        f("except", "Except", "Exceto", "Matches that do not count", "Jogos que não contam", List(&Choice(&[("friendly", "Friendlies", "Amistosos"), ("reserve", "Reserve matches", "Jogos dos reservas")]))),
        f("code", "Code in the original", "Código no original", "The number of the reason in the original", "O número do motivo no original", Fixed),
    ])),
    f("age_rule", "Limit by age", "Limite por idade", "How many players over an age may play", "Quantos jogadores acima de uma idade podem jogar", Group(AGE_RULE)).null("None", "Nenhum"),
    f("late_signing", "Signed after the window", "Contratado depois da janela", "Players signed late may not play", "Jogadores contratados tarde não podem jogar", Group(&[
        f("after_first_window_close", "After the first window", "Depois da primeira janela", "Counted from the day it closes", "Contado do dia em que ela fecha", Bool),
        f("arrived_days_under", "Arrived less than", "Chegou há menos de", "Days since he arrived", "Dias desde a chegada", Int(0, 365)),
        f("code", "Code in the original", "Código no original", "The number of the reason in the original", "O número do motivo no original", Fixed),
        f("arrived_code", "Code of the arrival", "Código da chegada", "The number of the reason in the original", "O número do motivo no original", Fixed),
    ])).null("They may play", "Podem jogar"),
    f("not_counted", "Outside the limits", "Fora dos limites", "Foreigners who do not count in one of the limits", "Estrangeiros que não contam num dos limites", Group(&[
        f("non_eu", "As if of the Union", "Como se da União", "From outside the European Union, but not counted among the players from outside it, by the first nationality or the second", "De fora da União Europeia, mas que não contam entre os de fora dela, pela primeira nacionalidade ou pela segunda", NATIONS),
    ])).null("Nobody", "Ninguém"),
    f("extra_slots", "Extra places for foreigners", "Vagas a mais para estrangeiros", "Places besides the limit of foreigners of the squad and of the match", "Vagas além do limite de estrangeiros do elenco e do jogo", List(&Group(&[
        f("nations", "Nations", "Países", "Who may take them, by the first nationality or the second", "Quem pode ocupá-las, pela primeira nacionalidade ou pela segunda", NATIONS).always(),
        f("count", "Places", "Vagas", "How many", "Quantas", Int(1, 11)).always(),
    ]))).null("None", "Nenhuma"),
    f("not_foreign", "Not foreign", "Não são estrangeiros", "Nations whose players count as from here, by the first nationality or the second", "Países cujos jogadores contam como daqui, pela primeira nacionalidade ou pela segunda", NATIONS).null("Nobody else", "Ninguém mais"),
    f("naturalisation", "Becoming a citizen", "Naturalização", "Who gets the nationality by the years at a club of the nation", "Quem ganha a nacionalidade pelos anos num clube do país", Group(NATURALISATION)).null("Never", "Nunca"),
    f("naturalisation_by_contract", "National by contract", "Nacional pelo contrato", "Who becomes a national when he signs again", "Quem vira nacional ao renovar", Fixed),
    f("clubs_sign_only", "Clubs that sign only some", "Clubes que só contratam alguns", "Clubs that sign only players of certain nations, by the first nationality or the second", "Clubes que só contratam jogadores de certos países, pela primeira nacionalidade ou pela segunda", List(&Group(&[
        f("clubs", "Clubs", "Clubes", "The clubs it holds for", "Os clubes em que vale", List(&CLUB_OR_NAME)).always(),
        f("nations", "Nations", "Países", "Where their players are from", "De onde são os jogadores deles", NATIONS).always(),
        f("applies_to", "Holds for", "Vale para", "Every player, or only the ones of the club's own nation: a foreigner is free then", "Todo jogador, ou só os do país do clube: o estrangeiro fica livre", Choice(&[("everyone", "Every player", "Todo jogador"), ("nationals", "Players of the club's nation", "Jogadores do país do clube")])),
    ]))).null("None", "Nenhum"),
    f("contract_type_5_plays", "Trialists may play", "Jogador em teste pode jogar", "Players on trial may play official matches", "Jogadores em teste podem jogar partidas oficiais", Bool),
    f("b_teams", "B teams", "Times B", "The clubs have B teams in the leagues", "Os clubes têm times B nas ligas", Fixed),
    f("b_team_joint_squad", "Squad with the B team", "Elenco com o time B", "The most players of the first team and the B team together", "O máximo de jogadores do time principal e do B juntos", Fixed),
    f("reserve_squads", "Reserve squads", "Times de reservas", "The clubs have a reserve squad", "Os clubes têm um time de reservas", Fixed),
    f("second_national_sides", "Second national team", "Segunda seleção", "The nation has a B team", "O país tem uma seleção B", Fixed),
];

// ------------------------------------------------------------------------------------------------ discipline and calendar

/// The day a ban starts: so many days after the match, or a day of the week or of the month.
const BAN_START: Kind = OneOf(&[
    Int(0, 365),
    Group(&[f("next", "The next", "O próximo dia", "The first such day of the week after the match", "O primeiro dia da semana desses depois do jogo", Choice(WEEKDAYS)).always()]),
    Group(&[f("from_today", "The next, counting the day of the match", "O próximo dia, contando o do jogo", "The first such day of the week; the match may be on it", "O primeiro dia da semana desses; o jogo pode ser nele", Choice(WEEKDAYS)).always()]),
    Group(&[f("day_of_month", "On the day of the month", "No dia do mês", "The next one, counting the day of the match", "O próximo, contando o dia do jogo", Int(1, 28)).always()]),
]);

/// A number of matches or of points: one for every card, or by the cards of the match, or by the offence.
macro_rules! by_card {
    ($most:literal) => {
        OneOf(&[
            Int(0, $most),
            Group(&[f("by_bookings", "By the yellow cards of the match", "Pelos amarelos do jogo", "Without any, with one, with two; the last number holds for more", "Sem nenhum, com um, com dois; o último número vale para mais", List(&Int(0, $most))).first("[1, 1, 1]").always()]),
            Group(&[f("by_offence", "By the offence", "Pela falta", "Each number holds from its offence up to the next one of the list", "Cada número vale da sua falta até a seguinte da lista", List(&Group(&[
                f("from", "From", "A partir de", "The lightest offence it holds for", "A falta mais leve em que vale", Code(OFFENCES)).always(),
                f("value", "Number", "Número", "The matches, or the points", "Os jogos, ou os pontos", Int(0, $most)).first("1").always(),
            ]))).first(r#"[{"from": -1, "value": 1}]"#).always()]),
        ])
    };
}

const SEASON_YEAR: Field = f("year", "Year", "Ano", "Counted from the year in which the season starts", "Contado do ano em que a temporada começa", Code(SEASON_YEARS)).always();
/// The last day of a ban of the table.
const LAST_DAY: Kind = OneOf(&[
    Group(&[f("date", "Day", "Dia", "Day and month", "Dia e mês", Date).always(), SEASON_YEAR]),
    Group(&[
        f("nth", "Which one", "Qual", "1 is the first of the month", "1 é o primeiro do mês", Int(1, 4)).always(),
        f("weekday", "Day of the week", "Dia da semana", "The day of the week", "O dia da semana", Choice(WEEKDAYS)).always(),
        f("month", "Month", "Mês", "1 to 12", "De 1 a 12", Int(1, 12)).always(),
        SEASON_YEAR,
    ]),
]);

const OFF_THE_COUNT: Kind = OneOf(&[Int(1, 1000), Choice(&[("all", "All of them", "Todos")])]);
const TAKE_OFF: Field = f("take_off", "Taken off the count", "Tirados da conta", "How many cards, or points, the ban takes off", "Quantos cartões, ou pontos, a suspensão tira", OFF_THE_COUNT);
const MATCHES_OUT: Field = f("matches", "Matches out", "Jogos fora", "How many matches the ban lasts", "Quantos jogos dura a suspensão", Int(0, 40)).first("1").always();

pub(super) const BANS: Field = f("bans", "Table of bans", "Tabela de suspensões", "How many cards, or points, bring each ban, from the lowest up", "Quantos cartões, ou pontos, trazem cada suspensão, da menor para a maior", List(&Group(&[
    f("at", "With", "Com", "The cards, or points, that bring it: more than in the line before", "Os cartões, ou pontos, que a trazem: mais que os da linha anterior", Int(1, 1000)).first("5").always(),
    MATCHES_OUT,
    TAKE_OFF,
    f("before", "Only before", "Só antes de", "On this day it no longer comes", "Neste dia ela já não vem", LAST_DAY),
    f("until", "Only until", "Só até", "On this day it still comes", "Neste dia ela ainda vem", LAST_DAY),
    f("amount", "Number in the news", "Número na notícia", "The cards or points the news says, when not the ones of the rule", "Os cartões ou pontos que a notícia diz, quando não os da regra", Int(0, 1000)),
]))).always();
pub(super) const THEN: Field = f("then", "And then", "E depois", "The bans past the last line of the table", "As suspensões depois da última linha da tabela", Group(&[
    f("from", "From", "A partir de", "The cards, or points, that bring the first one: more than in the table", "Os cartões, ou pontos, que trazem a primeira: mais que os da tabela", Int(1, 1000)).first("5").always(),
    f("every", "And at every", "E a cada", "How many more bring the next one", "Quantos mais trazem a seguinte", Int(1, 1000)).first("5").always(),
    MATCHES_OUT,
    f("more", "More each time", "A mais por vez", "Matches added to each one after the first", "Jogos somados a cada uma depois da primeira", Int(0, 40)),
    TAKE_OFF,
])).null("None", "Nenhuma");
const WHEN: Field = f("when", "A match brings", "Um jogo traz", "Which bans of the table come when the count goes up", "Que suspensões da tabela vêm quando a conta sobe", Choice(&[
    ("crossed", "Every ban it reaches", "Toda suspensão que alcança"),
    ("exact", "The ban of the exact number", "A suspensão do número exato"),
    ("highest_crossed", "The highest ban it reaches", "A maior suspensão que alcança"),
    ("highest_held", "The highest ban, at every card", "A maior suspensão, a cada cartão"),
    ("while_held", "The highest ban, until the count is below it", "A maior suspensão, até a conta ficar abaixo"),
])).always();
const AMOUNT: Field = f("amount", "Number in the news", "Número na notícia", "The cards or points the news of the ban says", "Os cartões ou pontos que a notícia da suspensão diz", Choice(&[
    ("since_last", "Since the ban before", "Desde a suspensão anterior"),
    ("at_ban", "The ones of the table", "Os da tabela"),
    ("after_match", "The ones he has after the match", "Os que ele tem depois do jogo"),
])).always();
const REASON: Field = f("reason_of_both", "Red card and ban at once", "Vermelho e suspensão juntos", "The reason the news gives when a match brings both", "O motivo que a notícia dá quando um jogo traz os dois", Choice(&[("count", "The count", "A conta"), ("red", "The red card", "O vermelho")])).always();
const STARTS: Field = f("starts", "The ban starts", "A suspensão começa", "After so many days (0 is the day of the match), or on a certain day", "Depois de tantos dias (0 é o dia do jogo), ou num dia certo", BAN_START).always();

macro_rules! red {
    ($($more:expr)?) => {
        f("red", "Red card", "Vermelho", "What a red card brings, besides the count", "O que um vermelho traz, além da conta", Group(&[
            f("matches", "Matches out at once", "Jogos fora na hora", "One number, or by the cards of the match, or by the offence", "Um número, ou pelos cartões do jogo, ou pela falta", by_card!(40)).first("1").always(),
            f("starts", "The ban starts", "A suspensão começa", "When not as the other bans", "Quando não como as outras suspensões", BAN_START),
            f("offence_ban", "Ban for the offence", "Suspensão pela falta", "One more ban, whose length comes from the offence and from the weight of the longer bans", "Mais uma suspensão, cuja duração sai da falta e do peso das suspensões maiores", Group(&[
                f("starts", "It starts", "Ela começa", "After so many days (0 is the day of the match), or on a certain day", "Depois de tantos dias (0 é o dia do jogo), ou num dia certo", BAN_START).always(),
                f("from_offence", "From the offence", "A partir da falta", "Only for this one or a worse one", "Só para esta ou uma pior", Code(OFFENCES)),
                f("from_red", "From the red card", "A partir do vermelho", "Only from this one of the season on: 1 is the first", "Só a partir deste da temporada: 1 é o primeiro", Int(1, 250)),
            ])).null("None", "Nenhuma"),
            f("per_earlier_red", "More for each one before", "A mais por anterior", "Matches added for each red card he already had", "Jogos somados por vermelho que ele já tinha", Int(0, 40)),
            f("more_from_red", "More from one on", "A mais a partir de um", "Matches added from one of the red cards of the season on", "Jogos somados a partir de um dos vermelhos da temporada", Group(&[
                f("red", "Red card", "Vermelho", "Which one of the season: 1 is the first", "Qual da temporada: 1 é o primeiro", Int(1, 250)).always(),
                f("matches", "Matches added", "Jogos somados", "At this red card and at each one after it", "Neste vermelho e em cada um depois", Int(0, 40)).first("1").always(),
            ])),
            f("straight_in_both", "In league and cup", "Na liga e na copa", "The ban of a straight red card holds in both", "A suspensão do vermelho direto vale nas duas", Bool),
            f("league_points", "Points in the league", "Pontos na liga", "The points it puts on the league's count, for a cup whose league counts points", "Os pontos que põe na conta da liga, para uma copa cuja liga conta pontos", by_card!(200)),
            $($more)?
        ])).always()
    };
}

macro_rules! warning {
    ($($more:expr)?) => {
        Group(&[
            f("matches", "Matches it says", "Jogos que ele diz", "When not the ones of the ban", "Quando não os da suspensão", Int(1, 40)),
            f("up_to", "Only up to", "Só até", "No warning over this count", "Sem aviso acima desta conta", Int(0, 1000)),
        f("by_table", "By the totals alone", "Só pelos totais", "Goes by the totals of the table, without their last days", "Olha só os totais da tabela, sem os prazos deles", Bool),
            f("from", "At the count", "Na conta de", "In place of the calculation; it goes with the next one", "No lugar do cálculo; vai junto com o próximo", Int(0, 1000)),
            f("every", "And at every", "E a cada", "How many more warn again; it goes with the one before", "Quantos mais avisam de novo; vai junto com o anterior", Int(1, 1000)),
            f("silent", "Days without it", "Dias sem ele", "Every year, under a count", "Todo ano, abaixo de uma conta", Group(&[
                f("under", "Under the count", "Abaixo da conta", "From this count on it comes", "Desta conta em diante ele vem", Int(1, 1000)).always(),
                f("from", "From", "De", "First day", "Primeiro dia", Date).always(),
                f("to", "To", "Até", "Last day", "Último dia", Date).always(),
            ])),
            $($more)?
        ])
    };
}
const WARNING: Field = f("warning", "Warning before a ban", "Aviso antes de uma suspensão", "The news that one more card bans him", "A notícia de que mais um cartão o suspende", warning!(f("in", "In one competition", "Numa competição", "Another warning in it", "Outro aviso nela", Map(BY_DIVISION, &warning!())))).null("Worked out from the rule", "Calculado pela regra");

const fn new_season(words: &'static [Word]) -> Field {
    f("new_season", "New season", "Temporada nova", "What it does with the counts", "O que ela faz com as contas", Choice(words)).always()
}

const CLEAR: Word = ("clear", "All back to zero", "Tudo volta a zero");

static BY_YELLOWS: &[Field] = &[
    f("counted", "Yellow cards counted", "Amarelos contados", "How many of a match", "Quantos de um jogo", Choice(&[("one_per_match", "One per match", "Um por jogo"), ("all", "All of them", "Todos"), ("single", "Only when it is just one", "Só quando é um só")])).always(),
    f("counted_with_red", "Also with a red card", "Também com vermelho", "The yellow cards of a match in which he was sent off count too", "Os amarelos do jogo em que ele foi expulso também contam", Bool).always(),
    WHEN,
    STARTS,
    new_season(&[CLEAR, ("keep", "The count goes on", "A conta continua")]),
    AMOUNT,
    REASON,
    f("wraps_from", "The table starts over", "A tabela recomeça", "From this count on, the line is what is left of the count divided by the number of lines (a defect of the original, in England)", "Desta conta em diante, a linha é o resto da conta dividida pelo número de linhas (um defeito do original, na Inglaterra)", Int(1, 250)),
    BANS,
    THEN,
    f("clean_matches", "Clean matches", "Jogos limpos", "So many matches in a row without a card take some off the count", "Tantos jogos seguidos sem cartão tiram alguns da conta", Group(&[
        f("matches", "Matches in a row", "Jogos seguidos", "Without a card", "Sem cartão", Int(1, 5)).first("5").always(),
        f("take_off", "Taken off the count", "Tirados da conta", "At this match and at each one after it", "Neste jogo e em cada um depois", Int(1, 250)).always(),
    ])),
    red!(),
    WARNING,
];

static BY_POINTS: &[Field] = &[
    f("booking_points", "Points of a yellow card", "Pontos do amarelo", "One number, or by the cards of the match, or by the offence", "Um número, ou pelos cartões do jogo, ou pela falta", by_card!(200)).first("1").always(),
    WHEN,
    STARTS,
    new_season(&[CLEAR, ("clear_points", "Only the points back to zero", "Só os pontos voltam a zero"), ("roll_bans", "The points back to zero, the bans go to the past", "Os pontos voltam a zero, as suspensões vão para o passado")]),
    AMOUNT,
    REASON,
    f("grows_with_seasons", "Longer for past bans", "Maior pelas passadas", "One more match for each ban by points of this season and of so many before it; it goes with a new season that keeps the bans", "Mais um jogo por suspensão por pontos desta temporada e de tantas anteriores; vai junto com a temporada nova que guarda as suspensões", Int(0, 2)),
    BANS,
    THEN,
    red!(f("points", "Points of a red card", "Pontos do vermelho", "What it puts on the count", "O que ele põe na conta", by_card!(200))),
    WARNING,
];

static BY_MATCHES: &[Field] = &[
    f("window", "Last matches", "Últimos jogos", "How many of his matches count, this one too", "Quantos jogos dele contam, este também", Int(1, 10)).first("10").always(),
    f("booked", "With a card in", "Com cartão em", "In how many of them a yellow card brings the ban", "Em quantos deles o amarelo traz a suspensão", Int(1, 10)).first("3").always(),
    f("matches", "Matches out", "Jogos fora", "How many matches the ban lasts", "Quantos jogos dura a suspensão", Int(1, 40)).always(),
    STARTS,
    new_season(&[CLEAR]),
    red!(),
    WARNING,
];

/// The numbers of each system of `CARD_SYSTEMS`: the game takes no member of another one.
static CARD_NUMBERS: Kind = OneOf(&[Group(BY_YELLOWS), Group(BY_POINTS), Group(BY_MATCHES)]);

pub static DISCIPLINE: &[Field] = &[
    f("id", "Holds for", "Vale para", "The competitions it judges", "As competições que julga", OneOf(&[Choice(NATION_BODIES), Choice(CONFEDERATIONS)])).always(),
    f("mode", "System", "Sistema", "How the cards become bans", "Como os cartões viram suspensões", Choice(CARD_SYSTEMS)).always(),
    f("params", "Cards", "Cartões", "The numbers of the system", "Os números do sistema", CARD_NUMBERS).always(),
    f("name", "Name in the original", "Nome no original", "The body in the original program", "O órgão no programa original", Fixed),
    f("rule_set", "Body in the original", "Órgão no original", "The number a competition points to; a body the hub adds has none", "O número para o qual uma competição aponta; um órgão que a central acrescenta não tem", Code(BODIES)),
    f("rules", "Related bodies", "Órgãos relacionados", "Whose bans hold in the league, the cup and the continent", "De quem são as suspensões na liga, na copa e no continente", Group(&[
        f("league", "League", "Liga", "The body of the league", "O órgão da liga", Code(BODIES)),
        f("cup", "Cup", "Copa", "The body of the cup", "O órgão da copa", Code(BODIES)),
        f("continental", "Continent", "Continente", "The body of the continental competitions", "O órgão das competições continentais", Code(BODIES)),
    ])),
    f("slot", "Place", "Lugar", "Which of the nation's two bodies it is", "Qual dos dois órgãos do país é", Choice(&[("league", "League", "Liga"), ("cup", "Cup", "Copa"), ("continental", "Continent", "Continente"), ("world", "World", "Mundo")])),
    f("scale", "Weight of the longer bans", "Peso das suspensões maiores", "The higher it is, the longer the ban that a red card adds by its offence", "Quanto maior, mais longa a suspensão que um vermelho soma pela falta", Int(0, 20)).first("10").always(),
    f("exe", "Link to the original", "Ligação com o original", "Addresses of the original program", "Endereços do programa original", Fixed),
];

const FIRST_AND_LAST: Kind = Tuple(&[
    f("first", "From", "De", "1 to 12", "De 1 a 12", Int(1, 12)).first("8").always(),
    f("last", "To", "Até", "1 to 12", "De 1 a 12", Int(1, 12)).first("5").always(),
]);

/// An award (`awards.rs`: what each kind goes by).
static AWARD: &[Field] = &[
    f("award", "Award", "Prêmio", "Its name in the database", "O nome dele na base", OneOf(&[Text, Group(&[
        f("db", "Name in the database", "Nome na base", "The name the database gives it", "O nome que a base dá a ele", Text).always(),
        f("aliases", "Other names", "Outros nomes", "Names in other databases, tried in this order", "Nomes em outras bases, procurados nesta ordem", List(&Text)),
    ])])).always(),
    f("kind", "Given to", "Dado a", "Who wins it, and how often", "Quem ganha, e de quanto em quanto tempo", Choice(&[
        ("team_of_week", "The team of the week", "A seleção da semana"),
        ("team_of_year", "The team of the year", "A seleção do ano"),
        ("player_of_year", "The player of the year", "O jogador do ano"),
        ("manager_of_year", "The manager of the year", "O técnico do ano"),
        ("player_of_month", "The player of the month", "O jogador do mês"),
        ("manager_of_month", "The manager of the month", "O técnico do mês"),
    ])).always(),
    f("competition", "Competition", "Competição", "Whose matches count; without it a player's award is of the whole nation", "De quem são os jogos que contam; sem ela, o prêmio de um jogador é do país inteiro", Comp),
    f("national", "Of the nation all the same", "Do país assim mesmo", "The award is shown as the nation's, and only its matches are of the competition", "O prêmio aparece como do país, e só os jogos dele são da competição", Bool),
    f("reputation", "Reputation", "Reputação", "What the winner gains: the second takes three quarters of it and the third half", "O que o vencedor ganha: o segundo leva três quartos disso e o terceiro a metade", Tuple(&[
        f("nation", "In the nation", "No país", "From 0 to 10,000", "De 0 a 10.000", Int(0, 10_000)).always(),
        f("world", "In the world", "No mundo", "From 0 to 10,000", "De 0 a 10.000", Int(0, 10_000)).always(),
    ])),
    f("day", "Day", "Dia", "The day it is given, for an award of the year: after the last match that counts, and until the day the season turns over", "O dia em que sai, para um prêmio do ano: depois do último jogo que conta, e até o dia da virada da temporada", Date),
    f("months", "Months", "Meses", "The first and the last one that have a winner, for an award of the month", "O primeiro e o último que têm vencedor, para um prêmio do mês", FIRST_AND_LAST),
    f("by", "By", "Por", "What makes a player the best of the year", "O que faz de um jogador o melhor do ano", Choice(&[
        ("rating", "Average rating", "Nota média"),
        ("goals", "Goals", "Gols"),
        ("assists", "Assists", "Assistências"),
        ("man_of_match", "Times the man of the match", "Vezes que foi o melhor em campo"),
        ("personality", "Goals, assists, name and character", "Gols, assistências, nome e caráter"),
    ])),
    f("position", "Position", "Posição", "Only the ones who play in it", "Só os que jogam nela", Choice(&[
        ("goalkeeper", "Goalkeeper", "Goleiro"), ("defender", "Defender", "Defensor"), ("midfielder", "Midfielder", "Meio-campista"), ("attacker", "Attacker", "Atacante"),
    ])),
    f("age", "Up to the age", "Até a idade", "Only the ones who are not older", "Só os que não são mais velhos", Int(15, 40)),
    f("players", "Among", "Entre", "Which players may win it", "Que jogadores podem ganhar", Choice(&[
        ("at_home", "The ones at clubs of the nation", "Os que estão em clubes do país"),
        ("nationals", "The ones of the nation, wherever they play", "Os do país, joguem onde jogarem"),
        ("nationals_at_home", "The ones of the nation at clubs of it", "Os do país em clubes dele"),
        ("nationals_or_at_home", "The ones of the nation and the ones at clubs of it", "Os do país e os que estão em clubes dele"),
        ("foreigners", "The ones of other nations at clubs of it", "Os de outros países em clubes dele"),
    ])),
    f("matches", "Matches", "Jogos", "Which ones count in an award of the whole nation", "Quais contam num prêmio do país inteiro", Choice(&[
        ("season", "The season's", "Os da temporada"), ("calendar_year", "The ones since the first of January", "Os desde 1º de janeiro"),
    ])),
    f("formation", "Formation", "Formação", "How the eleven of a team are laid out", "Como os onze de uma seleção se arrumam", Choice(&[
        ("4-4-2", "4-4-2", "4-4-2"), ("4-3-3", "4-3-3", "4-3-3"), ("5-3-2", "5-3-2 with a sweeper", "5-3-2 com líbero"), ("4-4-2_diamond", "4-4-2 in a diamond", "4-4-2 em losango"),
    ])),
];

static CALENDAR_ROLES: &[Field] = &[
    f("weekend_slots", "Afternoon days", "Dias de jogo à tarde", "A match that changes its day is played in the afternoon on these, in the evening on the others", "O jogo que muda de dia é à tarde nestes, à noite nos outros", List(&Code(&[(5, "Saturday", "Sábado"), (6, "Sunday", "Domingo"), (4, "Friday", "Sexta"), (0, "Monday", "Segunda"), (1, "Tuesday", "Terça"), (2, "Wednesday", "Quarta"), (3, "Thursday", "Quinta")]))),
    f("no_sunday", "No matches on Sunday", "Sem jogos no domingo", "Matches move away from Sunday", "Os jogos saem do domingo", Bool),
    f("christmas_allowed", "Matches at Christmas", "Jogos no Natal", "Matches may be played on the 25th of December", "Pode haver jogos em 25 de dezembro", Bool),
    f("registration_deadline_days", "Squad numbers", "Numeração do elenco", "Days before the first round on which the leagues with fixed numbers close them", "Dias antes da 1ª rodada em que as ligas de numeração fixa a fecham", Int(0, 365)),
    f("reserve_fixtures", "Reserve matches", "Jogos de reservas", "The reserve squads play the same fixtures as the first teams", "Os reservas jogam os mesmos confrontos dos times principais", Bool),
    f("reserve_young_players", "Young players in the reserves", "Jovens nos reservas", "Without them there is no reserve match", "Sem eles não há jogo de reservas", Group(&[
        f("competitions", "Competitions", "Competições", "The leagues it holds in", "As ligas em que vale", OneOf(&[Choice(&[("all", "All", "Todas")]), List(&Comp)])),
        f("min_under_22", "Under 22, at least", "Abaixo de 22, pelo menos", "How many young players", "Quantos jovens", Int(0, 50)),
    ])),
    f("partner_calendar", "Calendar shared with", "Calendário junto com", "Another nation whose competitions its clubs play: its matches count when dates clash", "Outro país em cujas competições os clubes jogam: os jogos de lá contam no choque de datas", Nation),
    f("friendlies_at_neutral_venue", "Friendlies on neutral ground", "Amistosos em campo neutro", "The clubs do not play their friendlies at home", "Os clubes não jogam amistosos em casa", Bool),
    f("callups_ignored", "Plays without those called up", "Joga sem os convocados", "A match is not put off when three players of a club are with the national teams", "O jogo não é adiado quando três jogadores do clube estão nas seleções", Bool),
    f("all_stars_break", "Break for the all-stars", "Pausa para o jogo das estrelas", "The match that stops the league", "O jogo que para a liga", Comp),
];
