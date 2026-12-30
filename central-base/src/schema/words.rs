//! The closed sets of the format, with the name of each word and number, and the shared club record.

use super::Kind::*;
use super::{f, Code, Field, Kind, Text2, Word};

pub static WEEKDAYS: &[Word] = &[
    ("mon", "Monday", "Segunda"),
    ("tue", "Tuesday", "Terça"),
    ("wed", "Wednesday", "Quarta"),
    ("thu", "Thursday", "Quinta"),
    ("fri", "Friday", "Sexta"),
    ("sat", "Saturday", "Sábado"),
    ("sun", "Sunday", "Domingo"),
];

pub static SLOTS: &[Word] = &[("morning", "Morning", "Manhã"), ("afternoon", "Afternoon", "Tarde"), ("evening", "Evening", "Noite")];

/// The years counted from a World Cup's.
pub static CYCLE_YEARS: &[Code] = &[
    (0, "The World Cup's year", "Ano de Copa do Mundo"),
    (1, "One year after the World Cup", "Um ano depois da Copa do Mundo"),
    (2, "Two years after the World Cup", "Dois anos depois da Copa do Mundo"),
    (3, "Three years after the World Cup", "Três anos depois da Copa do Mundo"),
];
/// The year of a date, counted from the competition's.
pub static ROUND_YEARS: &[Code] = &[(0, "First year", "1º ano"), (1, "Second year", "2º ano"), (2, "Third year", "3º ano"), (-1, "Year before", "Ano anterior")];

/// The same of the last day of a ban, counted from the season's.
pub static SEASON_YEARS: &[Code] = &[ROUND_YEARS[0], ROUND_YEARS[1], ROUND_YEARS[2]];

/// When a change by year holds. The year answers the first four; the others only the game's code knows.
pub static CONDITIONS: &[Word] = &[
    ("world_cup_year", "World Cup years", "Anos de Copa do Mundo"),
    ("euro_year", "European Championship years", "Anos de Eurocopa"),
    ("even_year", "Even years", "Anos pares"),
    ("odd_year", "Odd years", "Anos ímpares"),
    ("nation_at_finals", "Years the national team is in the finals", "Anos em que a seleção está na fase final"),
    ("format_2", "Second format of the edition", "Segundo formato da edição"),
    ("one_exempt", "One exempt team", "Um time isento"),
    ("two_or_more_exempt", "Two or more exempt teams", "Dois ou mais times isentos"),
    ("group_format_1", "First format of the groups", "Primeiro formato dos grupos"),
    ("group_format_2", "Second format of the groups", "Segundo formato dos grupos"),
];

pub static CONFEDERATIONS: &[Word] = &[
    ("fifa", "FIFA (world)", "FIFA (mundo)"),
    ("uefa", "UEFA (Europe)", "UEFA (Europa)"),
    ("conmebol", "CONMEBOL (South America)", "CONMEBOL (América do Sul)"),
    ("concacaf", "CONCACAF (North America)", "CONCACAF (América do Norte)"),
    ("caf", "CAF (Africa)", "CAF (África)"),
    ("afc", "AFC (Asia)", "AFC (Ásia)"),
    ("ofc", "OFC (Oceania)", "OFC (Oceania)"),
];

pub static CONTINENTS: &[Word] = &[
    ("europe", "Europe", "Europa"),
    ("south_america", "South America", "América do Sul"),
    ("north_america", "North America", "América do Norte"),
    ("africa", "Africa", "África"),
    ("asia", "Asia", "Ásia"),
    ("oceania", "Oceania", "Oceania"),
];

pub static TYPES: &[Word] = &[
    ("league", "League", "Liga"),
    ("cup", "Cup", "Copa"),
    ("super_cup", "Super cup", "Supercopa"),
    ("group_cup", "Cup with groups", "Copa com grupos"),
    ("continental", "Continental clubs", "Continental de clubes"),
    ("international", "National teams", "Seleções"),
    ("friendly_cup", "Friendly cup", "Copa amistosa"),
    ("friendly_league", "Friendly league", "Liga amistosa"),
    ("all_star", "All-star match", "Jogo das estrelas"),
];

pub static ROLES: &[Word] = &[
    ("nation.top_league", "Top league of the nation", "Primeira divisão do país"),
    ("nation.main_cup", "Main cup of the nation", "Copa principal do país"),
    ("nation.league_cup", "League cup of the nation", "Copa da liga do país"),
    ("nation.super_cup", "Super cup of the nation", "Supercopa do país"),
    ("nation.state_league", "State league", "Campeonato estadual"),
    ("nation.extra_division", "Extra division", "Divisão extra"),
    ("nation.counts_as_league", "Counts as a division of the league", "Conta como divisão da liga"),
    ("continent.main_cup", "Main cup of the continent", "Copa principal do continente"),
    ("champions_league", "Champions League", "Liga dos Campeões"),
    ("european_registration", "Needs the European squad list", "Pede a inscrição europeia"),
    ("european_place", "Gives a European place", "Dá vaga europeia"),
    ("intertoto", "Intertoto Cup", "Copa Intertoto"),
    ("libertadores", "Copa Libertadores", "Copa Libertadores"),
    ("mercosur", "Copa Mercosur", "Copa Mercosul"),
    ("club_world_cup", "World title for clubs", "Título mundial de clubes"),
    ("world.club_championship", "FIFA Club World Championship", "Mundial de Clubes da FIFA"),
    ("world.world_cup", "World Cup", "Copa do Mundo"),
    ("world_cup_family", "World Cup and its qualifiers", "Copa do Mundo e eliminatórias"),
    ("world_cup_qualifying_label", "Shown as World Cup qualifying", "Aparece como eliminatórias da Copa"),
    ("international_finals", "Finals of a national-team tournament", "Fase final de um torneio de seleções"),
    ("international_tournament", "National-team tournament", "Torneio de seleções"),
    ("host_country_comps", "Has a host country", "Tem país-sede"),
    ("fifa_weight", "Weighs on the FIFA ranking", "Pesa no ranking da FIFA"),
    ("no_team_order_draw", "Groups without a drawn order", "Grupos sem ordem sorteada"),
    ("friendly.mini_cup", "Friendly cup of the clubs", "Copa amistosa dos clubes"),
    ("friendly.mini_league", "Friendly league of the clubs", "Liga amistosa dos clubes"),
    ("european_competitions", "Any European competition", "Qualquer competição europeia"),
];

