//! The members of the world's file that are rules of no nation alone (FORMATO §8.7 and §8.8).

use super::nation::{BY_ORIGIN, COUNTRY_OF, EU_TOO, NATIONS, ONE_NATION, YEARS};
use super::words::WEEKDAYS;
use super::Kind::*;
use super::{f, Field, Kind};

/// The currencies of the game, by the letters of each, in its order (`cash_set_currency`). The escudo is counted by the thousand.
pub const CURRENCIES: [&str; 26] = ["GBP", "ARS", "AUD", "BEF", "BRL", "HRK", "DKK", "EUR", "FIM", "FRF", "DEM", "NLG", "GRD", "IEP", "ITL", "JPY", "NOK", "PLN", "PTE", "RUB", "ESP", "SEK", "CHF", "TRL",
    "USD", "KRW"];

/// The limits of the numbers with a fraction: the multiplier of the prizes and a rate.
pub const MULTIPLIER: std::ops::RangeInclusive<f64> = 0.01..=100.0;
pub const RATE: std::ops::RangeInclusive<f64> = 0.0001..=10_000_000.0;

/// The confederations with dates of their own for the friendlies of national teams.
pub const CONFEDERATIONS: [&str; 6] = ["uefa", "conmebol", "concacaf", "afc", "caf", "ofc"];

/// The points a match of national teams is worth.
const WEIGHT: Kind = Int(0, 1000);
const WEIGHTS: Kind = Tuple(&[
    f("before", "Before the quarter-finals", "Antes das quartas", "Up to the round before the quarter-finals", "Até a fase antes das quartas de final", WEIGHT),
    f("late", "From them on", "Das quartas em diante", "From the quarter-finals on", "Das quartas de final em diante", WEIGHT),
]);