pub static TIEBREAKS: &[Word] = &[
    ("goal_difference", "Goal difference", "Saldo de gols"),
    ("goals_for", "Goals scored", "Gols marcados"),
    ("wins", "Wins", "Vitórias"),
    ("head_to_head", "Head to head", "Confronto direto"),
    ("away_goals", "Away goals", "Gols fora de casa"),
    ("stored_order", "Order already stored", "Ordem já guardada"),
    ("goals_against", "Fewest goals conceded", "Menos gols sofridos"),
    ("away_wins", "Away wins", "Vitórias fora de casa"),
    ("away_goal_difference", "Goal difference away from home", "Saldo de gols fora de casa"),
    ("away_goals_against", "Fewest goals conceded away from home", "Menos gols sofridos fora de casa"),
    ("home_goal_difference", "Goal difference at home", "Saldo de gols em casa"),
    ("home_goals", "Goals scored at home", "Gols marcados em casa"),
    ("head_to_head_away_goals", "Head to head: away goals", "Confronto direto: gols fora de casa"),
    ("opponents_points", "Points of the opponents it met", "Pontos dos adversários que enfrentou"),
    ("opponents_goal_difference", "Goal difference of the opponents it met", "Saldo dos adversários que enfrentou"),
    ("opponents_goals", "Goals of the opponents it met", "Gols dos adversários que enfrentou"),
    ("rounding", "Points before the halving: who got half a point comes after", "Pontos antes da metade: quem ganhou meio ponto fica atrás"),
    ("place_before", "Place in the table before", "Posição na tabela anterior"),
    ("fewest_cards", "Fewest cards", "Menos cartões"),
    ("ranking", "Better placed in the ranking", "Melhor no ranking"),
    ("fewest_reds", "Fewest red cards", "Menos cartões vermelhos"),
    ("fewest_yellows", "Fewest yellow cards", "Menos cartões amarelos"),
    ("lots", "Drawing of lots", "Sorteio"),
    ("gols_contra", "Fewest goals conceded", "Menos gols sofridos"),
    ("fair_play", "Fair play", "Disciplina"),
    ("fair_play_vermelhos_amarelos", "Fair play: red cards, then yellow", "Disciplina: vermelhos, depois amarelos"),
    ("fair_play_amarelos", "Fair play: yellow cards", "Disciplina: amarelos"),
    ("sorteio", "Draw", "Sorteio"),
];

pub static MATCH_CATEGORIES: &[Code] = &[
    (2, "League", "Liga"),
    (4, "Cup: early rounds and groups", "Copa: primeiras fases e grupos"),
    (6, "Cup: last rounds, super cup", "Copa: fases finais, supercopa"),
    (5, "League play-off", "Play-off da liga"),
    (7, "Continental: early rounds", "Continental: primeiras fases"),
    (8, "Continental: last rounds", "Continental: fases finais"),
    (10, "National teams", "Seleções"),
    (23, "Group of a champions cup", "Grupo de copa dos campeões"),
    (1, "Friendly", "Amistoso"),
    (9, "National-team friendly", "Amistoso de seleções"),
];

pub static CLUB_TYPES: &[Code] = &[(1, "Clubs of one nation", "Clubes de um país"), (2, "Clubs of several nations", "Clubes de vários países"), (4, "National teams", "Seleções")];

pub static PRIZE_MODES: &[Code] = &[(2, "No prize by position", "Sem prêmio por posição"), (1, "By final position", "Pela posição final")];

pub static LEAGUE_FLAGS: &[Code] = &[
    (0x01, "The first is the champion", "O 1º é o campeão"),
    (0x02, "The top places are promoted", "Os de cima sobem"),
    (0x04, "The top places go to the title play-off", "Os de cima vão ao play-off do título"),
    (0x08, "The top places qualify", "Os de cima se classificam"),
    (0x20, "Middle places marked", "Meio da tabela marcado"),
    (0x40, "Home and away order: A", "Ordem de mando: A"),
    (0x80, "Home and away order: B", "Ordem de mando: B"),
    (0x100, "Fixed places in the fixture list", "Lugares fixos na lista de jogos"),
];

pub static MATCH_RULES: &[Code] = &[
    (0x02, "Extra time", "Prorrogação"),
    (0x01, "Penalties", "Pênaltis"),
    (0x20, "35-yard shoot-out", "Disputa corrida (35 jardas)"),
    (0x80, "Golden goal", "Gol de ouro"),
    (0x40, "Other rule (0x40)", "Outra regra (0x40)"),
];

pub static DRAW_RULES: &[Code] = &[
    (0x01, "Lower division at home", "Divisão de baixo em casa"),
    (0x04, "Clubs of one nation kept apart", "Clubes do mesmo país separados"),
    (0x08, "Greater class in the draw at home", "Classe maior do sorteio em casa"),
    (0x10, "Smaller class in the draw at home: the better placed, by the seeds", "Classe menor do sorteio em casa: o mais bem colocado, pelas cabeças de chave"),
    (0x02, "Other rule (0x2)", "Outra regra (0x2)"),
];

/// The rules of a tie, in the single match and in the two legs.
pub static TIE_RULES: &[Code] = &[
    (0x02, "Extra time", "Prorrogação"),
    (0x01, "Penalties", "Pênaltis"),
    (0x04, "Away goals do not count", "Gol fora não vale"),
    (0x4000, "Away goals count in extra time", "Gol fora vale na prorrogação"),
    (0x80, "Golden goal", "Gol de ouro"),
    (0x20, "35-yard shoot-out", "Disputa corrida (35 jardas)"),
    (0x10, "Best of three matches", "Melhor de três jogos"),
    (0x2000, "Series by points: 3 a win, 1 a draw", "Série por pontos: 3 por vitória, 1 por empate"),
    (0x200, "Fixed bracket, no draw", "Chave fixa, sem sorteio"),
    (0x400, "Seeded draw", "Sorteio com cabeças de chave"),
    (0x100, "Match days fixed for each tie", "Dia fixo para cada jogo"),
    // the smaller class in the draw: in a play-off, the place in the table
    (0x800, "The better placed goes through in a draw", "No empate passa o mais bem colocado"),
    (0x1000, "The away side goes through in a draw", "No empate passa o visitante"),
];

/// What a match moved for television is worth (`process_match_income`), or what it is.
pub static BROADCASTS: &[Code] = &[
    (0, "Small: pays 25,000", "Pequena: paga 25.000"),
    (1, "Medium: pays 75,000", "Média: paga 75.000"),
    (2, "Large: pays 125,000", "Grande: paga 125.000"),
    (3, "National teams", "Seleções"),
    (4, "Last round", "Última rodada"),
];

/// The same for a match of the fixed days, whose list of eight a number of its own closes.
pub static DAY_BROADCASTS: &[Code] = &[BROADCASTS[0], BROADCASTS[1], BROADCASTS[2], BROADCASTS[3], (-1, "None: the list ends here", "Nenhuma: a lista acaba aqui")];

/// Where a match is played (the venue rule of a round).
pub static VENUES: &[Code] = &[
    (0, "Home club's ground", "Estádio do mandante"),
    (4, "National stadium", "Estádio nacional"),
    (8, "Neutral ground, or the national stadium", "Campo neutro ou o estádio nacional"),
    (0x20, "Neutral ground (a national team plays in its country)", "Campo neutro (a seleção joga no país dela)"),
    (40, "Neutral ground of the nation", "Campo neutro do país"),
    (42, "Neutral ground that is not a club's", "Campo neutro que não é de clube"),
    (0x10, "Ground of the competition", "Estádio da competição"),
    (1, "Set by the match days", "Dado pelos dias de jogo"),
    (2, "Other rule (0x2)", "Outra regra (0x2)"),
    (0x40, "Host city 1", "Sede 1"),
    (0x80, "Host city 2", "Sede 2"),
    (0x100, "Host city 3", "Sede 3"),
    (0x200, "Host city 4", "Sede 4"),
    (0x400, "Host city 5", "Sede 5"),
    (0x800, "Host city 6", "Sede 6"),
    (0x1000, "Host city 7", "Sede 7"),
    (0x2000, "Host city 8", "Sede 8"),
    (0x4000, "Host city 9, or any neutral ground", "Sede 9, ou qualquer campo neutro"),
    (0x8000, "Monaco", "Mônaco"),
];

/// The same in words; the largest are of the nation of the competition, without its national stadium.
pub static GROUNDS: Kind = Choice(&[
    ("home", "Home club's ground", "Estádio do mandante"),
    ("host", "Ground of the group's host, its first club", "Estádio da sede do grupo, o primeiro clube dele"),
    ("national_stadium", "National stadium", "Estádio nacional"),
    ("neutral", "Neutral ground", "Campo neutro"),
    ("neutral_50k", "Neutral ground of 50,000 places", "Campo neutro de 50 mil lugares"),
    ("largest", "Largest ground but the national one", "Maior estádio do país fora o nacional"),
    ("largest_2", "2nd largest ground", "2º maior estádio"),
    ("largest_3", "3rd largest ground", "3º maior estádio"),
    ("largest_4", "4th largest ground", "4º maior estádio"),
    ("largest_5", "5th largest ground", "5º maior estádio"),
    ("largest_6", "6th largest ground", "6º maior estádio"),
    ("largest_7", "7th largest ground", "7º maior estádio"),
    ("largest_8", "8th largest ground", "8º maior estádio"),
    ("largest_9", "9th largest ground", "9º maior estádio"),
    ("none", "Set by the match days", "Dado pelos dias de jogo"),
]);

/// The names of the knockout rounds (0x4b4850).
pub static ROUND_NAMES: &[Code] = &[
    (0, "No name", "Sem nome"),
    (10, "First round", "1ª fase"),
    (20, "Second round", "2ª fase"),
    (30, "Third round", "3ª fase"),
    (40, "Fourth round", "4ª fase"),
    (50, "Fifth round", "5ª fase"),
    (60, "Sixth round", "6ª fase"),
    (70, "Seventh round", "7ª fase"),
    (80, "Eighth round", "8ª fase"),
    (90, "Ninth round", "9ª fase"),
    (100, "Tenth round", "10ª fase"),
    (110, "Eleventh round", "11ª fase"),
    (120, "Quarter-final", "Quartas de final"),
    (130, "Semi-final", "Semifinal"),
    (140, "Third place", "Disputa do 3º lugar"),
    (150, "Final", "Final"),
    (160, "Play-off", "Play-off"),
    (170, "Play-off final", "Final do play-off"),
    (180, "Play-off semi-final", "Semifinal do play-off"),
    (190, "Relegation play-off", "Play-off de permanência"),
    (200, "First preliminary round", "1ª fase preliminar"),
    (210, "Second preliminary round", "2ª fase preliminar"),
    (220, "Qualifying round", "Fase classificatória"),
    (230, "Preliminary round", "Fase preliminar"),
    (240, "Promotion final", "Final do acesso"),
    (250, "First qualifying phase", "1ª fase classificatória"),
    (260, "Second qualifying phase", "2ª fase classificatória"),
    (270, "Third qualifying phase", "3ª fase classificatória"),
    (280, "Play-off 1", "Play-off 1"),
    (290, "Play-off 2", "Play-off 2"),
    (300, "North play-off", "Play-off do norte"),
    (310, "Third place (second name)", "3º lugar (segundo nome)"),
    (320, "Elimination final", "Final eliminatória"),
    (330, "Minor semi-final", "Semifinal menor"),
    (340, "Major semi-final", "Semifinal maior"),
    (350, "Preliminary final", "Final preliminar"),
    (360, "Grand final", "Grande final"),
    (370, "Interzone play-off", "Play-off entre zonas"),
];