pub static WORLD: &[Field] = &[
    f("nation_groups", "Groups of nations", "Grupos de países", "The groups the rules of the other files may cite by their names", "Os grupos que as regras dos outros arquivos podem citar pelo nome", Map(("Group", "Grupo"), &NATIONS)),
    f("naturalisation", "Becoming a citizen", "Naturalização", "The rule of the nations whose own file does not say it", "A regra dos países cujo arquivo não a diz", Group(&[YEARS, EU_TOO, COUNTRY_OF, BY_ORIGIN,
        f("nations", "Nations with another rule", "Países com outra regra", "The first line that has the nation holds; its own file comes before", "Vale a primeira linha que tem o país; o arquivo dele vem antes", List(&Group(&[
            f("of", "Nations", "Países", "The nations it holds for", "Os países em que vale", NATIONS).always(), YEARS.always(), EU_TOO, COUNTRY_OF, BY_ORIGIN,
        ]))),
    ])).null("Never", "Nunca"),
    f("suspended_nations", "Suspended nations", "Países suspensos", "Nations out of the competitions between nations", "Países fora das competições entre países", List(&Group(&[
        f("nation", "Nation", "País", "The one that is out", "O que está fora", ONE_NATION).always(),
        f("from", "From the year", "A partir do ano", "The first season it is out of, by the year it starts in", "A primeira temporada de que está fora, pelo ano em que ela começa", Int(1990, 2100)).null("Always", "Sempre"),
        f("until", "Until the year", "Até o ano", "The last season it is out of", "A última temporada de que está fora", Int(1990, 2100)).null("For good", "Sem fim"),
        f("clubs", "The clubs", "Os clubes", "Its clubs enter no continental cup", "Os clubes dele não entram em copa continental", Bool),
        f("national_team", "The national team", "A seleção", "Its national team enters no tournament of national teams", "A seleção dele não entra em torneio de seleções", Bool),
    ]))),
    f("registration", "Registration of players", "Inscrição de jogadores", "The lists of players of the European cups and of the finals of national teams", "As listas de jogadores das copas europeias e das fases finais de seleções", Group(&[
        f("european", "European cups", "Copas europeias", "The Champions League, the UEFA Cup and the Intertoto Cup", "A Champions, a Copa da UEFA e a Intertoto", Group(&[
            f("limit", "Registered players", "Inscritos", "How many a club may register", "Quantos o clube pode inscrever", Int(18, 40)),
            f("free_up_to_age", "Free up to the age", "Livres até a idade", "Who is not older plays without being on the list", "Quem não passou dela joga sem estar na lista", Int(15, 40)),
            f("january_signings", "Without a list in the Champions League", "Sem lista na Champions", "Every player of the club plays in it, the ones who came in January too", "Todo jogador do clube joga nela, também quem chegou em janeiro", Bool),
            f("code", "How the original does it", "Como o original faz", "What the code of the game does and no file changes", "O que o código do jogo faz e nenhum arquivo muda", Fixed),
        ])),
        f("national_squad_finals", "Squad of the finals", "Convocados para a fase final", "How many players a national team takes to the finals of a tournament", "Quantos jogadores a seleção leva à fase final de um torneio", Int(22, 26)),
    ])),
    f("money", "Money", "Dinheiro", "Exchange rates and the size of the prizes", "Câmbio e tamanho dos prêmios", Group(&[
        f("prize_multiplier", "Prizes times", "Prêmios vezes", "Every prize of a competition times this number", "Todo prêmio de competição vezes este número", Fixed), // numbers with a fraction: `validate.rs`
        f("rates_per_pound", "One pound is", "Uma libra vale", "How much of each currency a pound is worth, by its letters; the game keeps its money in pounds", "Quanto de cada moeda vale uma libra, pela sigla; o jogo guarda o dinheiro em libras", Map(("Currency", "Moeda"), &Fixed)),
    ])),
    f("national_ranking", "Ranking of the national teams", "Ranking das seleções", "How the points of the FIFA ranking are counted", "Como se contam os pontos do ranking da FIFA", Group(&[
        f("mode", "How", "Como", "The way of the game, or FIFA's since 2018", "O jeito do jogo, ou o da FIFA desde 2018", Choice(&[("original", "The game's own", "O do próprio jogo"), ("elo_600", "By the result against the expected one", "Pelo resultado contra o esperado")])).always(),
        f("importance", "Weight of a match", "Peso do jogo", "How many points a match is worth at the most; of two numbers, the second is from the quarter-finals on", "Quantos pontos um jogo vale no máximo; de dois números, o segundo vale das quartas de final em diante", Group(&[
            f("friendly", "Friendly", "Amistoso", "A friendly", "Um amistoso", WEIGHT),
            f("nations_league", "Other competitions", "Outras competições", "The Nations League, and any other competition of national teams", "A Liga das Nações, e qualquer outra competição de seleções", WEIGHTS),
            f("qualifiers", "Qualifiers", "Eliminatórias", "The qualifiers of the World Cup and of the continents", "As eliminatórias da Copa e dos continentes", WEIGHT),
            f("continental", "Continental finals", "Torneio continental", "The finals of a continent, and the Confederations Cup", "A fase final de um continente, e a Copa das Confederações", WEIGHTS),
            f("world_cup", "World Cup", "Copa do Mundo", "The finals of the World Cup", "A fase final da Copa", WEIGHTS),
        ])),
    ])),
    f("national_team_dates", "Dates of the friendlies", "Datas dos amistosos", "The days the national teams of each confederation play friendlies on; the days of the qualifiers stay", "Os dias em que as seleções de cada confederação jogam amistosos; os das eliminatórias não mudam", Map(("Confederation", "Confederação"), &List(&Group(&[
        f("date", "Date", "Data", "Day and month", "Dia e mês", Date).always(),
        f("weekday", "Weekday", "Dia da semana", "The date moves to the nearest such day", "A data vai para o dia desses mais próximo", Choice(WEEKDAYS)).null("The date as it is", "A data como está"),
        f("year", "Year of the cycle", "Ano do ciclo", "0 is the year of the World Cup; without it, every year", "0 é o ano da Copa; sem ele, todo ano", Int(0, 3)).null("Every year", "Todo ano"),
    ])))),
];