/// The names of the stages and groups (0x4b4850): the ones the files use and their neighbours.
pub static STAGE_NAMES: &[Code] = &[
    (0, "No name", "Sem nome"),
    (20, "Second round", "2ª fase"),
    (150, "Final", "Final"),
    (160, "Play-off", "Play-off"),
    (280, "Play-off 1", "Play-off 1"),
    (290, "Play-off 2", "Play-off 2"),
    (1000, "Group 1", "Grupo 1"),
    (1001, "Group 2", "Grupo 2"),
    (1002, "Group 3", "Grupo 3"),
    (1003, "Group 4", "Grupo 4"),
    (1004, "Group 5", "Grupo 5"),
    (1005, "Group 6", "Grupo 6"),
    (1006, "Group 7", "Grupo 7"),
    (1007, "Group 8", "Grupo 8"),
    (1008, "Group 9", "Grupo 9"),
    (1009, "Group 10", "Grupo 10"),
    (1010, "Group 11", "Grupo 11"),
    (1011, "Group 12", "Grupo 12"),
    (1012, "Group 13", "Grupo 13"),
    (1013, "Group 14", "Grupo 14"),
    (1014, "Group 15", "Grupo 15"),
    (1015, "Group 16", "Grupo 16"),
    (1016, "Group 17", "Grupo 17"),
    (1017, "Group 18", "Grupo 18"),
    (1018, "Group 19", "Grupo 19"),
    (1019, "Group 20", "Grupo 20"),
    (1020, "Second placed teams", "Segundos colocados"),
    (1021, "First round, group 1", "1ª fase, grupo 1"),
    (1022, "First round, group 2", "1ª fase, grupo 2"),
    (1031, "Second round, group 1", "2ª fase, grupo 1"),
    (1032, "Second round, group 2", "2ª fase, grupo 2"),
    (1036, "Semi-final, group 1", "Semifinal, grupo 1"),
    (1037, "Semi-final, group 2", "Semifinal, grupo 2"),
    (1043, "Eastern Conference", "Conferência Leste"),
    (1044, "Western Conference", "Conferência Oeste"),
    (1045, "Eastern Conference play-off", "Play-off da Conferência Leste"),
    (1046, "Western Conference play-off", "Play-off da Conferência Oeste"),
    (1047, "MLS Cup", "Copa da MLS"),
    (1048, "Play-off group 1", "Grupo 1 do play-off"),
    (1049, "Play-off group 2", "Grupo 2 do play-off"),
    (1050, "Autumn season", "Temporada de outono"),
    (1051, "Spring season", "Temporada de primavera"),
    (1052, "Group stage", "Fase de grupos"),
    (1053, "Northern section", "Seção norte"),
    (1054, "Southern section", "Seção sul"),
    (1055, "Group A", "Grupo A"),
    (1056, "Group B", "Grupo B"),
    (1057, "Group C", "Grupo C"),
    (1058, "Group D", "Grupo D"),
    (1059, "Group E", "Grupo E"),
    (1060, "Group F", "Grupo F"),
    (1061, "Group G", "Grupo G"),
    (1062, "Group H", "Grupo H"),
    (1063, "Group I", "Grupo I"),
    (1064, "Group J", "Grupo J"),
    (1065, "Group K", "Grupo K"),
    (1066, "Group L", "Grupo L"),
    (1067, "Group M", "Grupo M"),
    (1068, "Group N", "Grupo N"),
    (1069, "Group O", "Grupo O"),
    (1070, "Group P", "Grupo P"),
    (1074, "First stage", "1ª etapa"),
    (1075, "Second stage", "2ª etapa"),
    (1076, "Opening stage", "Apertura"),
    (1077, "Closing stage", "Clausura"),
    (1080, "Promotion", "Acesso"),
    (1081, "First period", "1º período"),
    (1082, "Second period", "2º período"),
    (1083, "Third period", "3º período"),
    (1084, "Fourth period", "4º período"),
    (1085, "Phase 1, group A", "1ª etapa, grupo A"),
    (1086, "Phase 1, group B", "1ª etapa, grupo B"),
    (1087, "Phase 1, group C", "1ª etapa, grupo C"),
    (1088, "Phase 1, group D", "1ª etapa, grupo D"),
    (1089, "Phase 1, group E", "1ª etapa, grupo E"),
    (1090, "Phase 1, group F", "1ª etapa, grupo F"),
    (1091, "Phase 1, group G", "1ª etapa, grupo G"),
    (1092, "Phase 1, group H", "1ª etapa, grupo H"),
    (1093, "Phase 2, group A", "2ª etapa, grupo A"),
    (1094, "Phase 2, group B", "2ª etapa, grupo B"),
    (1095, "Phase 2, group C", "2ª etapa, grupo C"),
    (1096, "Phase 2, group D", "2ª etapa, grupo D"),
    (1097, "Phase 1, group stage", "1ª etapa, fase de grupos"),
    (1098, "Phase 2, group stage", "2ª etapa, fase de grupos"),
    (1099, "Championship group", "Grupo do título"),
    (1100, "Relegation group", "Grupo do rebaixamento"),
    (1101, "Promotion group A", "Grupo A do acesso"),
    (1102, "Promotion group B", "Grupo B do acesso"),
    (1103, "Promotion group C", "Grupo C do acesso"),
    (1104, "Promotion group D", "Grupo D do acesso"),
    (1105, "Promotion group stage", "Grupos do acesso"),
    (1106, "Relegation play-off", "Play-off do rebaixamento"),
    (1107, "North", "Norte"),
    (1108, "Northeast", "Nordeste"),
    (1109, "West and Southwest", "Oeste e Sudoeste"),
    (1110, "South", "Sul"),
    (1111, "Central", "Centro"),
    (1112, "Promotion play-off", "Play-off do acesso"),
    (1113, "First promotion", "1º acesso"),
    (1114, "Second promotion", "2º acesso"),
    (1115, "Third promotion", "3º acesso"),
    (1116, "Fourth promotion", "4º acesso"),
    (1131, "Championship", "Campeonato"),
    (1132, "North", "Norte"),
    (1133, "East Svealand", "Svealand Leste"),
    (1134, "West Svealand", "Svealand Oeste"),
    (1135, "East Gotaland", "Gotaland Leste"),
    (1136, "West Gotaland", "Gotaland Oeste"),
    (1137, "South Gotaland", "Gotaland Sul"),
    (1141, "Classification group 1", "Grupo de classificação 1"),
    (1142, "Classification group 2", "Grupo de classificação 2"),
    (1143, "Classification group 3", "Grupo de classificação 3"),
    (1144, "Classification group 4", "Grupo de classificação 4"),
    (1145, "Classification group 5", "Grupo de classificação 5"),
    (1146, "Classification groups", "Grupos de classificação"),
    (1147, "Central Conference", "Conferência Central"),
    (1150, "Third round, group A", "3ª fase, grupo A"),
    (1151, "Third round, group B", "3ª fase, grupo B"),
    (1152, "East", "Leste"),
    (1153, "West", "Oeste"),
    (1154, "East quarter-final", "Quartas do Leste"),
    (1155, "West quarter-final", "Quartas do Oeste"),
];

/// The disciplinary bodies a nation may have, by whom they judge; a competition of the nation names one.
pub static NATION_BODIES: &[Word] = &[
    ("national", "The whole nation", "O país inteiro"),
    ("league", "The league", "A liga"),
    ("cup", "The cups", "As copas"),
    ("regional", "The state leagues", "Os estaduais"),
];

/// The same for a competition, whose cards may count in it alone.
pub static COMPETITION_BODIES: &[Word] = &[("own", "This competition alone", "Só esta competição"), NATION_BODIES[0], NATION_BODIES[1], NATION_BODIES[2], NATION_BODIES[3]];

/// The disciplinary bodies (0x55d420): the rule set a competition or a nation points to.
pub static BODIES: &[Code] = &[
    (255, "None", "Nenhum"),
    (0, "FIFA", "FIFA"),
    (1, "UEFA", "UEFA"),
    (2, "CONMEBOL", "CONMEBOL"),
    (35, "OFC (Oceania)", "OFC (Oceania)"),
    (41, "AFC (Asia)", "AFC (Ásia)"),
    (3, "Argentina", "Argentina"),
    (34, "Australia", "Austrália"),
    (4, "Belgium: league", "Bélgica: liga"),
    (5, "Belgium: cup", "Bélgica: copa"),
    (6, "Brazil: national", "Brasil: nacional"),
    (7, "Brazil: states and regions", "Brasil: estaduais e regionais"),
    (33, "Croatia", "Croácia"),
    (8, "Denmark", "Dinamarca"),
    (9, "England", "Inglaterra"),
    (10, "Finland: league", "Finlândia: liga"),
    (11, "Finland: cup", "Finlândia: copa"),
    (12, "France", "França"),
    (13, "Germany: league", "Alemanha: liga"),
    (14, "Germany: cup", "Alemanha: copa"),
    (32, "Greece", "Grécia"),
    (15, "Holland", "Holanda"),
    (16, "Ireland", "Irlanda"),
    (17, "Italy: league", "Itália: liga"),
    (18, "Italy: cup", "Itália: copa"),
    (19, "Japan: league", "Japão: liga"),
    (20, "Japan: cup", "Japão: copa"),
    (42, "Korea", "Coreia"),
    (36, "Northern Ireland", "Irlanda do Norte"),
    (21, "Norway: league", "Noruega: liga"),
    (22, "Norway: cup", "Noruega: copa"),
    (31, "Poland", "Polônia"),
    (23, "Portugal", "Portugal"),
    (39, "Russia", "Rússia"),
    (24, "Scotland: league", "Escócia: liga"),
    (25, "Scotland: cup", "Escócia: copa"),
    (26, "Spain: league", "Espanha: liga"),
    (27, "Spain: cup", "Espanha: copa"),
    (28, "Sweden: league", "Suécia: liga"),
    (29, "Sweden: cup", "Suécia: copa"),
    (37, "Turkey: league", "Turquia: liga"),
    (38, "Turkey: cup", "Turquia: copa"),
    (30, "United States", "Estados Unidos"),
    (40, "Wales", "País de Gales"),
];

/// The offences of a card, from the lightest: the number the referee's report has.
pub static OFFENCES: &[Code] = &[
    (-1, "Second yellow card", "Segundo amarelo"),
    (0, "The lightest offences", "As faltas mais leves"),
    (1, "Kicking the ball away", "Chutar a bola para longe"),
    (4, "Holding or pushing", "Segurar ou empurrar"),
    (5, "Dissent, diving or an elbow", "Reclamação, simulação ou cotovelada"),
    (7, "Trip or foul tackle", "Rasteira ou carrinho faltoso"),
    (8, "Abusing the referee", "Ofensa ao árbitro"),
    (9, "Stopping a clear chance", "Impedir uma chance clara"),
    (10, "Serious foul", "Falta grave"),
    (11, "Violent conduct", "Agressão"),
    (12, "Assault on the referee", "Agressão ao árbitro"),
];

/// The keys of a map that stand for something else than their number or name.
pub static KEYS: &[Word] = &[
    ("default", "The others", "Demais"),
    ("other", "The others", "Demais"),
    ("other_years", "Other years", "Outros anos"),
    ("always", "Always", "Sempre"),
    ("midweek", "Midweek", "Meio da semana"),
    ("reserve", "Reserves", "Reservas"),
    ("groups", "Groups", "Grupos"),
    ("qualifying_1", "First qualifying phase", "1ª fase classificatória"),
    ("qualifying_2", "Second qualifying phase", "2ª fase classificatória"),
    ("qualifying_3", "Third qualifying phase", "3ª fase classificatória"),
];

/// What the library's files say in a sentence where the game's own code works the value out.
pub static SENTENCES: &[Text2] = &[
    ("Asian clubs by reputation, shuffled, one per nation in its zone", "Clubes da Ásia pela reputação, embaralhados, um por país na zona dele"),
    ("Asian clubs by reputation, one per nation in its zone", "Clubes da Ásia pela reputação, um por país na zona dele"),
    ("first clubs of the nation without a place (division, position, reputation)", "os primeiros clubes do país sem vaga (divisão, posição, reputação)"),
    ("national teams of every nation", "as seleções de todos os países"),
    ("clubs of nations with coefficient < 2000", "clubes de países com coeficiente abaixo de 2000"),
    ("first of its zone", "o primeiro da zona dele"),
    ("25 Caribbean + 10 Central and North American", "25 do Caribe + 10 das Américas Central e do Norte"),
    ("nations of South America and Mexico, in nation table order", "países da América do Sul e México, na ordem da base"),
    ("9, 8 or 7 by the exempt nations", "9, 8 ou 7, conforme os países isentos"),
    ("5 or 6", "5 ou 6"),
    ("50, 48 or 46 by the format", "50, 48 ou 46, conforme o formato"),
    ("8 (at most 1 exempt) or 6", "8 (com no máximo 1 isento) ou 6"),
    ("6 or 8", "6 ou 8"),
    ("formats 2 and 3", "nos formatos 2 e 3"),
    ("3 minus the exempt", "3 menos os isentos"),
];

/// The systems by which cards become bans (`discipline[].mode`).
pub static CARD_SYSTEMS: &[Word] = &[
    ("per_yellows", "By the number of yellow cards", "Pelo número de amarelos"),
    ("points", "By points for each card", "Por pontos de cada cartão"),
    ("match_window", "By the cards in the last matches", "Pelos cartões nos últimos jogos"),
];

/// The titles of the library's ready-made options, each with the codes it is for. A code that means something else in one
/// file has the file's key before it.
pub static OPTIONS: &[(&[&str], &str, &str)] = &[
    (&["transfer_windows"], "Updated transfer windows", "Janelas de transferência atualizadas"),
    (&["fitness_fiestita"], "Season dates that keep the players fit", "Datas da temporada que poupam o preparo físico"),
    (&["loans_increase"], "More loans", "Mais empréstimos"),
    (&["loans_update"], "Updated loan rules", "Regras de empréstimo atualizadas"),
    (&["loans_no_4_month_limit"], "Loans without the limit of four months", "Empréstimos sem o limite de quatro meses"),
    (&["loans_same_division"], "Loans between clubs of the same division", "Empréstimos entre clubes da mesma divisão"),
    (&["foreign_england", "foreign_portugal"], "No limit of players from outside the Union", "Sem limite de jogadores de fora da União"),
    (&["foreign_mls"], "No limit of foreigners", "Sem limite de estrangeiros"),
    (&["foreign_poland"], "17 foreigners in a match", "17 estrangeiros por jogo"),
    (&["nation:tur/rules_turkey"], "14 foreigners, 11 in a match", "14 estrangeiros, 11 por jogo"),
    (&["no_basque_rule"], "No clubs only for Basques", "Sem clubes só de bascos"),
    (&["basque_not_foreign"], "A Basque is no foreigner", "O basco não é estrangeiro"),
    (&["comp_australia_asia"], "Australia in Asia", "Austrália na Ásia"),
    (&["china_for_korea"], "China in place of South Korea", "China no lugar da Coreia do Sul"),
    (&["ni_to_austria"], "Austria in place of Northern Ireland", "Áustria no lugar da Irlanda do Norte"),
    (&["comp_wales"], "Updated Welsh rules", "Regras galesas atualizadas"),
    (&["welsh_nl"], "National League North and South in its place", "National League North e South no lugar dela"),
    (&["saturn_v3"], "The English discipline", "A disciplina inglesa"),
    (&["subs_seven"], "7 on the bench", "7 no banco"),
    (&["world/subs_all_9_5"], "9 on the bench, 5 substitutions, in every competition", "9 no banco, 5 substituições, em todas as competições"),
    (&["world/subs_all_but_england_9_5"], "9 on the bench, 5 substitutions, in every competition but the English ones", "9 no banco, 5 substituições, em todas as competições, menos as inglesas"),
    (&["world/euro_register_30"], "30 players on the European list", "30 inscritos na lista europeia"),
    (&["world/national_squad_26"], "26 players in the national squads", "26 convocados nas seleções"),
    (&["world/no_work_permits"], "No work permits", "Sem visto de trabalho"),
    (&["world/no_new_transfer_rules"], "Without FIFA's new transfer rules", "Sem as novas regras de transferência da FIFA"),
    (&["world/january_champions"], "January signings play in the Champions League", "Contratados em janeiro jogam a Liga dos Campeões"),
    (&["world/b_teams_50"], "50 players with the B team", "50 jogadores com o time B"),
    (&["world/foreign_none_all"], "No limit of foreigners", "Sem limite de estrangeiros"),
    (&["world/foreign_none_eu"], "No limit of non-EU players in a match", "Sem limite de extracomunitários por jogo"),
    (&["world/fitness_nick_v3"], "Fitness as in the season all year", "Forma física de temporada o ano todo"),
    (&["world/loans_in_europe"], "Players on loan play in Europe", "Emprestados jogam nas copas europeias"),
    (&["world/loans_no_purchase"], "Players on loan cannot be bought", "Emprestados não podem ser comprados"),
    (&["subs_brazil_9", "rules_turkey", "ofc_tapani", "comp_san_marino_euro", "eng_charity/subs_england_9_5"], "9 on the bench", "9 no banco"),
    (&["subs_england_9_5", "subs_italy_9_5", "subs_french_finals_9_5", "libertadores_subs_9_5", "cl_subs_9_5", "euro_subs_9_5", "super_cup_subs_9_5"], "9 on the bench, 5 substitutions", "9 no banco, 5 substituições"),
    (&["fra_cup/subs_french_finals_9_5"], "9 on the bench, 5 substitutions in the final", "9 no banco, 5 substituições na final"),
    (&["eng_fa_trophy/subs_seven"], "5 on the bench, 3 substitutions", "5 no banco, 3 substituições"),
    (&["eng_charity/subs_seven"], "6 substitutions", "6 substituições"),
    (&["pack:S8", "saturn_v8", "pack_saturn_v8_charity_shield_reschedule", "pack_saturn_v8_fa_trophy_reschedule", "pack_english_fa_cup_fixture_reschedule", "pack_saturn_v8_coppa_italia_reschedule", "pack_supercoppa_italia_fixture_reschedule"], "New dates", "Datas novas"),
    (&["pack:S8+S4"], "New dates, 46 rounds", "Datas novas, 46 rodadas"),
    (&["pack:YEARS"], "New dates of 2020", "Datas novas de 2020"),
    (&["eng_prm/pack:Y2021"], "New dates of 2021", "Datas novas de 2021"),
    (&["pack_2021"], "New dates in even years", "Datas novas nos anos pares"),
    (&["saturn_v4", "spa_second_b/saturn_v8", "tur_first/saturn_v8"], "Some dates corrected", "Algumas datas corrigidas"),
    (&["pack_saturn_v4_french_league_cup_restructure", "pack_saturn_v4_v6_taca_restructure"], "New rounds and dates", "Fases e datas novas"),
    (&["ire_first/saturn_v6_ireland_russia_swap", "ire_prm/saturn_v6_ireland_russia_swap"], "Season inside one year", "Temporada dentro do mesmo ano"),
    (&["saturn_v8_ireland_fixtures"], "Season inside one year, other dates", "Temporada dentro do mesmo ano, outras datas"),
    (&["saturn_v6_ireland_russia_swap"], "Season from July to May", "Temporada de julho a maio"),
    (&["rus_first/saturn_v6_ireland_russia_swap"], "Season from July to May, 38 rounds", "Temporada de julho a maio, 38 rodadas"),
    (&["eng_conf/pack:YEARS"], "Fixed shirt numbers", "Numeração fixa"),
    (&["pack:Y2022"], "24 clubs", "24 clubes"),
    (&["italy_restructure"], "20 clubs, 38 rounds", "20 clubes, 38 rodadas"),
    (&["pack_italy_restructure"], "For a Serie A of 20 clubs", "Para uma Serie A de 20 clubes"),
    (&["saturn_v7_eliteserien_16"], "16 clubs, 30 rounds", "16 clubes, 30 rodadas"),
    (&["saturn_v4_proliga"], "38 rounds", "38 rodadas"),
    (&["saturn_v1_polish_restructure"], "The season of 20 clubs in 2015", "A temporada de 20 clubes em 2015"),
    (&["saturn_v2"], "The season of 20 clubs in 2016", "A temporada de 20 clubes em 2016"),
    (&["conference_two_up"], "Two clubs go up from the Conference", "Dois clubes sobem da Conference"),
    (&["comp_tapani_relegation"], "Clubs go down from this division", "Esta divisão rebaixa clubes"),
    (&["saturn_v3_scottish_playoffs"], "Play-off between the divisions", "Play-off entre as divisões"),
    (&["saturn_v7"], "3 go down, play-off in November", "3 caem, play-off em novembro"),
    (&["italian_playoffs_disabled"], "No extra match between level clubs", "Sem jogo extra entre empatados"),
    (&["pack:Y2020"], "Sheffield Wednesday lose 6 points", "Sheffield Wednesday perde 6 pontos"),
    (&["pack:Y2021"], "Derby County lose 21 points and Reading 6", "Derby County perde 21 pontos e Reading 6"),
    (&["pack_fa_cup_fifth_round"], "Fifth round without replays", "5ª fase sem jogo extra"),
    (&["pack_fa_cup_quarter_final"], "Quarter-finals without replays", "Quartas de final sem jogo extra"),
    (&["pack_brazilian_cup"], "Away goals do not count in the final", "Gol fora não vale na final"),
    (&["pack_northern_irish_charity_shield"], "Penalties in a draw", "Pênaltis no empate"),
    (&["golden_goals"], "Golden goal", "Gol de ouro"),
    (&["saturn_v6_j1_final"], "Second leg of the final four days later", "Volta da final quatro dias depois"),
    (&["super_cup_major_stadiums"], "In a national stadium", "Num estádio nacional"),
    (&["oceania_every_4"], "Every four years", "A cada quatro anos"),
    (&["recopa_sudamericana"], "The South American Recopa in its place", "A Recopa Sul-Americana no lugar dela"),
    (&["pack_fifa_world_club_cup"], "The Club World Cup in its place", "O Mundial de Clubes no lugar dela"),
    (&["pack_saturn_v1_world_club_championship"], "The World Club Championship in its place", "O Campeonato Mundial de Clubes no lugar dela"),
    (&["subs_all_9_5"], "9 on the bench, 5 substitutions in every competition", "9 no banco, 5 substituições em todas as competições"),
    (&["subs_all_but_england_9_5"], "9 on the bench, 5 substitutions, but not in England", "9 no banco, 5 substituições, menos na Inglaterra"),
    (&["foreign_none_all"], "No limit of foreigners in the squads", "Sem limite de estrangeiros nos elencos"),
    (&["foreign_none_eu"], "No limit in a match of players from outside the Union", "Sem limite por jogo de jogadores de fora da União"),
    (&["b_teams_50"], "50 players with the B team", "50 jogadores com o time B"),
    (&["fitness_nick_v3"], "Fitness kept all year round", "Preparo físico mantido o ano todo"),
    (&["euro_register_30"], "30 players in the European squad list", "30 inscritos nas copas europeias"),
    (&["national_squad_26"], "26 players in the national squads", "26 convocados nas seleções"),
    (&["no_work_permits"], "No work permits", "Sem visto de trabalho"),
    (&["no_new_transfer_rules"], "The transfer rules of before September 2001 go on", "As regras de transferência de antes de setembro de 2001 continuam"),
    (&["january_champions"], "Signed in January, plays in the Champions League", "Contratado em janeiro joga a Liga dos Campeões"),
    (&["loans_in_europe"], "Players on loan play in Europe", "Emprestados jogam as copas europeias"),
    (&["loans_no_purchase"], "Players on loan cannot be bought", "Emprestados não podem ser comprados"),
];

/// The title of an option of the library, by the key of its file and its code.
pub fn option(file: &str, code: &str) -> Option<Text2> {
    let own = format!("{file}/{code}");
    [own.as_str(), code].iter().find_map(|c| OPTIONS.iter().find(|o| o.0.contains(c))).map(|o| (o.1, o.2))
}

/// A text for every language, or one for each (`menu::text`).
pub static TEXT_IN_TWO: Kind = OneOf(&[Text, Group(&[
    f("pt", "In Portuguese", "Em português", "With the game in Portuguese", "Com o jogo em português", Text),
    f("en", "In English", "Em inglês", "With the game in any other language", "Com o jogo em qualquer outra língua", Text),
])]);

/// What the languages with an article before a name ask of it.
pub static GENDER: Kind = Choice(&[("m", "Masculine", "Masculino"), ("f", "Feminine", "Feminino")]);

/// A club, or only its name in the database.
pub static CLUB_OR_NAME: Kind = OneOf(&[Club, Text]);

/// A club cited by a file.
pub static CLUB: &[Field] = &[
    f("id", "ID", "ID", "The club's number in the database; the name checks it", "O número do clube na base; o nome confere", Int(0, 99_999)),
    f("name", "Club", "Clube", "The club's name in the database, used when the ID is of another club", "O nome do clube na base, usado quando o ID é de outro clube", Text).always(),
    f("aliases", "Other names", "Outros nomes", "Names of the same club in other databases, tried in this order", "Nomes do mesmo clube em outras bases, procurados nesta ordem", List(&Text)),
    f("guest", "Guest", "Convidado", "A club from outside the nation or the continent, on purpose", "Um clube de fora do país ou do continente, de propósito", Bool),
    f("slot", "Place", "Vaga", "The place of the entry list the club takes", "A vaga da lista de participantes que o clube ocupa", Nth(0, 255)),
    f("group", "Group", "Grupo", "In a list of who enters: the group the club plays in", "Numa lista de quem entra: o grupo em que o clube joga", Int(1, 64)),
    f("club", "Club", "Clube", "The club, with its ID and name", "O clube, com o ID e o nome", CLUB_OR_NAME),
    f("town", "Town", "Cidade", "Where a youth team that the database does not have is from", "De onde é um time de base que o banco não tem", Text),
    f("ground", "Stadium", "Estádio", "Where a youth team that the database does not have plays, and where a club that is the host of its group receives it", "Onde joga um time de base que o banco não tem, e onde o clube que é a sede do grupo recebe o grupo", OneOf(&[Text, Group(NAMED_GROUND)])),
];

/// A stadium cited by a file: the one of the database with one of the names or, with its town, one made when a career begins.
pub static NAMED_GROUND: &[Field] = &[
    f("stadium", "Stadium", "Estádio", "The name the database gives it", "O nome que a base dá a ele", Text).always(),
    f("aliases", "Other names", "Outros nomes", "Names in other databases, tried in this order", "Nomes em outras bases, procurados nesta ordem", List(&Text)),
    f("town", "Town", "Cidade", "Where it is: with it, a stadium the database does not have is made when a career begins", "Onde ele fica: com ela, o estádio que a base não tem é feito quando a carreira começa", Text),
    f("nation", "Country", "País", "The country of the town, when it is not the competition's: one between countries has none, and says it here", "O país da cidade, quando não é o da competição: uma entre países não tem o dela, e o diz aqui", OneOf(&[Nation, NationName])),
    f("capacity", "Places", "Lugares", "How many people a stadium made for the career holds; without it, 5,000", "Quantas pessoas cabem num estádio feito para a carreira; sem isto, 5.000", Int(1, 200_000)),
];
