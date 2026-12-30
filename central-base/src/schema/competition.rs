//! The members of a competition's file.

use super::nation::{AGE_OF_COMPETITION, BANS, DISCIPLINE, THEN};
use super::words::*;
use super::Kind::*;
use super::{f, Field, Kind, Text2, Word};

pub static COMPETITION: &[Field] = &[
    f("format", "Format", "Formato", "The mark of the hub's files", "A marca dos arquivos da central", Fixed),
    f("version", "Version", "Versão", "The version of the format", "A versão do formato", Fixed),
    f("kind", "Kind of file", "Tipo de arquivo", "Competition, nation or pack", "Competição, país ou pacote", Fixed),
    f("id", "File", "Arquivo", "The name of the file, by which the other files cite this competition", "O nome do arquivo, pelo qual os outros citam esta competição", Fixed),
    f("source", "Source", "Origem", "Where the values come from: the original game or a season", "De onde vêm os valores: o jogo original ou uma temporada", Text),
    f("status", "What is missing", "O que falta", "What the file does not describe yet", "O que o arquivo ainda não descreve", Fixed),
    f("label", "Name in the hub", "Nome na central", "Shown in the lists in place of the database's name", "Aparece nas listas no lugar do nome da base", Text),
    f("optional", "May be turned off", "Pode ser desligada", "The player may leave this competition out of a career", "O jogador pode deixar esta competição fora da carreira", Bool),
    f("needs", "Depends on", "Depende de", "It is not held when one of these is turned off", "Não acontece quando uma destas está desligada", List(&Comp)),
    f("engine", "Played by", "Jogada por", "What plays it: the original's own code of this competition, or these rules alone (the only way for a new one)", "O que a joga: o código do original para esta competição, ou só estas regras (o único jeito para uma nova)", Choice(&[("data", "These rules", "Estas regras")])),
    f("teams", "Youth competition", "Competição de base", "Who plays for the clubs: their youth teams, the ones of the database or, for a club of the lists without one, a team made when the career begins", "Quem joga pelos clubes: os times de base deles, os do banco ou, para o clube das listas que não tem um, um time feito quando a carreira começa", Choice(&[("youth", "Their youth teams", "Os times de base")])),
    f("identity", "Identity", "Identidade", "Which competition of the database this is, and the parts it plays", "Qual competição da base é esta, e os papéis que ela tem", Group(IDENTITY)).always(),
    f("class", "Type and modes", "Tipo e modos", "The type of competition and the behaviours that are not numbers", "O tipo da competição e os comportamentos que não são números", Group(CLASS)).always(),
    f("constructor", "Status and ground", "Peso e estádio", "Discipline, importance, stages and the ground a club must have", "Disciplina, importância, fases e o estádio que o clube precisa ter", Group(CONSTRUCTOR)),
    f("discipline", "Card rules", "Regras de cartões", "How many cards bring a ban, when the cards of this competition count in it alone; without it, as in the cups or the league of its country, or on its continent", "Quantos cartões trazem uma suspensão, quando os cartões desta competição contam só nela; sem isto, como nas copas ou na liga do país dela, ou no continente", Group(OWN_CARDS)),
    f("rules", "Rules", "Regras", "Legs, points, tie-breaks, promotion and the bench", "Turnos, pontos, desempates, acesso e o banco", Group(RULES)),
    f("squad", "Who may play", "Quem pode jogar", "The limit by age of this competition, over the ones of its country", "O limite por idade desta competição, por cima dos do país dela", Group(&[
        f("age_rule", "Limit by age", "Limite por idade", "The players over an age are not eligible, or only so many of them are named", "Quem passa de uma idade não pode jogar, ou só tantos deles são relacionados", Group(AGE_OF_COMPETITION)),
        f("grey_players", "Players made up", "Jogadores gerados", "How good the players are that the game makes up to complete a youth team, the names in grey", "Quanto valem os jogadores que o jogo gera para completar um time de base, os de nome cinza", Group(GREY_PLAYERS)),
    ])),
    f("table", "Clubs and money", "Clubes e dinheiro", "How many clubs, where they come from, prizes and television", "Quantos clubes, de onde vêm, prêmios e televisão", Group(TABLE)),
    DEDUCTIONS,
    STARTING_POINTS,
    f("dates", "Dates", "Datas", "When the competition is set up, starts, ends and closes", "Quando a competição é montada, começa, termina e fecha", Group(DATES)),
    f("generator", "Generator", "Gerador", "How the rounds are made when they are not listed", "Como as rodadas são geradas quando não estão listadas", Group(GENERATOR)),
    f("conflicts", "Clashes", "Choques", "What happens to a round on a forbidden day", "O que acontece com a rodada num dia proibido", Group(CONFLICTS)),
    f("calendar", "Calendar", "Calendário", "The date of each round", "A data de cada rodada", Group(CALENDAR)),
    f("stages", "Stages", "Fases", "What is played besides the main table: groups, knockout, play-offs", "O que se joga além da tabela principal: grupos, mata-mata, play-offs", List(&Group(STAGE))),
    f("playoff", "Separate play-off", "Play-off avulso", "A play-off outside the stages", "Um play-off fora das fases", Group(PLAYOFF)),
    f("groups", "Groups of the table", "Grupos da tabela", "How the main table is split into groups and who meets whom", "Como a tabela principal se divide em grupos e quem enfrenta quem", Group(GROUPS)),
    f("end", "Closing", "Encerramento", "What happens when the season of the competition closes", "O que acontece no fecho da temporada da competição", Group(END)),
    f("keep_final_table", "Keep the final table", "Guardar a classificação final", "The final order of each edition stays in the career, for the places other competitions take from it by \"positions\"; one of a state league or of a cup is kept by itself when another file asks for it",
        "A ordem final de cada edição fica na carreira, para as vagas que outras competições tiram dela por \"positions\"; a de um estadual ou de uma copa fica guardada sozinha quando outro arquivo a pede", Bool),
    f("entrants", "Entrants", "Participantes", "Who enters, in order: the first sources enter first", "Quem entra, em ordem: as primeiras origens entram primeiro", OneOf(&[List(&Group(ENTRANT)), Group(CONTINENTAL_ENTRANTS)])),
    f("deal", "Deal into the groups", "Distribuição nos grupos", "The order the groups take the clubs in, step by step; without it, as they enter, group after group", "A ordem em que os grupos pegam os clubes, passo a passo; sem ela, a de entrada, grupo após grupo", List(&Group(DEAL))),
    f("mark", "Mark on its clubs", "Marca nos clubes", "The clubs that enter are in this continental cup, each in one alone: the cups of their countries, the boards, the squads for Europe and the players' wishes go by it. It ends when the club goes out, or with the season",
        "Os clubes que entram estão nesta copa continental, cada um numa só: as copas dos países deles, as diretorias, a inscrição europeia e os desejos dos jogadores se guiam por ela. Acaba quando o clube sai, ou com a temporada", OneOf(&[Bool, Choice(&[("season", "Until the season ends", "Até a temporada acabar")])])),
    f("coefficient", "UEFA coefficient", "Coeficiente da UEFA", "Each result gives points to the nations: two for a win, one to each side in a draw", "Cada resultado dá pontos aos países: dois pela vitória, um para cada lado no empate", Bool),
    f("ranking", "Ranking of clubs", "Ranking de clubes", "What \"ranking\" puts the clubs in order by: a list of clubs with their points, or the competition whose file has it. Each season of the career, two points for a win and one for a draw after the qualifying rounds, takes the place of one of the list's", "Por onde \"ranking\" põe os clubes em ordem: uma lista de clubes com os pontos deles, ou a competição cujo arquivo a tem. Cada temporada da carreira, com dois pontos por vitória e um por empate depois das prévias, toma o lugar de uma das da lista", OneOf(&[Comp, Group(RANKING)])),
    f("entrants_rules", "Entry rules", "Regras de entrada", "The rules of the whole list of entrants", "As regras da lista inteira de participantes", Group(ENTRANTS_RULES)),
    f("hosts", "Hosts", "Sedes", "The host countries: bids and decided editions", "Os países-sede: candidaturas e edições decididas", Group(HOSTS)),
    f("turnover", "Season turnover", "Virada da temporada", "Who goes up and down, and what starts over", "Quem sobe e desce, e o que recomeça", Group(TURNOVER)),
    f("club_status", "Status of the clubs", "Categoria dos clubes", "What a club is, by the division it plays in, when a season turns over", "O que o clube é, pela divisão em que joga, na virada da temporada", Group(&[
        f("stays", "The clubs of the league", "Os clubes da liga", "The ones it has in the new season", "Os que ela tem na temporada nova", CLUB_STATUS),
        f("relegated", "The relegated ones", "Os rebaixados", "The ones that go down from it to a division that does not say it", "Os que caem dela para uma divisão que não diz a sua", CLUB_STATUS),
    ])),
    f("records", "Records of the staff", "Registros da comissão", "What goes into the careers of the players and the staff, when it is not what the game says of a league", "O que entra na carreira dos jogadores e da comissão, quando não é o que o jogo diz de uma liga", Group(RECORDS)),
    f("modes_params", "Settings of the modes", "Ajustes dos modos", "The numbers of the behaviours chosen in the modes", "Os números dos comportamentos escolhidos nos modos", Group(MODES_PARAMS)),
    f("by_club_count", "By number of clubs", "Pelo número de clubes", "What changes with the number of clubs", "O que muda com o número de clubes", Map(("Clubs", "Clubes"), &Patch(&[]))),
    f("variants", "Changes by year", "Mudanças por ano", "What changes in some years, over the rest of the file", "O que muda em alguns anos, sobre o resto do arquivo", List(&Patch(VARIANT))),
    f("by_data", "In the hub's shape", "Na forma da central", "What the hub plays when the original's code has another shape: it goes under the player's file that asks for these rules (\"Played by\")", "O que a central joga quando o código do original tem outra forma: entra por baixo do arquivo do jogador que pede estas regras (\"Jogada por\")", Patch(&[])),
    f("presets", "Ready-made options", "Opções prontas", "Named sets of values that can be applied", "Conjuntos de valores com nome que podem ser aplicados", List(&Group(PRESET))),
    f("new_competition", "New competition, or new names", "Competição nova, ou nomes novos", "A competition the database does not have, or the names to be shown for one it has", "Uma competição que a base não tem, ou os nomes que aparecem para uma que ela tem", Group(NEW_COMPETITION)),
    f("exe", "Link to the original", "Ligação com o original", "Addresses of the original program; changed only by the generators", "Endereços do programa original; só os geradores mudam", Fixed),
    f("extra", "Kept as it came", "Guardado como veio", "Values without a field in the format yet", "Valores ainda sem campo no formato", Fixed),
    f("notes", "Notes", "Notas", "Notes of whoever made the file", "Notas de quem fez o arquivo", Fixed),
    f("about", "About it", "Sobre ela", "What a person who chooses a format reads: how it is played, from which regulation it was written, what is not as in it", "O que lê quem escolhe um formato: como se joga, de qual regulamento foi escrito, o que não é como nele", Group(ABOUT)),
];

/// What a file of the catalogue (central/catalogo) says of itself; the game does not read it.
pub static ABOUT: &[Field] = &[
    f("pt", "In Portuguese", "Em português", "How it is played, in a few sentences", "Como se joga, em poucas frases", Text),
    f("en", "In English", "Em inglês", "How it is played, in a few sentences", "Como se joga, em poucas frases", Text),
    f("model", "Format", "Formato", "The format of the catalogue it is an example of (modelos.json)", "O formato do catálogo de que ela é um exemplo (modelos.json)", Text),
    f("regulation", "Regulation", "Regulamento", "The edition whose regulation it was written from", "A edição de cujo regulamento ela foi escrita", TEXT_IN_TWO),
    f("prize_real", "Prizes in reality", "Prêmios de verdade", "What it pays in reality, in its own money", "Quanto ela paga de verdade, na moeda dela", TEXT_IN_TWO),
    f("not_as_real", "Not as in reality", "Diferente da realidade", "What is not as in the regulation, and why", "O que não é como no regulamento, e por quê", List(&TEXT_IN_TWO)),
    f("set", "From the catalogue", "Do catálogo", "The set of the catalogue it came from (\"bra/2003\"), written by the editor when it is used", "O conjunto do catálogo de onde ela veio (\"bra/2003\"), que o editor escreve quando ela é usada", Text),
    f("as_used", "As it came", "Como veio", "A mark of the file as it came from the catalogue, written by the editor: it tells a newer catalogue from a change of yours", "Uma marca do arquivo como ele veio do catálogo, que o editor escreve: ela distingue um catálogo mais novo de uma mudança sua", Fixed),
];

const CLUB_STATUS: Kind = Choice(&[("professional", "Professional", "Profissional"), ("semi_professional", "Semi-professional", "Semiprofissional"), ("amateur", "Amateur (semi-professional in a league that is played)", "Amador (semiprofissional numa liga que se joga)")]);

const THROUGH: Field = f("qualified", "Through to the next stage", "Classificado para a fase seguinte", "What the record of a club that goes through says", "O que diz o registro de um clube que passa", Tuple(PASSED));
const PASSED: &[Field] = &[
    f("stage", "Name of the stage", "Nome da fase", "Shown next to the competition's name", "Aparece ao lado do nome da competição", Code(STAGE_NAMES)),
    f("round", "Name of the round", "Nome da rodada", "The round it goes to", "A rodada a que ele vai", Code(ROUND_NAMES)),
    f("weight", "Weight", "Peso", "How much the record is worth among the others of the career", "Quanto o registro vale entre os outros da carreira", Int(0, 255)),
];

/// The points taken from a club, or given to it, before the first match.
static DEDUCTIONS: Field = f("deductions", "Points taken off", "Pontos descontados", "Clubs that start with fewer points", "Clubes que começam com menos pontos", List(&Group(&[
    f("club", "Club", "Clube", "The club, or only its name in the database", "O clube, ou só o nome dele na base", CLUB_OR_NAME).always(),
    f("points", "Points", "Pontos", "As a negative number", "Em número negativo", Int(-99, 99)).always(),
])));

static STARTING_POINTS: Field = f("starting_points", "Points at the start", "Pontos no começo", "What each club begins with by its place: in a stage, the order its clubs come in; in a league, the last season", "Com o que cada clube começa pela posição: numa fase, a ordem em que os clubes chegam; numa liga, a temporada passada",
    OneOf(&[List(&Int(-99, 99)), Group(&[
    f("places", "By the place", "Pela posição", "What each place begins with, from the first on", "Com o que cada posição começa, a partir da primeira", List(&Int(-99, 99))),
    f("by_points", "By the points won", "Pelos pontos ganhos", "So many more from so many points of the table before; below the first of these nothing is given, not even by the place", "Tantos a mais a partir de tantos pontos na tabela anterior; abaixo do primeiro destes não se dá nada, nem pela posição", List(&Group(&[
        f("from", "From", "A partir de", "The points won", "Os pontos ganhos", Int(0, 999)).always(),
        f("points", "Points", "Pontos", "How many more", "Quantos a mais", Int(-99, 99)).always(),
    ]))),
])]));

const PLACE_PRIZES: Field = f("place_prizes", "Money for each place", "Dinheiro de cada posição", "What the first is paid when the table is over, then the second, and so on", "O que o 1º recebe quando a tabela acaba, depois o 2º, e assim por diante", List(&Money));

static RECORDS: &[Field] = &[
    THROUGH,
    f("knocked_out", "Out of the play-off for the title", "Fora do mata-mata do título", "A record for the club that loses in it; on when it is not said", "Um registro para o clube que perde nele; ligado quando não se diz", Bool),
    f("relegated", "Relegated", "Rebaixados", "A record for the clubs that go down; on when it is not said", "Um registro para os clubes que caem; ligado quando não se diz", Bool),
];

/// The records of one stage.
static STAGE_RECORDS: &[Field] = &[
    THROUGH,
    f("losers", "Losers in the news", "Perdedores nas notícias", "Whether the news tell of the league's clubs that lose in it; on when it is not said", "Se as notícias falam dos clubes da liga que perdem nela; ligado quando não se diz", Bool),
];

/// The winner of a stretch of the season.
static WINNER: &[Field] = &[
    f("qualifies", "Goes to", "Vai para", "The places its winner takes one of", "As vagas de que o vencedor pega uma", Choice(&[("playoff_up", "The promotion play-off", "O play-off do acesso")])).always(),
    f("or_next", "Each one another club", "Cada um um clube", "A club that has a place already leaves the stretch to the next one of its table; without it, the table fills the place", "Um clube que já tem vaga deixa o trecho para o seguinte da tabela dele; sem isso, a tabela completa a vaga", Bool),
];

// ------------------------------------------------------------------------------------------------ identity and class

pub static IDENTITY: &[Field] = &[
    f("db", "Competition in the database", "Competição na base", "The name the database gives it", "O nome que a base dá a ela", CompName).null("Not in the database", "Não está na base"),
    f("db_aliases", "Other names", "Outros nomes", "Names in other databases, tried in this order", "Nomes em outras bases, procurados nesta ordem", List(&Text)),
    f("nation", "Nation", "País", "The nation whose rules hold", "O país cujas regras valem", Nation).null("International", "Internacional"),
    f("confederation", "Confederation", "Confederação", "For an international competition: whose clubs or teams take part", "Numa competição internacional: de quem são os clubes ou seleções", Choice(CONFEDERATIONS)),
    f("roles", "Roles", "Papéis", "What the game asks this competition for: top league, main cup, European places", "Para que o jogo procura esta competição: primeira divisão, copa principal, vagas europeias", List(&Choice(ROLES))),
    f("tier", "Division number", "Número da divisão", "1 is the top division", "1 é a primeira divisão", Int(1, 20)),
    f("only_with_extra_division", "Only with the extra division", "Só com a divisão extra", "Exists only when the nation is chosen with its extra division", "Só existe quando o país é escolhido com a divisão extra", Bool),
    f("key", "Original key", "Chave original", "The fixed key of the original program", "A chave fixa do programa original", Fixed),
];

pub static CLASS: &[Field] = &[
    f("type", "Type", "Tipo", "What kind of competition it is", "Que tipo de competição é", Choice(TYPES)),
    f("modes", "Modes", "Modos", "Behaviours the game already knows, chosen by name", "Comportamentos que o jogo já conhece, escolhidos pelo nome", Group(MODES)).null("None: the rest of the file says it", "Nenhum: o resto do arquivo diz"),
    f("name_only", "Only a name", "Só um nome", "The game knows the name and does not play the competition", "O jogo conhece o nome e não joga a competição", Bool),
    f("class", "Original class", "Classe original", "The class of the original program", "A classe do programa original", Fixed),
    f("base_vtable", "Original base", "Base original", "An address of the original program", "Um endereço do programa original", Fixed),
    f("destructor", "Original destructor", "Destrutor original", "An address of the original program", "Um endereço do programa original", Fixed),
];

pub static MODES: &[Field] = &[
    f("format", "Format", "Formato", "How the season is organised", "Como a temporada se organiza", Choice(&[
        ("apertura_clausura", "Opening and closing tournaments", "Apertura e Clausura"),
        ("league_and_knockout", "League and knockout", "Liga e mata-mata"),
        ("two_halves_and_final", "Two halves and a final", "Dois turnos e final"),
        ("two_league_stages_and_final", "Two league stages and a final", "Duas etapas de liga e final"),
        ("periods", "Several periods", "Vários períodos"),
        ("polish_split", "League split in two (Poland)", "Liga dividida em duas (Polônia)"),
        ("mls_conferences_playoff", "Conferences and play-offs (MLS)", "Conferências e play-offs (MLS)"),
        ("regional_north_south", "Regional: north and south", "Regional: norte e sul"),
        ("serie_c_groups", "Regional groups (Série C)", "Grupos regionais (Série C)"),
        ("split_by_latitude", "Split by latitude", "Dividida pela latitude"),
        ("two_groups_by_longitude", "Two groups by longitude", "Dois grupos pela longitude"),
        ("zones_and_promotion_cup", "Zones and promotion cup", "Zonas e copa do acesso"),
        ("format_by_exempt", "By the number of exempt teams", "Pelo número de isentos"),
        ("background_league", "Played in the background", "Jogada em segundo plano"),
    ])),
    f("stages", "Stages", "Fases", "What comes after the table", "O que vem depois da tabela", Choice(&[
        ("promotion_playoff", "Promotion play-off", "Play-off do acesso"),
        ("promotion_playoff_and_playout", "Promotion and relegation play-offs", "Play-offs do acesso e da permanência"),
        ("groups_and_playoffs", "Groups and play-offs", "Grupos e play-offs"),
        ("period_winners_playoff", "Play-off of the period winners", "Play-off dos campeões de período"),
    ])),
    f("entrants", "Entrants", "Participantes", "Who is called to enter", "Quem é chamado a entrar", Choice(&[
        ("champions_of", "Champions of other competitions", "Campeões de outras competições"),
        ("continental_champions", "Continental champions", "Campeões continentais"),
        ("hosts_plus_reputation", "Hosts, then by reputation", "Sedes, depois pela reputação"),
        ("continent_minus_hosts", "The continent without the hosts", "O continente sem as sedes"),
        ("qualified_or_default_field", "The qualified, or a fixed list", "Os classificados, ou uma lista fixa"),
        ("zones_by_reputation", "By zone, by reputation", "Por zona, pela reputação"),
        ("region_pairs", "Pairs of regions", "Pares de regiões"),
        ("region_quota_by_reputation", "Places per region, by reputation", "Vagas por região, pela reputação"),
        ("nation_quota_by_reputation", "Places per nation, by reputation", "Vagas por país, pela reputação"),
        ("conmebol_nation_quota", "Places per nation (CONMEBOL)", "Vagas por país (CONMEBOL)"),
        ("uefa_coefficient_bands", "Places by UEFA coefficient", "Vagas pelo coeficiente da UEFA"),
        ("uefa_intertoto_places", "Places of the Intertoto Cup", "Vagas da Copa Intertoto"),
        ("state_champions", "State champions", "Campeões estaduais"),
        ("state_quota_fill", "Places per state", "Vagas por estado"),
        ("fixed_guests", "Fixed guests", "Convidados fixos"),
        ("continental_quotas_under_21", "Places per continent, under 21", "Vagas por continente, sub-21"),
    ])),
    f("draw", "Draw", "Sorteio", "How the ties or groups are drawn", "Como os jogos ou grupos são sorteados", Choice(&[
        ("open", "Open", "Livre"),
        ("seeded", "Seeded", "Com cabeças de chave"),
        ("seeded_pots_by_reputation", "Pots by reputation", "Potes pela reputação"),
        ("seeded_pots_by_continent", "Pots by continent", "Potes por continente"),
        ("separate_nations", "Clubs of one nation kept apart", "Clubes do mesmo país separados"),
        ("champions_league", "Champions League", "Liga dos Campeões"),
        ("fixed", "Fixed, no draw", "Fixo, sem sorteio"),
    ])),
    f("turnover", "Season turnover", "Virada da temporada", "Who drives promotion and relegation", "Quem conduz o acesso e o rebaixamento", Choice(&[
        ("pyramid_chain", "Down the chain of leagues", "Pela corrente de ligas"),
        ("national_driver", "By the national league", "Pela liga nacional"),
        ("state_pairs", "Pairs of state leagues", "Pares de estaduais"),
        ("pairs", "In pairs", "Aos pares"),
        ("block", "All at once", "Em bloco"),
    ])),
    f("relegation", "Relegation", "Rebaixamento", "What decides who goes down", "O que decide quem cai", Choice(&[
        ("table", "The table", "A tabela"),
        ("average_3_seasons", "Average of three seasons", "Média de três temporadas"),
    ])),
    f("bottom_exchange", "Below the last division", "Abaixo da última divisão", "Who comes up from outside the leagues", "Quem sobe de fora das ligas", Choice(&[
        ("strongest_shuffled", "The strongest, shuffled", "Os mais fortes, embaralhados"),
        ("conference_feeders", "The regional leagues below", "As ligas regionais de baixo"),
    ])),
    f("regroup", "Regional groups", "Grupos regionais", "How the clubs are split into regions each season", "Como os clubes se dividem em regiões a cada temporada", Choice(&[
        ("latitude", "By latitude", "Pela latitude"),
        ("longitude", "By longitude", "Pela longitude"),
        ("zones", "By zone", "Por zona"),
        ("region_fit", "By the closest region", "Pela região mais próxima"),
    ])),
    f("table_fill", "Filling the table", "Completar a tabela", "Who fills the places that are left", "Quem completa as vagas que sobram", Choice(&[
        ("by_reputation_shuffled", "By reputation, shuffled", "Pela reputação, embaralhados"),
        ("b_teams_then_best_by_reputation", "B teams, then by reputation", "Times B, depois pela reputação"),
    ])),
    f("tiebreak", "Tie at the top", "Empate na ponta", "What happens when the title is tied", "O que acontece quando o título fica empatado", Choice(&[("playoff_match", "One deciding match", "Um jogo de desempate")])),
    f("tiebreak_match", "Tie at a cut", "Empate num corte", "What happens in a tie between going up or down and staying", "O que acontece no empate entre subir ou cair e ficar", Choice(&[("boundary_tiebreak_match", "One deciding match", "Um jogo de desempate")])),
    f("promotion_gate", "Condition for promotion", "Condição para subir", "What a club needs to go up", "O que o clube precisa ter para subir", Choice(&[("stadium_requirement", "A ground of the size required", "Um estádio do tamanho exigido")])),
    f("promotion_unplayed", "League not played", "Liga não jogada", "Who goes up from a league that is not chosen", "Quem sobe de uma liga que não foi escolhida", Choice(&[("best_by_reputation_shuffled", "The best by reputation, shuffled", "Os melhores pela reputação, embaralhados")])),
    f("b_teams", "B teams", "Times B", "What holds back a B team", "O que segura um time B", Choice(&[("no_promotion_over_parent", "Never above the first team", "Nunca acima do time principal")])),
    f("runners_up", "Second places", "Segundos colocados", "How the second places go on", "Como os segundos colocados avançam", Choice(&[
        ("best_runners_up", "The best second places", "Os melhores segundos"),
        ("vs_top_four", "Against the top four", "Contra os quatro primeiros"),
    ])),
    f("legs_by_club_count", "Legs by number of clubs", "Turnos pelo número de clubes", "The number of legs follows the number of clubs", "O número de turnos acompanha o de clubes", Choice(&[("irish", "Irish table", "Tabela irlandesa")])),
    f("club_count_variant", "Changes by number of clubs", "Mudança pelo número de clubes", "When the changes by number of clubs hold", "Quando valem as mudanças pelo número de clubes", Choice(&[("exact_count", "Exactly that number", "Exatamente esse número")])),
    f("split", "Split of the league", "Divisão da liga", "The league splits in two during the season", "A liga se divide em duas durante a temporada", Choice(&[("split_after_games", "After a number of matches", "Depois de um número de jogos")])),
    f("sections", "Sections", "Seções", "The league has regional sections", "A liga tem seções regionais", Choice(&[
        ("north_south", "North and south", "Norte e sul"),
        ("swedish_sections", "Swedish sections", "Seções suecas"),
    ])),
    f("entry", "Entry", "Entrada", "How the clubs enter", "Como os clubes entram", Choice(&[("state_reserve_division", "By the state division of the club", "Pela divisão estadual do clube")])),
    f("exemptions", "Late entry", "Entrada tardia", "Which clubs enter in later rounds", "Quais clubes entram em fases mais adiantadas", Choice(&[
        ("fa_cup", "As in the FA Cup", "Como na FA Cup"),
        ("league_cup", "As in the League Cup", "Como na Copa da Liga"),
    ])),
    f("home", "Home side", "Mandante", "Who plays at home in a single match", "Quem joga em casa no jogo único", Choice(&[("lower_division_at_home", "The club of the lower division", "O clube da divisão de baixo")])),
    f("venue", "Ground", "Estádio", "Where the final is played", "Onde se joga a final", Choice(&[("drawn_of_six", "Drawn among six grounds", "Sorteado entre seis estádios")])),
    f("fixtures", "Fixtures", "Jogos", "How the fixture list is made", "Como a lista de jogos é feita", Choice(&[("hand_built", "Ready-made list", "Lista pronta")])),
    f("squads", "Squads", "Elencos", "Who plays for each side", "Quem joga por cada lado", Choice(&[("mls_all_stars", "All-stars of the league", "Estrelas da liga")])),
    f("coefficient", "Coefficient", "Coeficiente", "The matches count for a coefficient", "Os jogos contam para um coeficiente", Choice(&[("uefa_nation_points", "Points for the nation (UEFA)", "Pontos para o país (UEFA)")])),
    f("progress_codes", "Progress marks", "Marcas de avanço", "The marks of how far a club went are changed", "As marcas de até onde o clube foi são trocadas", Choice(&[("remap", "Changed by a table", "Trocadas por uma tabela")])),
];

pub static MODES_PARAMS: &[Field] = &[
    f("regroup", "Regional groups", "Grupos regionais", "How the clubs are split", "Como os clubes se dividem", Group(&[
        f("by", "By", "Por", "What places each club", "O que situa cada clube", Fixed),
        f("order", "Order", "Ordem", "Which end comes first", "Que ponta vem primeiro", Choice(&[("north_to_south", "North to south", "Do norte para o sul"), ("south_to_north", "South to north", "Do sul para o norte")])),
        f("size", "Clubs per group", "Clubes por grupo", "How many clubs each group has", "Quantos clubes cada grupo tem", Int(2, 64)),
        f("groups", "Groups", "Grupos", "How many groups there are", "Quantos grupos são", Int(1, 32)),
        f("zones", "Zones", "Zonas", "How many zones there are", "Quantas zonas são", Int(1, 32)),
        f("sections", "Sections", "Seções", "How many sections there are", "Quantas seções são", Int(1, 32)),
        f("second_division_groups", "Groups of the division below", "Grupos da divisão de baixo", "How many groups the division below has", "Quantos grupos a divisão de baixo tem", Int(1, 32)),
        f("from_below", "Coming up", "Quem sobe", "Who joins from below", "Quem chega de baixo", Fixed),
    ])),
    f("split", "Split of the league", "Divisão da liga", "When and how the league splits", "Quando e como a liga se divide", Group(&[
        f("after_games", "After how many matches", "Depois de quantos jogos", "Matches each club plays before the split", "Jogos de cada clube antes da divisão", Int(1, 99)),
        f("halves", "Clubs in each half", "Clubes em cada metade", "How many clubs each half has", "Quantos clubes cada metade tem", Int(2, 32)),
    ])),
    f("promotion_unplayed", "League not played", "Liga não jogada", "Who goes up from a league that is not chosen", "Quem sobe de uma liga que não foi escolhida", Group(&[
        f("shuffle_best", "Shuffle the best", "Embaralhar os melhores", "The best clubs drawn among themselves", "Quantos dos melhores são sorteados entre si", Int(1, 64)),
    ])),
    f("progress_codes", "Progress marks", "Marcas de avanço", "The place told of a club in place of the one it has in the table, as a play-off or a next phase may still change it", "A posição dita de um clube no lugar da que ele tem na tabela, porque um play-off ou uma fase seguinte ainda pode mudá-la", Group(&[
        f("current", "Now", "Agora", "Of the club while it is still in", "A do clube enquanto ele ainda está na disputa", Map(PLACE, &Int(1, 64))),
        f("best", "At best", "Na melhor", "The best place it may still take", "A melhor posição que ele ainda pode ter", Map(PLACE, &Int(1, 64))),
        f("worst", "At worst", "Na pior", "The worst place it may still take", "A pior posição que ele ainda pode ter", Map(PLACE, &Int(1, 64))),
    ])),
    f("averages", "Relegation by averages", "Rebaixamento pela média", "How the average of several seasons sends clubs down: the points a match of each club in the seasons it has been in the division without leaving it", "Como a média de várias temporadas rebaixa: os pontos por jogo de cada clube nas temporadas em que esteve na divisão sem sair dela", Group(&[
        f("seasons", "Seasons", "Temporadas", "How many count, the one being played among them", "Quantas contam, com a que se joga", Int(2, 3)),
        f("relegated", "Down by the average", "Caem pela média", "How many of the relegated go by it, the others by the table; all of them when it is not said", "Quantos dos rebaixados caem por ela, os outros pela tabela; todos, quando não se diz", Int(0, 32)),
        f("table", "Table of the season", "Tabela da temporada", "The one with the points and the matches of the whole season; the league's own when it is not said", "A que tem os pontos e os jogos da temporada inteira; a da própria liga, quando não se diz", Text),
        f("before", "Seasons before the career", "Temporadas antes da carreira", "The points and the matches of each club, from the oldest season to the last one", "Os pontos e os jogos de cada clube, da temporada mais antiga à última", List(&Group(&[
            f("club", "Club", "Clube", "The club, or only its name in the database", "O clube, ou só o nome dele na base", CLUB_OR_NAME).always(),
            f("points", "Points", "Pontos", "Of each season", "De cada temporada", List(&Int(-99, 999))).always(),
            f("games", "Matches", "Jogos", "Of each season; 0 for one it did not play in the division", "De cada temporada; 0 na que não jogou na divisão", List(&Int(0, 99))).always(),
        ]))),
    ])),
    f("rules_extra", "Other rules", "Outras regras", "Values without a field yet", "Valores ainda sem campo", Fixed),
];
/// The key of a map by the place in the table.
const PLACE: Text2 = ("Place", "Posição");

// ------------------------------------------------------------------------------------------------ rules and table

static YEARS: &[Word] = &[
    ("game", "The game's season", "A temporada do jogo"),
    ("jogo", "The game's season (converted file)", "A temporada do jogo (arquivo convertido)"),
    ("current(0)", "The current year", "O ano corrente"),
    ("start(0)", "The year the season starts", "O ano em que a temporada começa"),
    ("start_plus4_weeks", "The year four weeks into the season", "O ano quatro semanas depois do começo"),
];

/// The rule of a competition whose cards count in it alone, as a body of a nation's list.
static OWN_CARDS: &[Field] = &[DISCIPLINE[1], DISCIPLINE[2], DISCIPLINE[7]];

pub static CONSTRUCTOR: &[Field] = &[
    f("discipline", "Cards and bans", "Cartões e suspensões", "With which cards the ones of this competition add up, and where a ban holds. A new competition counts its own when nothing is chosen", "Com que cartões os desta competição se somam, e onde vale a suspensão. Uma competição nova conta os seus quando nada é escolhido", OneOf(&[Choice(COMPETITION_BODIES), Code(BODIES)])),
    f("importance", "Importance", "Importância", "How much the clubs care: 20 is a national league, 15 a state league", "Quanto os clubes se importam: 20 é uma liga nacional, 15 um estadual", Int(0, 20)),
    f("stages", "Number of stages", "Número de fases", "Stages besides the main table; it follows the list of stages", "Fases além da tabela principal; acompanha a lista de fases", Int(0, 99)),
    f("ground_capacity", "Ground: capacity", "Estádio: capacidade", "Places the ground of a club must have", "Lugares que o estádio do clube precisa ter", Int(0, 32_767)).null("No requirement", "Sem exigência"),
    f("ground_seated", "Ground: seats", "Estádio: assentos", "Seats the ground of a club must have", "Assentos que o estádio do clube precisa ter", Int(0, 32_767)).null("No requirement", "Sem exigência"),
    f("prize_fund", "Prize fund", "Fundo de prêmios", "The money shared among the entrants", "O dinheiro dividido entre os participantes", Money),
    f("year", "Year of the edition", "Ano da edição", "Which year names the edition", "Que ano dá nome à edição", Choice(YEARS)).null("Not set", "Não definido"),
    f("entry_year", "Year of the entrants", "Ano dos participantes", "From which season the entrants come", "De que temporada vêm os participantes", Choice(&[
        ("EntryYear::Current(0)", "The current year", "O ano corrente"),
        ("EntryYear::Start(0)", "The year the season starts", "O ano em que a temporada começa"),
        ("EntryYear::StartPlus4Weeks", "The year four weeks into the season", "O ano quatro semanas depois do começo"),
    ])).null("Not set", "Não definido"),
    f("discipline_name", "Body in the original", "Órgão no original", "The name in the original program", "O nome no programa original", Fixed),
    f("discipline_body", "Class of the body", "Classe do órgão", "The class in the original program", "A classe no programa original", Fixed),
    f("object_size", "Size in the original", "Tamanho no original", "The size of the record in the original program", "O tamanho do registro no programa original", Fixed),
    f("written", "Written by the original", "Escritos pelo original", "The fields the original sets itself", "Os campos que o original escreve", Fixed),
    f("constructor_defaults", "Left at the default", "Deixados no padrão", "The fields the original leaves at the default", "Os campos que o original deixa no padrão", Fixed),
    f("extra", "Kept as it came", "Guardado como veio", "Values without a field yet", "Valores ainda sem campo", Fixed),
];

pub static PROMOTION: &[Field] = &[
    f("direct", "Promoted", "Sobem", "Clubs that go up directly, from the first place down", "Clubes que sobem direto, a partir do 1º", Int(0, 64)),
    f("playoff_up", "Promotion play-off", "Play-off do acesso", "Clubs after them that play for promotion", "Clubes logo abaixo que jogam o acesso", Int(0, 64)),
    f("playoff_down", "Relegation play-off", "Play-off da permanência", "Clubs just above the relegated that play to stay", "Clubes logo acima dos rebaixados que jogam para ficar", Int(0, 64)),
    f("relegated", "Relegated", "Rebaixados", "Clubs that go down directly, from the last place up", "Clubes que caem direto, a partir do último", Int(0, 64)),
];

static LOWER_DIVISIONS: Kind = Choice(&[("lower_divisions_loaded", "The lower divisions are loaded", "As divisões de baixo foram carregadas")]);

/// Another competition, cited in a way other than by its file.
pub static COMP_REF: &[Field] = &[
    f("id", "Competition", "Competição", "The file of the competition", "O arquivo da competição", Comp),
    f("db", "Name in the database", "Nome na base", "A competition without a file, by its name", "Uma competição sem arquivo, pelo nome", CompName),
    f("db_aliases", "Other names", "Outros nomes", "Names in other databases, tried in this order", "Nomes em outras bases, procurados nesta ordem", List(&Text)),
    f("if", "Only if", "Só se", "The condition for it to hold", "A condição para valer", LOWER_DIVISIONS),
    f("role", "By role", "Pelo papel", "The competition with this role", "A competição com este papel", Choice(ROLES)),
    f("role_key", "Key of the original", "Chave do original", "The fixed key of the original program", "A chave fixa do programa original", Fixed),
    f("key", "Key of the original", "Chave do original", "The fixed key of the original program", "A chave fixa do programa original", Fixed),
    f("exe", "Variable of the original", "Variável do original", "An address of the original program", "Um endereço do programa original", Fixed),
];

static COMP_OR_REF: Kind = OneOf(&[Comp, Group(COMP_REF)]);

pub static RULES: &[Field] = &[
    f("legs", "Legs", "Turnos", "How many times each pair of clubs meets", "Quantas vezes cada par de clubes se enfrenta", Int(0, 8)),
    f("points_win", "Points for a win", "Pontos por vitória", "Points given to the winner", "Pontos do vencedor", Int(0, 9)),
    f("points_draw", "Points for a draw", "Pontos por empate", "Points given to each side", "Pontos de cada lado", Int(0, 9)),
    f("points_extra_time", "Points for a win in extra time", "Pontos por vitória na prorrogação", "In a league with extra time; the ones of a win when it is not said", "Numa liga com prorrogação; os da vitória, quando não se diz", Int(0, 9)),
    f("points_shootout", "Points for a win on penalties", "Pontos por vitória nos pênaltis", "In a table whose drawn matches go to penalties: who loses there has the points of a draw. When it is not said, who wins has them and who loses has none", "Numa tabela em que o empate vai para os pênaltis: quem perde neles leva os pontos do empate. Quando não se diz, quem vence leva esses pontos e quem perde, nenhum", Int(0, 9)),
    f("tiebreaks", "Tie-breaks", "Desempates", "What separates clubs with the same points, in order. A competition the game's own code plays has room for four, and only for the wins, the goals and the head to head", "O que separa clubes com os mesmos pontos, em ordem. Numa competição jogada pelo código do jogo cabem quatro, e só as vitórias, os gols e o confronto direto", OneOf(&[List(&Choice(TIEBREAKS)), WEIGHED_TIEBREAKS])),
    TIEBREAKS_THREE,
    f("final_tiebreak", "Last tie-break", "Último desempate", "When the others run out: the order of the grounds and clubs in the database", "Quando os outros acabam: a ordem dos estádios e clubes na base", Fixed),
    f("tiebreak_matches", "Deciding match at a cut", "Jogo de desempate num corte", "Clubs tied between going up or down and staying play one more match", "Clubes empatados entre subir ou cair e ficar jogam mais uma vez", Switch(1)),
    f("tiebreak_match", "Deciding match", "Jogo de desempate", "Clubs tied for a decisive place play one more match", "Clubes empatados numa posição decisiva jogam mais uma vez", Switch(1)),
    f("promotion", "Promotion and relegation", "Acesso e rebaixamento", "The four bands of the table", "As quatro faixas da tabela", Group(PROMOTION)),
    f("keeps_size", "Each group keeps its size", "Cada grupo mantém o tamanho", "One more goes down from a group, or from a league beside others, for each club that comes to it from above, and one fewer for each that goes up from it; a club comes to the group of the club nearest to its ground. \"Relegated\" is the number when as many come as go up", "Cai um a mais de um grupo, ou de uma liga ao lado de outras, para cada clube que vem de cima para ele, e um a menos para cada um que sobe dele; o clube vem para o grupo do clube mais perto do estádio dele. \"Rebaixados\" é o número quando vêm tantos quantos sobem", Bool),
    f("league_above", "League above", "Liga de cima", "Where the promoted go", "Para onde vão os que sobem", COMP_OR_REF).null("None: this is the top", "Nenhuma: esta é a de cima"),
    f("league_below", "League below", "Liga de baixo", "Where the relegated go", "Para onde vão os que caem", COMP_OR_REF).null("None", "Nenhuma"),
    f("league_below_if", "League below only if", "Liga de baixo só se", "The condition for the league below", "A condição para a liga de baixo", Choice(&[("nation.extra_division", "The nation has the extra division", "O país tem a divisão extra")])),
    f("match_category", "Kind of match", "Tipo de jogo", "How the matches count in the records", "Como os jogos contam nos registros", Code(MATCH_CATEGORIES)),
    f("club_type", "Who plays", "Quem joga", "Clubs of one nation, of several, or national teams", "Clubes de um país, de vários, ou seleções", Code(CLUB_TYPES)),
    f("club_sides", "Played by clubs", "Jogada por clubes", "Clubs, not national teams", "Clubes, não seleções", Switch(1)),
    f("comp_type", "Record in the game", "Registro no jogo", "Kept as a cup or as a league", "Guardada como copa ou como liga", Code(&[(1, "Cup", "Copa"), (2, "League", "Liga")])),
    f("bench", "Substitutes on the bench", "Reservas no banco", "How many players sit on the bench", "Quantos jogadores ficam no banco", OF_THE_NATION),
    f("subs", "Substitutions", "Substituições", "How many players may come on", "Quantos jogadores podem entrar", OF_THE_NATION),
    f("final_bench", "Bench in the final", "Banco na final", "How many players sit on the bench in the final", "Quantos jogadores ficam no banco na final", Int(0, 9)),
    f("final_subs", "Substitutions in the final", "Substituições na final", "How many players may come on in the final", "Quantos jogadores podem entrar na final", Int(0, 9)),
    f("fixed_numbers", "Fixed shirt numbers", "Numeração fixa", "Each player keeps his number, with a list handed in before the first round", "Cada jogador mantém o número, com a lista entregue antes da 1ª rodada", Switch(2)),
    f("bits", "Marks of the table", "Marcas da tabela", "What the first places mean and how the fixture list is made", "O que as primeiras posições valem e como a lista de jogos é feita", Bits(LEAGUE_FLAGS)),
    f("word_ab", "In a draw", "No empate", "Extra time and penalties in league matches", "Prorrogação e pênaltis nos jogos da liga", Bits(MATCH_RULES)),
    f("word_db", "Draw of the rounds", "Sorteio das rodadas", "Rules for the home side of each match", "Regras para o mando de cada jogo", Bits(DRAW_RULES)),
    f("games_per_club", "Matches per club", "Jogos por clube", "Set when it does not follow from clubs and legs", "Definido quando não sai de clubes e turnos", Int(-1, 99)).null("From clubs and legs", "De clubes e turnos"),
    f("round_count", "Rounds", "Rodadas", "Set when it does not follow from clubs and legs", "Definido quando não sai de clubes e turnos", Int(0, 99)),
    f("stage_id", "Name of the main stage", "Nome da fase principal", "Shown next to the competition's name", "Aparece ao lado do nome da competição", Code(STAGE_NAMES)),
    f("start", "Start", "Início", "The day the edition opens", "O dia em que a edição abre", Group(DAY)),
    f("constructor_defaults", "Left at the default", "Deixados no padrão", "The fields the original leaves at the default", "Os campos que o original deixa no padrão", Fixed),
    f("fields", "Other fields", "Outros campos", "Fields of the original without a name yet", "Campos do original ainda sem nome", Fixed),
    f("extra", "Kept as it came", "Guardado como veio", "Values without a field yet", "Valores ainda sem campo", Fixed),
];

/// What the keys of a map are: divisions and competitions by their ids, years, days of the year's end, rounds of a cup by
/// their places in the list, from 0.
pub const BY_DIVISION: Text2 = ("Division", "Divisão");
pub const BY_COMPETITION: Text2 = ("Competition", "Competição");
pub const BY_NATION_NAME: Text2 = ("Nation", "País");
pub const BY_YEAR: Text2 = ("Year", "Ano");
pub const BY_DAY: Text2 = ("Case", "Caso");
pub const BY_ROUND: Text2 = ("Round", "Rodada");

/// The tie-breaks of a table when the cards have weights of their own.
static WEIGHED_TIEBREAKS: Kind = List(&OneOf(&[Choice(TIEBREAKS), Group(&[
    f("by", "By", "Por", "The cards of the club in the table", "Os cartões do clube na tabela", Choice(&[("fewest_cards", "Fewest cards", "Menos cartões")])).always(),
    f("yellow", "Yellow card", "Cartão amarelo", "What a yellow card weighs; without it, 1", "Quanto pesa um cartão amarelo; sem isso, 1", Int(0, 99)),
    f("red", "Red card", "Cartão vermelho", "What a red card weighs, or two yellow ones in a match; without it, 3", "Quanto pesa um cartão vermelho, ou dois amarelos num jogo; sem isso, 3", Int(0, 99)),
])]));

/// Of the table of a league or of a stage.
static TIEBREAKS_THREE: Field = f("tiebreaks_three", "Tie-breaks among three or more", "Desempates entre três ou mais", "Another order when three clubs or more are level on points; once it leaves two of them, the other list holds for the two, from its beginning. Brazil's head to head, which is only between two clubs, is in the first list and not in this one",
    "Outra ordem quando três clubes ou mais empatam em pontos; quando ela deixa só dois empatados, para os dois vale a primeira lista, desde o começo. O confronto direto do Brasil, que só vale entre dois clubes, fica na primeira lista e não nesta", OneOf(&[List(&Choice(TIEBREAKS)), WEIGHED_TIEBREAKS]));

/// How far two clubs have to be level for a match to decide between them.
static LEVEL_ON: Kind = OneOf(&[Choice(&[("all", "On every tie-break but the lots", "Em todos os desempates, menos o sorteio"), ("points", "On points alone", "Só em pontos")]), Choice(TIEBREAKS)]);

/// A ranking of clubs by points.
static RANKING: &[Field] = &[
    f("clubs", "Clubs", "Clubes", "Each one with its points; a club that is not here comes after them, by its reputation", "Cada um com os pontos dele; o clube que não está aqui vem depois deles, pela reputação", List(&Group(&[
        f("club", "Club", "Clube", "The club, or only its name in the database", "O clube, ou só o nome dele na base", CLUB_OR_NAME).always(),
        f("points", "Points", "Pontos", "The ones of all the seasons it counts, a whole number in any scale: 144500 for 144.500", "Os de todas as temporadas que ele conta, um número inteiro em qualquer escala: 144500 para 144,500", Int(0, 1_000_000_000)).always(),
    ]))).always(),
    f("seasons", "Seasons", "Temporadas", "How many seasons the points are of; without it, 5", "De quantas temporadas são os pontos; sem isso, 5", Int(1, 20)),
];

/// What puts clubs in the order the pots are cut from, or the entrants in the one of a `deal`.
static SORT: Kind = Choice(&[
    ("class", "Class", "Classe"),
    ("reputation", "Reputation", "Reputação"),
    ("ranking", "The ranking (\"Ranking of clubs\")", "O ranking (\"Ranking de clubes\")"),
    ("strength", "Strength", "Força"),
    ("position", "Last season's place", "Posição na última temporada"),
    ("last_season", "Last season's division and place", "Divisão e posição na última temporada"),
    ("latitude", "From south to north", "De sul para norte"),
    ("longitude", "From west to east", "De oeste para leste"),
    ("drawn", "Drawn", "Sorteada"),
]);

/// Who does not come together in a draw, and how many of a confederation may.
const APART: Field = f("apart", "Kept apart", "Separados", "Clubs of the same nation, state, group or confederation do not come together, while there is a way", "Clubes do mesmo país, estado, grupo ou confederação não ficam juntos, enquanto há como", SAME);
const HALVES: Field = f("halves", "In opposite halves", "Em lados opostos da chave", "Clubs of the same nation, state, group or confederation are drawn into opposite halves of the bracket, while there is a way, and only meet in the final",
    "Clubes do mesmo país, estado, grupo ou confederação são sorteados em lados opostos da chave, enquanto há como, e só se enfrentam na final", SAME);
const SAME: Kind = List(&Choice(&[
    ("nation", "Of the same nation", "Do mesmo país"),
    ("state", "Of the same state league, at any level", "Do mesmo campeonato estadual, em qualquer divisão"),
    ("group", "Of the last table they were in", "Da última tabela em que estavam"),
    ("confederation", "Of the same confederation, but for as many as the next field says", "Da mesma confederação, menos os que o campo seguinte deixa"),
]));
const MOST: Field = f("most", "Of a confederation, at most", "De uma confederação, no máximo", "How many of each confederation may be together", "Quantos de cada confederação podem ficar juntos", Group(&[
    f("uefa", "UEFA", "UEFA", "How many of Europe may be together", "Quantos da Europa podem ficar juntos", Int(1, 32)),
    f("conmebol", "CONMEBOL", "CONMEBOL", "How many of South America may be together", "Quantos da América do Sul podem ficar juntos", Int(1, 32)),
    f("concacaf", "CONCACAF", "CONCACAF", "How many of North America may be together", "Quantos da América do Norte podem ficar juntos", Int(1, 32)),
    f("caf", "CAF", "CAF", "How many of Africa may be together", "Quantos da África podem ficar juntos", Int(1, 32)),
    f("afc", "AFC", "AFC", "How many of Asia may be together", "Quantos da Ásia podem ficar juntos", Int(1, 32)),
    f("ofc", "OFC", "OFC", "How many of Oceania may be together", "Quantos da Oceania podem ficar juntos", Int(1, 32)),
    f("default", "The others", "As outras", "How many of any other may be together; without it, one", "Quantos de qualquer outra podem ficar juntos; sem isso, um", Int(1, 32)),
]));

/// Who meets whom in a table where it is not everyone (`pairs`).
static OPPONENTS: &[Field] = &[
    f("pots", "Pots", "Potes", "The clubs in so many equal pots, by the order; without them, one", "Os clubes em tantos potes iguais, pela ordem; sem isso, um", Int(1, 64)),
    f("groups", "Groups in the table", "Grupos na tabela", "The table is one, and each club is drawn into one of so many groups, whose places count (group:1:1)", "A tabela é uma só, e cada clube é sorteado num destes grupos, em que as posições contam (group:1:1)", Int(2, 32)),
    f("sort", "Order of the pots", "Ordem dos potes", "What puts the clubs in order for the pots, or for the draw of the groups, one of the best to each; without it, the order they come in, and the groups take them as they come", "O que põe os clubes em ordem para os potes, ou para o sorteio dos grupos, um dos melhores para cada; sem isso, a ordem em que vêm, e os grupos os levam como vêm", SORT),
    f("against", "Against", "Contra", "Whom a club of a group meets", "Quem um clube de um grupo enfrenta", Choice(&[("other_groups", "The clubs of all the other groups", "Os clubes de todos os outros grupos"), ("next_group", "Those of the group beside it: 1 and 2, 3 and 4", "Os do grupo ao lado: 1 e 2, 3 e 4")])),
    f("matrix", "Matches against each", "Jogos contra cada um", "One line for each pot or group: how many matches against each one", "Uma linha por pote ou grupo: quantos jogos contra cada um", List(&List(&Int(0, 64)))),
    APART, MOST,
    f("twice", "Home and away", "Em casa e fora", "Each match is played again, after all the others, at the other club's ground", "Cada jogo se repete, depois de todos os outros, no campo do outro clube", Bool),
    f("of_a_nation", "Opponents of one nation, at most", "Adversários de um país, no máximo", "How many opponents of one other nation, while there is a way", "Quantos adversários de um mesmo outro país, enquanto há como", Int(1, 8)),
    f("guests", "Always away", "Sempre fora", "The last so many clubs, in the order they come in, play all the others away", "Os últimos tantos clubes, na ordem em que vêm, jogam contra todos os outros fora de casa", Int(1, 63)),
];
const OPPONENTS_FIELD: Field = f("opponents", "Who meets whom", "Quem enfrenta quem", "When a club does not play all the others: only so many of each pot, or only the other groups", "Quando um clube não joga contra todos: só tantos de cada pote, ou só os outros grupos", Group(OPPONENTS));

/// A place counted by the league's own rules (`rules.promotion`).
pub static OF_THE_RULES: &[Word] = &[
    ("direct", "The ones that go up", "Os que sobem"),
    ("playoff_up", "The ones of the promotion play-off", "Os do play-off do acesso"),
    ("playoff_down", "The ones of the relegation play-off", "Os do play-off da permanência"),
    ("relegated", "The relegated", "Os rebaixados"),
];

/// The colours of the lines, by their names (`table_view::rgb`).
pub static COLOURS: &[Word] = &[
    ("gold", "Gold", "Dourado"),
    ("blue", "Blue", "Azul"),
    ("cyan", "Cyan", "Ciano"),
    ("green", "Green", "Verde"),
    ("lime", "Lime", "Verde-limão"),
    ("yellow", "Yellow", "Amarelo"),
    ("orange", "Orange", "Laranja"),
    ("red", "Red", "Vermelho"),
    ("purple", "Purple", "Roxo"),
    ("grey", "Grey", "Cinza"),
    ("white", "White", "Branco"),
];

/// As many places as the table of the country gives in a continental cup (`entrants::given_by_the_table`).
pub static IN_A_CUP: &[Field] = &[
    f("cup", "Cup", "Copa", "As many places as the table gives in it, from the lines above down: the cup's own file says which, by the ranking of the country", "Quantas vagas a tabela dá nela, das linhas de cima para baixo: quem diz quais são é o arquivo da copa, pelo ranking do país", Comp).always(),
    f("round", "Enters in", "Entra em", "Only the ones that come into it in this round, from 1", "Só as que entram nela nesta fase, a partir de 1", Int(1, 32)),
];

/// A band of a table on the screen: so many places after the one before it, with a line under them.
pub static LINE: &[Field] = &[
    f("places", "Places", "Posições", "How many places it has, after the ones of the line before it: a number, the count of the league's own rules, or the places the table gives in a cup, which it follows when they change",
        "Quantas posições ela tem, depois das da linha anterior: um número, a conta das regras da própria liga, ou as vagas que a tabela dá numa copa, que ela acompanha quando mudam", OneOf(&[Int(0, 64), Choice(OF_THE_RULES), Group(IN_A_CUP)])).always().first("1"),
    f("name", "Name", "Nome", "What the places give, for the row of names under the table", "O que as posições dão, para a linha de nomes embaixo da tabela", TEXT_IN_TWO),
    f("mark", "Letters", "Letras", "Up to three, beside the club from the day no result takes it out of these places", "Até três, ao lado do clube desde o dia em que nenhum resultado o tira destas posições", TEXT_IN_TWO),
    f("always", "Letters from the first day", "Letras desde o primeiro dia", "Beside the clubs that are in these places now, decided or not", "Ao lado dos clubes que estão nestas posições agora, decidido ou não", Bool),
    f("color", "Colour", "Cor", "Of the button with the place of each club, and of the line", "Do botão com a posição de cada clube, e da linha", Choice(COLOURS)),
    f("line", "Line", "Linha", "Between these places and the next ones", "Entre estas posições e as seguintes", Choice(&[("dashed", "Dashed, as the game's", "Tracejada, como a do jogo"), ("solid", "Solid", "Cheia"), ("none", "None", "Nenhuma")])),
    f("from", "Counted from", "Contada a partir", "From the first place down, or from the last one up", "Da primeira posição para baixo, ou da última para cima", Choice(&[("bottom", "The last place", "Da última posição"), ("top", "The first place", "Da primeira posição")])),
];
static LINES: Field = f("lines", "Lines of the table", "Linhas da tabela", "What the places give, from the first one down: champion, continental cups, play-off, relegation, each with its line, colour, letters and name. Only for the screen: who goes up and down is in the rules; an empty list draws none",
    "O que as posições dão, da primeira para baixo: campeão, copas continentais, play-off, rebaixamento, cada uma com a sua linha, cor, letras e nome. Só para a tela: quem sobe e quem cai está nas regras; a lista vazia não desenha nenhuma", List(&Group(LINE)));

/// The columns a table may show, in the game's order; the difference is not one of the game's.
pub static COLUMNS: &[Word] = &[
    ("played", "Played", "Jogos"),
    ("won", "Won", "Vitórias"),
    ("drawn", "Drawn", "Empates"),
    ("lost", "Lost", "Derrotas"),
    ("for", "Goals for", "Gols marcados"),
    ("against", "Goals against", "Gols sofridos"),
    ("difference", "Goal difference", "Saldo de gols"),
    ("points", "Points", "Pontos"),
];

/// How the Table tab shows a table, or the groups of a stage.
pub static SHOW_FIELDS: &[Field] = &[
    f("groups", "Groups", "Grupos", "What the screen of a stage with groups opens on; its list of groups goes to any of them, and to all", "Em que a tela de uma fase de grupos abre; a lista de grupos dela leva a qualquer um, e a todos", Choice(&[
        ("one", "One group, with its matches when they fit", "Um grupo, com os jogos dele quando cabem"),
        ("together", "All of them, one under the other", "Todos, um embaixo do outro"),
        ("side_by_side", "All of them, two in each row, with the columns that fit", "Todos, dois em cada linha, com as colunas que cabem"),
    ])),
    f("per_page", "Groups on a page", "Grupos por página", "Of the screen with all of them, at the most; without it, as many as the screen takes", "Na tela com todos, no máximo; sem isto, quantos a tela aguenta", Int(1, 16)),
    f("gap", "Empty row between groups", "Linha vazia entre os grupos", "On when it is not said", "Ligada quando não se diz", Bool),
    f("headings", "Name and headings", "Nome e cabeçalhos", "Where the headings of the columns are", "Onde ficam os cabeçalhos das colunas", Choice(&[
        ("each", "Each group with its own, in the row of its name", "Cada grupo com os seus, na linha do nome dele"),
        ("once", "Once, at the top", "Uma vez só, no alto"),
    ])),
    f("columns", "Columns", "Colunas", "Which ones, in this order; without it, the game's seven", "Quais, nesta ordem; sem isto, as sete do jogo", List(&Choice(COLUMNS))),
    f("legend", "Names of the lines", "Nomes das linhas", "A row under the table with the name of each line in its colour", "Uma linha embaixo da tabela com o nome de cada linha na cor dela", Bool),
];
static SHOW: Field = f("show", "How it is shown", "Como aparece", "Whether it opens on one group or on all of them, the columns, the names of the lines. Only for the screen", "Se abre num grupo ou em todos, as colunas, os nomes das linhas. Só para a tela", Group(SHOW_FIELDS));

pub static TABLE: &[Field] = &[
    f("clubs", "Clubs", "Clubes", "How many clubs take part; by year when it changes", "Quantos clubes participam; por ano quando muda", OneOf(&[Int(2, 1024), Map(BY_YEAR, &Int(2, 1024))])).null("As many as enter", "Quantos entrarem"),
    f("clubs_allowed", "Limits", "Limites", "The fewest and the most clubs the edition may have", "O mínimo e o máximo de clubes da edição", Tuple(&[
        f("min", "At least", "Pelo menos", "The fewest clubs", "O mínimo de clubes", Int(2, 1024)),
        f("max", "At most", "No máximo", "The most clubs", "O máximo de clubes", Int(2, 1024)),
    ])),
    f("division", "Division", "Divisão", "The clubs of this division of the database take part", "Participam os clubes desta divisão da base", OneOf(&[Comp, Fixed])),
    f("section", "Section", "Seção", "Only the clubs of this section of the division are in the table; the other sections are stages of the league", "Só os clubes desta seção da divisão estão na tabela; as outras seções são fases da liga", COMP_OR_REF),
    f("b_teams", "B teams", "Times B", "What becomes of the B teams in the places that go up", "O que acontece com os times B nas posições que sobem", Choice(&[("barred", "The place goes to the next club", "A vaga passa para o clube seguinte")])),
    f("order", "Order before the first round", "Ordem antes da 1ª rodada", "What puts the clubs in the table; the fixtures follow it", "O que põe os clubes na tabela; os jogos saem dela", Choice(&[
        ("reputation", "Reputation", "Reputação"),
        ("ranking", "The ranking (\"Ranking of clubs\")", "O ranking (\"Ranking de clubes\")"),
        ("strength", "Strength", "Força"),
        ("last_season", "Last season: the division, then the place", "Última temporada: a divisão, depois a posição"),
        ("latitude", "Latitude, from the south", "Latitude, a partir do sul"),
        ("longitude", "Longitude, from the west", "Longitude, a partir do oeste"),
        ("drawn", "Drawn", "Sorteada"),
    ])),
    f("shuffle_best", "Shuffle the best", "Embaralhar os melhores", "How many of the best are drawn among themselves", "Quantos dos melhores são sorteados entre si", Int(0, 256)),
    f("predicted", "Expected places", "Posições esperadas", "The place the press expects of each club of the parallel tables together, from the best reputation down", "A posição que a imprensa espera de cada clube das tabelas paralelas juntas, da maior reputação para a menor", List(&Int(1, 255))),
    f("clubs_per", "Counted per", "Contados por", "What the number of clubs refers to", "A que se refere o número de clubes", Choice(&[("group", "Group", "Grupo"), ("zone", "Zone", "Zona"), ("section", "Section", "Seção"), ("division", "Division", "Divisão")])),
    f("club_field", "Division of the club", "Divisão do clube", "Which division of each club decides", "Qual divisão de cada clube decide", Choice(&[
        ("reserve_division", "The second one (state league)", "A segunda (estadual)"),
        ("0x60", "The second one, as converted", "A segunda, como convertida"),
        ("0x57", "The main one, as converted", "A principal, como convertida"),
    ])),
    OPPONENTS_FIELD,
    f("fill_from", "Filled from", "Completada por", "Where the missing clubs come from, in order", "De onde vêm os clubes que faltam, em ordem", List(&Comp)),
    f("surplus_to", "Surplus goes to", "Excedentes vão para", "Where the clubs beyond the number go", "Para onde vão os clubes além do número", COMP_OR_REF).null("Nowhere", "Lugar nenhum"),
    f("prize_mode", "Prizes", "Prêmios", "How the prize money is paid", "Como o prêmio é pago", Code(PRIZE_MODES)),
    f("prize_share", "Prize share", "Cota do prêmio", "The last gets one share, the next two, and so on up to the first", "O último leva uma cota, o seguinte duas, e assim até o 1º", Money).null("None", "Nenhuma"),
    f("prize_fund", "Prize fund", "Fundo de prêmios", "The money shared among the rounds", "O dinheiro dividido entre as fases", Money),
    PLACE_PRIZES,
    f("tv", "Television", "Televisão", "Paid to each club every season, or by the division the club came from", "Pago a cada clube por temporada, ou pela divisão de onde o clube veio", OneOf(&[Money, Map(BY_DIVISION, &Money)])).null("None", "Nenhuma"),
    f("tv_until_1999", "Television until 1999", "Televisão até 1999", "The amount before the 2000 season", "O valor antes da temporada 2000", Money).null("None", "Nenhuma"),
    f("tv_after_turnover", "Television after the turnover", "Televisão depois da virada", "The amount from the second season on", "O valor a partir da segunda temporada", Money),
    f("match_prize", "Prize per match", "Prêmio por jogo", "Paid for each result", "Pago por resultado", Group(&[
        f("win", "Win", "Vitória", "Paid to the winner", "Pago ao vencedor", Money),
        f("draw", "Draw", "Empate", "Paid in a draw", "Pago no empate", Money),
        f("loss", "Defeat", "Derrota", "Paid to the loser", "Pago ao perdedor", Money),
        f("each_side_on_draw", "To each side in a draw", "A cada lado no empate", "Both sides receive the amount of the draw", "Os dois lados recebem o valor do empate", Bool),
        f("stage", "Stage", "Fase", "In which stage it is paid", "Em que fase é pago", Choice(&[("groups", "The groups", "Os grupos"), ("table", "The main table", "A tabela principal")])),
        f("source", "Source", "Origem", "Where it is in the original", "Onde está no original", Fixed),
    ])),
    f("zones", "The game's four lines", "As quatro linhas do jogo", "Only for the screen: how many places have a line under them and a letter beside the club, whatever the table gives; the lines of the table take their place", "Só para a tela: quantas posições levam uma linha e uma letra ao lado do clube, seja o que for que a tabela dá; as linhas da tabela ficam no lugar delas", OneOf(&[Group(PROMOTION), Tuple(PROMOTION)])),
    LINES, SHOW,
    f("screen", "Table screen", "Tela da tabela", "How the Table tab shows the competition", "Como a aba Tabela mostra a competição", Choice(&[
        ("overall", "Each table by itself", "Cada tabela separada"),
        ("groups", "All the groups, one after the other", "Todos os grupos, um depois do outro"),
        ("stages", "The stage being played, without the table in the chooser", "A fase em andamento, sem a tabela no seletor"),
        ("geral", "Each table by itself", "Cada tabela separada"),
        ("fases", "The stage being played, without the table in the chooser", "A fase em andamento, sem a tabela no seletor"),
    ])),
    f("sum_of", "Sum of", "Soma de", "The table has no matches of its own: it counts the ones of these leagues, with its clubs in them, and is over when they are", "A tabela não tem jogos próprios: conta os destas ligas, com os clubes dela, e acaba quando elas acabam", List(&Comp)),
    f("stage_menu", "Chooser shared with", "Seletor junto com", "Other competitions that go into the chooser of stages of this one, and out of the menus", "Outras competições que entram no seletor de fases desta, e saem dos menus", List(&Comp)),
    f("label", "Name of the table", "Nome da tabela", "Shown next to the competition's name", "Aparece ao lado do nome da competição", NAME_OF_STAGE),
    f("labels", "Names of the tables", "Nomes das tabelas", "When the clubs start the season in parallel tables: their stage, and each of them, the league's own first", "Quando os clubes começam a temporada em tabelas paralelas: a fase delas, e cada uma, a da própria liga primeiro", Group(LABELS)),
    f("clubs_note", "Note on the clubs", "Nota sobre os clubes", "Note of whoever made the file", "Nota de quem fez o arquivo", Fixed),
    f("tv_note", "Note on television", "Nota sobre a televisão", "Note of whoever made the file", "Nota de quem fez o arquivo", Fixed),
    f("tv_by_origin", "Television by origin", "Televisão por origem", "The amounts by the division a club came from", "Os valores pela divisão de onde o clube veio", Fixed),
    f("note", "Note", "Nota", "Note of whoever made the file", "Nota de quem fez o arquivo", Fixed),
    f("extra", "Kept as it came", "Guardado como veio", "Values without a field yet", "Valores ainda sem campo", Fixed),
];

// ------------------------------------------------------------------------------------------------ calendar

/// The days about Easter Sunday a round may go to: these, or any other counted from it ("easter+10").
static AT_EASTER: Kind = OneOf(&[Choice(EASTER_DAYS), RoundDate]);
static EASTER_DAYS: &[Word] = &[
    ("easter-3", "Maundy Thursday", "Quinta-feira Santa"),
    ("easter-2", "Good Friday", "Sexta-feira Santa"),
    ("easter-1", "Holy Saturday", "Sábado de Aleluia"),
    ("easter", "Easter Sunday", "Domingo de Páscoa"),
    ("easter+1", "Easter Monday", "Segunda-feira de Páscoa"),
    ("easter+2", "Tuesday after Easter", "Terça-feira depois da Páscoa"),
];

/// A day and the weekday it moves to.
pub static DAY: &[Field] = &[
    f("date", "Date", "Data", "Day and month, or the days from Easter Sunday", "Dia e mês, ou os dias desde o domingo de Páscoa", RoundDate).always(),
    f("year", "Year", "Ano", "Counted from the year the competition starts", "Contado do ano em que a competição começa", Code(ROUND_YEARS)),
    f("weekday", "Weekday", "Dia da semana", "The date moves to the nearest such day", "A data vai para o dia desses mais próximo", Choice(WEEKDAYS)).null("The date as it is", "A data como está"),
];

/// Where a match is played, by the number of the original or in words.
const GROUND: Kind = OneOf(&[Code(VENUES), GROUNDS]);

const VENUE: Field = f("venue", "Stadium", "Estádio certo", "One stadium for the whole round, whatever the ground above says", "Um estádio só para a rodada inteira, seja qual for o campo acima", Group(NAMED_GROUND));

/// A match of a round moved to another day for television.
pub static TV: &[Field] = &[
    f("weekday", "Weekday", "Dia da semana", "The day the match moves to", "O dia para onde vai o jogo", Choice(WEEKDAYS)).always(),
    f("slot", "Time", "Horário", "Morning, afternoon or evening", "Manhã, tarde ou noite", Choice(SLOTS)).always(),
    f("matches", "Broadcast", "Transmissão", "What television pays the clubs for the match; a fifth or a tenth of it in the less developed nations", "O que a televisão paga aos clubes pelo jogo; um quinto ou um décimo nos países menos desenvolvidos", Code(BROADCASTS)).always(),
    f("match", "Match", "Jogo", "Which match of the round it is", "Qual jogo da rodada é", Nth(0, 7)),
    f("value", "Ground", "Estádio", "Where it is played", "Onde é jogado", GROUND),
    f("round", "Round", "Rodada", "Which round it is", "Qual rodada é", Nth(0, 63)),
];

pub static LEAGUE_ROUND: &[Field] = &[
    f("date", "Date", "Data", "Day and month, or the days from Easter Sunday", "Dia e mês, ou os dias desde o domingo de Páscoa", RoundDate).always(),
    f("year", "Year", "Ano", "Counted from the year the competition starts", "Contado do ano em que a competição começa", Code(ROUND_YEARS)).always(),
    f("weekday", "Weekday", "Dia da semana", "The date moves to the nearest such day", "A data vai para o dia desses mais próximo", Choice(WEEKDAYS)).null("The date as it is", "A data como está").always(),
    f("slot", "Time", "Horário", "Morning, afternoon or evening", "Manhã, tarde ou noite", Choice(SLOTS)).always(),
    f("tv", "Moved for television", "Mudados pela televisão", "Each line moves one match of the round, drawn by the reputation of the clubs", "Cada linha muda um jogo da rodada, sorteado pela reputação dos clubes", List(&Group(TV))).always(),
    f("at_easter", "Near Easter", "Perto da Páscoa", "When its day is less than four days from Easter Sunday the round is played on these days instead: one round on each", "Quando o dia dela fica a menos de quatro dias do domingo de Páscoa, a rodada é jogada nestes dias: uma rodada em cada", OneOf(&[AT_EASTER, List(&AT_EASTER)])),
    f("only_at_easter", "Only near Easter", "Só perto da Páscoa", "The round is there only in the seasons its day is less than four days from Easter Sunday", "A rodada só existe nas temporadas em que o dia dela fica a menos de quatro dias do domingo de Páscoa", Bool),
    f("value", "Ground", "Estádio", "Where the matches are played", "Onde os jogos são jogados", GROUND),
    VENUE,
    f("matches", "Broadcast", "Transmissão", "What television pays the clubs for the match; a fifth or a tenth of it in the less developed nations", "O que a televisão paga aos clubes pelo jogo; um quinto ou um décimo nos países menos desenvolvidos", Code(BROADCASTS)),
    f("round", "Round", "Rodada", "Which round it is", "Qual rodada é", Nth(0, 63)),
    f("match", "Match", "Jogo", "Which match of the round it is", "Qual jogo da rodada é", Nth(0, 7)),
];

pub static CHRISTMAS: &[Field] = &[
    f("reference", "Round that is looked at", "Rodada observada", "The day this round falls on chooses the case: the last one of the list above", "O dia em que esta rodada cai escolhe o caso: a última da lista acima", Nth(0, 99)),
    f("adjust", "Days taken off", "Dias descontados", "Days from the 1st of December, less this number, give the case from 0 to 6", "Os dias desde 1º de dezembro, menos este número, dão o caso de 0 a 6", Int(0, 31)),
    f("mode", "Special rule", "Regra especial", "Another way to choose the case", "Outro modo de escolher o caso", Choice(&[("irish_christmas_midweek", "Christmas in midweek (Ireland)", "Natal no meio da semana (Irlanda)")])),
    f("cases", "Cases", "Casos", "The rounds of the year's end for each case", "As rodadas do fim do ano em cada caso", Map(BY_DAY, &List(&Group(LEAGUE_ROUND)))),
    f("after_christmas_at", "Rounds go on at", "Rodadas seguem na", "The round the rest of the calendar starts from", "A rodada em que o resto do calendário começa", Nth(0, 99)),
    f("rule", "Rule", "Regra", "How the case is worked out", "Como o caso é calculado", Fixed),
    f("test", "Test of the original", "Teste do original", "What the original checks", "O que o original confere", Fixed),
    f("error_box", "Error of the original", "Erro do original", "How the original reports a wrong case", "Como o original acusa um caso errado", Fixed),
    f("error_row", "Line of the original", "Linha do original", "The line of the original's error", "A linha do erro do original", Fixed),
    f("extra", "Kept as it came", "Guardado como veio", "Values without a field yet", "Valores ainda sem campo", Fixed),
];

/// The three parts of a list of rounds.
pub static ROUND_LISTS: &[Field] = &[
    f("rounds", "Rounds", "Rodadas", "The rounds up to the year's end, or all of them", "As rodadas até o fim do ano, ou todas", List(&Group(LEAGUE_ROUND))),
    f("christmas", "Rounds at the year's end", "Rodadas do fim do ano", "Rounds that change with the day Christmas falls on", "Rodadas que mudam com o dia em que cai o Natal", Group(CHRISTMAS)),
    f("after_christmas", "Rounds after the year's end", "Rodadas depois do fim do ano", "The rounds that follow", "As rodadas que vêm depois", List(&Group(LEAGUE_ROUND))),
];

pub static CALENDAR: &[Field] = &[
    f("rounds", "Rounds", "Rodadas", "The rounds up to the year's end, or all of them", "As rodadas até o fim do ano, ou todas", List(&Group(LEAGUE_ROUND))),
    f("christmas", "Rounds at the year's end", "Rodadas do fim do ano", "Rounds that change with the day Christmas falls on", "Rodadas que mudam com o dia em que cai o Natal", Group(CHRISTMAS)).null("None", "Nenhuma"),
    f("after_christmas", "Rounds after the year's end", "Rodadas depois do fim do ano", "The rounds that follow", "As rodadas que vêm depois", List(&Group(LEAGUE_ROUND))),
    f("append_rounds", "Rounds added at the end", "Rodadas somadas no fim", "An option adds these rounds to the ones of the file", "Uma opção soma estas rodadas às do arquivo", List(&Group(LEAGUE_ROUND))),
    f("by_legs", "By number of legs", "Pelo número de turnos", "Another calendar for another number of legs", "Outro calendário para outro número de turnos", Map(("Legs", "Turnos"), &Group(ROUND_LISTS))),
    f("by_stage", "By stage", "Por fase", "The rounds of each stage of the original", "As rodadas de cada fase do original", Map(("Stage of the original", "Fase do original"), &List(&Group(LEAGUE_ROUND)))),
    f("segments", "Parts", "Partes", "Rounds in parts, some chosen by the days between two dates", "Rodadas em partes, algumas escolhidas pelos dias entre duas datas", List(&Group(SEGMENT))),
    f("round_fixes", "Corrected rounds", "Rodadas corrigidas", "Rounds with another date", "Rodadas com outra data", List(&Group(&[
        f("round", "Round", "Rodada", "Which round it is; 0 is the first one that is as it was", "Qual rodada é; 0 é a primeira que está como era", Nth(-1, 99)).always(),
        f("slot", "Match on television", "Jogo na televisão", "Which match of the round moved for television", "Qual jogo da rodada mudado pela televisão", Nth(0, 9)),
        f("from", "Was", "Era", "The date it had", "A data que tinha", OneOf(&[Group(LEAGUE_ROUND), Fixed])),
        f("to", "Becomes", "Passa a ser", "The date it takes", "A data que recebe", OneOf(&[Group(LEAGUE_ROUND), Fixed])),
    ]))),
    f("cycle", "Editions", "Edições", "How often the competition is played", "De quanto em quanto tempo a competição é jogada", Group(CYCLE)),
    f("setup", "Set up by", "Montada por", "The routine of the original that creates it", "A rotina do original que a cria", Fixed),
    f("extra", "Name of the table", "Nome da tabela", "The name of the stage in the original", "O nome da fase no original", OneOf(&[Code(STAGE_NAMES), Fixed])),
];

pub static CYCLE: &[Field] = &[
    f("every", "Every how many years", "A cada quantos anos", "1 is every year; more than that asks for one of the years and for the day it is set up on", "1 é todo ano; mais que isso pede um dos anos e o dia em que ela é montada", Int(1, 8)),
    f("years", "Years", "Anos", "Odd or even years", "Anos ímpares ou pares", Choice(&[("odd", "Odd", "Ímpares"), ("even", "Even", "Pares")])),
    f("first", "One of the years", "Um dos anos", "The year of any edition: the others are counted from it, to the past too", "O ano de uma edição qualquer: as outras são contadas a partir dela, para trás também", OneOf(&[Int(1990, 2100), Fixed])),
];

pub static SEGMENT: &[Field] = &[
    f("rounds", "Rounds", "Rodadas", "Rounds that always hold", "Rodadas que sempre valem", List(&Group(LEAGUE_ROUND))),
    f("choose", "Choice", "Escolha", "Two lists, chosen by the days between two dates", "Duas listas, escolhidas pelos dias entre duas datas", Group(&[
        f("mode", "By", "Por", "What chooses the list", "O que escolhe a lista", Choice(&[("days_between", "Days between two dates", "Dias entre duas datas")])),
        f("first", "First date", "Primeira data", "The first of the two dates", "A primeira das duas datas", Group(DAY)),
        f("second", "Second date", "Segunda data", "The second of the two dates", "A segunda das duas datas", Group(DAY)),
        f("below", "Fewer days than", "Menos dias que", "With fewer days the first list holds, otherwise the second", "Com menos dias vale a primeira lista, senão a segunda", Int(0, 31)),
        f("near", "Rounds when they are close", "Rodadas quando estão perto", "The list for close dates", "A lista para datas próximas", List(&Group(LEAGUE_ROUND))),
        f("far", "Rounds when they are apart", "Rodadas quando estão longe", "The list for distant dates", "A lista para datas afastadas", List(&Group(LEAGUE_ROUND))),
    ])),
];

pub static DATES: &[Field] = &[
    f("setup", "Set up on", "Montada em", "The day a cup's clubs enter and its new edition starts; without it, with the season of its nation, as a league always is", "O dia em que os clubes entram na copa e a edição nova começa; sem isso, com a temporada do país, como uma liga sempre faz", Date),
    f("draw", "Drawn on", "Sorteada em", "A cup's new edition waits for this day, with the clubs of then, and from the day above on its screen says when the draw is", "A edição nova de uma copa espera este dia, com os clubes de então, e desde o dia acima a tela dela diz quando é o sorteio", Date),
    f("start", "First match", "Primeiro jogo", "The earliest day of the first round", "O primeiro dia possível da 1ª rodada", Date),
    f("end", "Last match", "Último jogo", "The latest day of the last round", "O último dia possível da última rodada", Date),
    f("close", "Postponed until", "Adiada até", "The last day for the match of a postponed round; without it, the one of the last match", "O último dia para o jogo de uma rodada adiada; sem isso, o do último jogo", Date),
    f("year", "Year of the first match", "Ano do primeiro jogo", "Which year of the season it is in; without it, the nation's season says", "Em que ano da temporada ele fica; sem isto, quem diz é a temporada do país", Code(ROUND_YEARS)),
];

/// A day of every year; with `cycle_year`, of one year in four.
pub(super) static DAY_OFF: Kind = Group(&[
    f("date", "Day", "Dia", "Day and month", "Dia e mês", Date).always(),
    f("weekday", "Weekday", "Dia da semana", "The date moves to the nearest such day", "A data vai para o dia desses mais próximo", Choice(WEEKDAYS)).null("The date as it is", "A data como está"),
    f("cycle_year", "Only in", "Só em", "The year of the four that go from one World Cup to the next", "O ano dos quatro que vão de uma Copa do Mundo à outra", Code(CYCLE_YEARS)),
]);

pub(super) static PERIOD: Kind = Group(&[
    f("from", "From", "De", "First day", "Primeiro dia", Date).always(),
    f("to", "To", "Até", "Last day", "Último dia", Date).always(),
    f("cycle_year", "Only in", "Só em", "The year of the four that go from one World Cup to the next", "O ano dos quatro que vão de uma Copa do Mundo à outra", Code(CYCLE_YEARS)),
]);

pub static GENERATOR: &[Field] = &[
    f("weekdays", "Main days", "Dias principais", "The days of the week a round is played on", "Os dias da semana em que a rodada é jogada", List(&Choice(WEEKDAYS))),
    f("midweek", "Midweek days", "Dias de meio de semana", "Used when the main days are not enough", "Usados quando os principais não bastam", List(&Choice(WEEKDAYS))),
    f("slot", "Time", "Horário", "Morning, afternoon or evening", "Manhã, tarde ou noite", Choice(SLOTS)),
    f("legs", "Legs", "Turnos", "How many times each pair meets", "Quantas vezes cada par se enfrenta", Int(1, 8)),
    f("min_rest_days", "Rest between rounds", "Descanso entre rodadas", "The fewest days between two rounds", "O mínimo de dias entre duas rodadas", Int(0, 14)),
    f("breaks", "Breaks", "Pausas", "Periods without rounds", "Períodos sem rodadas", List(&OneOf(&[PERIOD, DAY_OFF, Choice(&[("fifa_dates", "National-team dates", "Datas de seleções")])]))),
    f("rounds", "Rounds", "Rodadas", "How many rounds; without it, the clubs and the legs say", "Quantas rodadas; sem isto, quem diz são os clubes e os turnos", Int(1, 366)),
    f("midweek_slot", "Time in midweek", "Horário no meio da semana", "The time of the rounds on the midweek days", "O horário das rodadas nos dias de meio de semana", Choice(SLOTS)),
    f("draw_days", "Days from the draw", "Dias desde o sorteio", "Days from a cup's draw to its matches", "Dias do sorteio de uma copa até os jogos", Int(1, 60)),
    f("tv", "Moved for television", "Mudados pela televisão", "Each line moves one match of every round, drawn by the reputation of the clubs", "Cada linha muda um jogo de cada rodada, sorteado pela reputação dos clubes", List(&Group(TV))),
];

static CLASH: Kind = Choice(&[("keep", "Keep the date", "Manter a data"), ("next_free_day", "Next free day", "Próximo dia livre"), ("postpone", "Postpone", "Adiar")]);

pub static CONFLICTS: &[Field] = &[
    f("national_team_dates", "National-team dates", "Datas de seleções", "What to do with a round on such a date", "O que fazer com uma rodada numa data dessas", CLASH),
    f("banned_dates", "Forbidden dates", "Datas proibidas", "What to do with a round on a date the nation forbids", "O que fazer com uma rodada numa data proibida no país", CLASH),
];

// ------------------------------------------------------------------------------------------------ stages

/// The bench of a competition: a number of its own, or the one of its nation (`country`).
static OF_THE_NATION: Kind = OneOf(&[Int(0, 9), Choice(&[(crate::country::NATION, "The same as the country", "O mesmo do país")])]);
static PARENT: Kind = Choice(&[("parent", "The same as the competition", "O mesmo da competição")]);

pub static LABELS: &[Field] = &[
    f("stage", "Stage", "Fase", "The name of the stage on the screens and in the news; its groups come together under it", "O nome da fase nas telas e nas notícias; os grupos dela aparecem juntos sob ele", TEXT_IN_TWO),
    f("gender", "Gender of the name", "Gênero do nome", "For \"o\" or \"a\" before the name, in the languages that have them", "Para o \"o\" ou \"a\" antes do nome: o Quadrangular, a Taça Rio", GENDER),
    f("groups", "Groups", "Grupos", "The name of each group, the first one's first", "O nome de cada grupo, a partir do primeiro", List(&TEXT_IN_TWO)),
];

/// A name of the game's by its number, or one in words.
static NAME_OF_STAGE: Kind = OneOf(&[Code(STAGE_NAMES), TEXT_IN_TWO]);

/// One tie of the fixed match days of a round.
pub static MATCH_DAY: &[Field] = &[
    f("slot", "Match", "Jogo", "Which match of the round", "Qual jogo da rodada", Nth(0, 7)).always(),
    f("weekday", "Weekday", "Dia da semana", "The day it is played; only the end of the list has none", "O dia em que é jogado; só o fim da lista não tem", Choice(WEEKDAYS)).null("None", "Nenhum").always(),
    f("time", "Time", "Horário", "Morning, afternoon or evening; only the end of the list has none", "Manhã, tarde ou noite; só o fim da lista não tem", Choice(SLOTS)).null("None", "Nenhum").always(),
    f("code", "Broadcast", "Transmissão", "What television pays the clubs for the match", "O que a televisão paga aos clubes pelo jogo", Code(DAY_BROADCASTS)).always(),
    f("venue", "Ground", "Estádio", "Where it is played", "Onde é jogado", OneOf(&[Code(VENUES), GROUNDS, Group(NAMED_GROUND)])).always(),
];

pub static MATCH_DATE: &[Field] = &[
    f("date", "Date", "Data", "Day and month, or the days from Easter Sunday", "Dia e mês, ou os dias desde o domingo de Páscoa", RoundDate).always(),
    f("year", "Year", "Ano", "Counted from the year the competition starts", "Contado do ano em que a competição começa", Code(ROUND_YEARS)).always(),
    f("weekday", "Weekday", "Dia da semana", "The date moves to the nearest such day", "A data vai para o dia desses mais próximo", Choice(WEEKDAYS)).null("The date as it is", "A data como está").always(),
    f("slot", "Time", "Horário", "Morning, afternoon or evening", "Manhã, tarde ou noite", Choice(SLOTS)).always(),
];

pub static DRAW_DATE: &[Field] = &[
    f("date", "Date", "Data", "Day and month, or the days from Easter Sunday", "Dia e mês, ou os dias desde o domingo de Páscoa", RoundDate).always(),
    f("year", "Year", "Ano", "Counted from the year the competition starts", "Contado do ano em que a competição começa", Code(ROUND_YEARS)).always(),
    f("weekday", "Weekday", "Dia da semana", "The date moves to the nearest such day", "A data vai para o dia desses mais próximo", Choice(WEEKDAYS)).null("The date as it is", "A data como está").always(),
];

/// The rules of a tie: the draw and each match it may take, legs and replays alike.
pub const TIE_BITS: [Field; 4] = [
    f("draw_rules", "In the draw", "No sorteio", "Who is kept apart and who plays at home", "Quem fica separado e quem joga em casa", Bits(DRAW_RULES)),
    f("tie_rules", "In the 1st match", "No 1º jogo", "The single match or the first leg, and how the ties are drawn", "O jogo único ou o de ida, e como os confrontos são sorteados", Bits(TIE_RULES)),
    f("leg_rules", "In the 2nd match", "No 2º jogo", "The second leg, or the first replay", "O jogo da volta, ou o primeiro jogo extra", Bits(TIE_RULES)),
    f("third_rules", "In the 3rd match", "No 3º jogo", "The deciding match, or the second replay", "O jogo de desempate, ou o segundo jogo extra", Bits(TIE_RULES)),
];

/// The code works it out as it goes.
const BY_THE_GAME: Text2 = ("Counted by the game", "Contados pelo jogo");
/// How many teams or ties: a number, or how the code counts them, in words.
static GREY_PLAYERS: &[Field] = &[
    f("ability", "Of an unknown club", "De um clube desconhecido", "The ability of the ones of a club without a reputation, from 1 to 200", "A habilidade dos de um clube sem reputação, de 1 a 200", Int(1, 200)),
    f("reputation_per_point", "Reputation for one more", "Reputação por ponto", "How much reputation of the club makes them one better", "Quanta reputação do clube os deixa um ponto melhores", Int(10, 10_000)),
];

static COUNTED: Kind = OneOf(&[Int(0, 512), Fixed]);

/// Of a stage or of a round of a knockout.
const WIPE_BOOKINGS: Field = f("wipe_bookings", "Bookings start again", "Cartões zerados", "The bookings so far of the clubs that play it count no more; the bans already given stay",
    "Os amarelos que os clubes dela têm até ali deixam de contar; as suspensões já dadas ficam", Bool);

/// The parts of the map a round is drawn in: how many of as many ties, or the ties of each one.
static REGIONS: &[Field] = &[
    f("latitude", "Parts from south to north", "Partes do sul ao norte", "By the latitude of the city of the ground: how many parts, or the ties of each, as in 18, 14", "Pela latitude da cidade do estádio: quantas partes, ou os confrontos de cada uma, como em 18, 14", PARTS),
    f("longitude", "Parts from west to east", "Partes do oeste ao leste", "By the longitude of the city of the ground: how many parts, or the ties of each", "Pela longitude da cidade do estádio: quantas partes, ou os confrontos de cada uma", PARTS),
];
const PARTS: Kind = OneOf(&[Int(2, 32), List(&Int(1, 512))]);

/// A knockout round: the 16 fields of the original record.
pub static CUP_ROUND: &[Field] = &[
    f("draw", "Draw", "Sorteio", "When the ties are drawn", "Quando os confrontos são sorteados", Group(DRAW_DATE)).null("None", "Nenhum").always(),
    f("match", "Match", "Jogo", "When the first match is played", "Quando o primeiro jogo é jogado", Group(MATCH_DATE)).null("None", "Nenhum").always(),
    f("home", "Ground", "Estádio", "Where the matches are played", "Onde os jogos são jogados", OneOf(&[Code(VENUES), GROUNDS, Choice(&[("drawn", "Drawn by the game", "Sorteado pelo jogo")])])).null("Not set", "Não definido").always(),
    VENUE,
    f("name", "Name of the round", "Nome da rodada", "Shown on the screens and in the news", "Aparece nas telas e nas notícias", Code(ROUND_NAMES)).null("Not set", "Não definido").always(),
    f("bits", "Rules of the tie", "Regras do confronto", "The draw and what decides a tie", "O sorteio e o que decide o confronto", OneOf(&[Tuple(&[TIE_BITS[0], TIE_BITS[1], TIE_BITS[2]]), Tuple(&TIE_BITS)])).always(),
    f("match_category", "Kind of match", "Tipo de jogo", "How the matches count in the records", "Como os jogos contam nos registros", Code(MATCH_CATEGORIES)).null("Not set", "Não definido").always(),
    f("teams", "Teams", "Times", "Who plays the round", "Quem joga a rodada", Tuple(&[
        f("teams", "Teams", "Times", "How many teams play the round", "Quantos times jogam a rodada", COUNTED).null(BY_THE_GAME.0, BY_THE_GAME.1),
        f("ties", "Ties", "Confrontos", "How many ties there are", "Quantos confrontos são", COUNTED).null(BY_THE_GAME.0, BY_THE_GAME.1),
        f("new_teams", "Teams that enter here", "Times que entram aqui", "Teams that did not play the round before", "Times que não jogaram a rodada anterior", COUNTED).null(BY_THE_GAME.0, BY_THE_GAME.1),
        f("first_new", "First of them", "Primeiro deles", "Their place in the list of entrants", "O lugar deles na lista de participantes", Nth(0, 512)).null(BY_THE_GAME.0, BY_THE_GAME.1),
    ])).null(BY_THE_GAME.0, BY_THE_GAME.1).always(),
    f("pairing", "Matches of the tie", "Jogos do confronto", "Legs, replays and the days between them", "Jogos, jogos extras e os dias entre eles", Tuple(&[
        f("replays", "Replays", "Jogos extras", "Replays after a drawn match", "Jogos extras depois de um empate", Int(0, 9)),
        f("legs", "Legs", "Jogos", "1 is a single match, 2 is home and away", "1 é jogo único, 2 é ida e volta", Int(0, 9)),
        f("days", "Days between them", "Dias entre eles", "Days from one match to the next", "Dias de um jogo para o outro", Int(0, 127)),
    ])).always(),
    f("prizes", "Prizes", "Prêmios", "Money of the round; -1 is a share of the fund", "Dinheiro da rodada; -1 é uma parte do fundo", Tuple(&[
        f("reach", "For reaching it", "Por chegar", "Paid to every team of the round", "Pago a todos os times da rodada", Money),
        f("winner", "To the winner", "Ao vencedor", "Paid to the winner of each tie", "Pago ao vencedor de cada confronto", Money),
        f("loser", "To the loser", "Ao perdedor", "Paid to the loser of each tie", "Pago ao perdedor de cada confronto", Money),
    ])).always(),
    f("match_days", "Fixed match days", "Dias fixos de jogo", "Day, time and ground of each match", "Dia, horário e estádio de cada jogo", List(&Group(MATCH_DAY))),
    f("sides", "Come from other cups", "Vêm de outras copas", "Among the teams that enter here, the last ones: places of other competitions, known only later; the draw of the round waits for them", "Entre os times que entram aqui, os últimos: posições de outras competições, conhecidas só depois; o sorteio da rodada espera por eles", List(&Side)),
    f("regions", "Drawn by region", "Sorteada por região", "The map cuts the clubs of the round into so many parts, with as many ties each or the ones it says, and each part is drawn by itself; with the two, each part of the first is cut by the second",
        "O mapa corta os clubes da rodada em tantas partes, com os mesmos confrontos em cada uma ou os que ele diz, e cada parte é sorteada em si mesma; com as duas, cada parte da primeira é cortada pela segunda", Group(REGIONS)),
    WIPE_BOOKINGS,
    f("only_if", "Only if", "Só se", "The condition for the round to be played", "A condição para a rodada ser jogada", Fixed),
    f("fields", "Other fields", "Outros campos", "Fields of the original without a name yet", "Campos do original ainda sem nome", Fixed),
    f("extra", "Kept as it came", "Guardado como veio", "Values without a field yet", "Valores ainda sem campo", Fixed),
    f("source", "Source", "Origem", "Where it is in the original", "Onde está no original", Fixed),
];

static MODE_OF_CAMPAIGN: Kind = Text;

/// The points of the competition, but for some of its stages.
static CAMPAIGN: &[Field] = &[
    f("by", "By", "Por", "What puts the clubs in order", "O que põe os clubes em ordem", Choice(&[("campaign", "The points of the competition", "Os pontos da competição")])).always(),
    f("without", "But for the stages", "Menos as fases", "The stages whose matches do not count, by their numbers in the game; -1 is the competition's own table, or the rounds it begins with. For a campaign that counts from a stage on, all the ones before it",
        "As fases cujos jogos não contam, pelos números delas no jogo; -1 é a tabela da própria competição, ou as rodadas com que ela começa. Para uma campanha que conta a partir de uma fase, todas as anteriores a ela", List(&Int(-1, 99))).always(),
];

/// The rules of `rules::RULES` a stage has of its own, by their last names; a change of its format may bring any of them.
static STAGE_RULES: [Field; 14] = [
    f("points_win", "Points for a win", "Pontos por vitória", "Points given to the winner", "Pontos do vencedor", OneOf(&[Int(0, 9), PARENT])),
    f("points_draw", "Points for a draw", "Pontos por empate", "Points given to each side", "Pontos de cada lado", OneOf(&[Int(0, 9), PARENT])),
    f("tiebreaks", "Tie-breaks", "Desempates", "What separates teams with the same points, in order", "O que separa times com os mesmos pontos, em ordem", OneOf(&[List(&Choice(TIEBREAKS)), WEIGHED_TIEBREAKS, PARENT])),
    f("direct", "Promoted", "Sobem", "Teams that go up from this table, from the first place down", "Times que sobem por esta tabela, a partir do 1º", Int(0, 20)),
    f("relegated", "Relegated", "Rebaixados", "Teams that go down from this table, from the last place up", "Times que caem por esta tabela, a partir do último", Int(0, 20)),
    f("bench", "Substitutes on the bench", "Reservas no banco", "How many players sit on the bench", "Quantos jogadores ficam no banco", OneOf(&[Int(0, 9), PARENT])),
    f("subs", "Substitutions", "Substituições", "How many players may come on", "Quantos jogadores podem entrar", OneOf(&[Int(0, 9), PARENT])),
    f("fixed_numbers", "Fixed shirt numbers", "Numeração fixa", "Each player keeps his number in the stage", "Cada jogador mantém o número na fase", Switch(2)),
    f("discipline", "Disciplinary body", "Órgão disciplinar", "Whose rules for cards and bans hold in the stage", "De quem são as regras de cartões e suspensões na fase", OneOf(&[Code(BODIES), Choice(COMPETITION_BODIES)])),
    f("importance", "Importance", "Importância", "How much the clubs care", "Quanto os clubes se importam", OneOf(&[Int(0, 20), PARENT])),
    f("ground_capacity", "Ground: capacity", "Estádio: capacidade", "Places the ground of a club must have", "Lugares que o estádio do clube precisa ter", Int(0, 32_767)).null("No requirement", "Sem exigência"),
    f("ground_seated", "Ground: seats", "Estádio: assentos", "Seats the ground of a club must have", "Assentos que o estádio do clube precisa ter", Int(0, 32_767)).null("No requirement", "Sem exigência"),
    f("prize_fund", "Prize fund", "Fundo de prêmios", "The money shared in the stage", "O dinheiro dividido na fase", OneOf(&[Money, Group(&[f("share", "Share", "Cota", "One share of the fund", "Uma cota do fundo", Money)])])),
    f("prize_mode", "Prizes", "Prêmios", "How the prize money is paid", "Como o prêmio é pago", Code(PRIZE_MODES)),
];

/// A match of a group with a day of its own; its round is one the stage has.
static GROUP_MATCH: &[Field] = &[TV[5].always(), TV[3].always(), TV[0], TV[1], TV[2], TV[4]];

/// Where the rounds of a stage are when its groups do not share one list.
static GROUP_ROUNDS: [Field; 4] = [
    f("rounds_by_group", "Rounds of each group", "Rodadas de cada grupo", "The dates, group by group", "As datas, grupo por grupo", List(&List(&Group(LEAGUE_ROUND)))),
    f("rounds_by_group_half", "Rounds of each half", "Rodadas de cada metade", "The dates, by half of the groups", "As datas, por metade dos grupos", List(&List(&Group(LEAGUE_ROUND)))),
    f("group_matches", "Matches of the groups", "Jogos dos grupos", "Day and ground of each match", "Dia e estádio de cada jogo", List(&List(&Group(GROUP_MATCH)))),
    f("rounds_from_main", "Rounds of the main table", "Rodadas da tabela principal", "The first and the last round of the main calendar that count here", "A primeira e a última rodada do calendário principal que contam aqui", List(&Int(0, 99))),
];

/// Sides that are not a list of places.
static SIDES: &[Field] = &[
    f("division", "Division", "Divisão", "The clubs of a division", "Os clubes de uma divisão", COMP_OR_REF),
    f("section", "Section", "Seção", "Only the ones of this section of it", "Só os desta seção dela", COMP_OR_REF),
    f("drawn", "Drawn", "Sorteados", "One list, dealt group after group, or pots that give one club to each group; the stages with the same list share the draw", "Uma lista, repartida grupo após grupo, ou potes que dão um clube a cada grupo; as fases com a mesma lista dividem o sorteio", OneOf(&[List(&Side), List(&List(&Side))])),
    APART, HALVES, MOST,
    f("one_of", "One of these lists", "Uma destas listas", "The list is drawn once a season, the same for every stage", "A lista é sorteada uma vez por temporada, a mesma para todas as fases", List(&List(&Side))),
];

/// The matches between clubs level on points at the end of the table.
static TIE_MATCHES: &[Field] = &[
    f("between", "Between", "Entre", "All of the neighbours level on points, or only the ones on the two sides of these cuts", "Todos os vizinhos empatados em pontos, ou só os que estão dos dois lados destes cortes", OneOf(&[
        Choice(&[("all", "All the neighbours", "Todos os vizinhos")]),
        List(&Choice(&[
            ("title", "The title", "O título"),
            ("champions_league", "The places of the Champions League", "As vagas da Liga dos Campeões"),
            ("uefa_cup", "The places of the UEFA Cup", "As vagas da Copa da UEFA"),
            ("next:2", "The two places after the European ones", "As duas posições depois das europeias"),
            ("promotion", "The promotion", "O acesso"),
            ("playoff_up", "The places of the play-off", "As vagas do play-off"),
            ("playoff_down", "The relegation play-off", "O play-off de permanência"),
            ("relegation", "The relegation", "O rebaixamento"),
        ])),
    ])).always(),
    f("level", "Level also on", "Iguais também em", "Played only by two clubs level on points and on the tie-breaks too: on all of them but the lots, or up to one. The league may have other stages then, and in a season without such a pair nothing changes",
        "Só jogam dois clubes iguais em pontos e também nos desempates: em todos menos o sorteio, ou até um deles. A liga pode então ter outras fases, e numa temporada sem um par assim nada muda", LEVEL_ON),
    f("order_first", "Order of the ties", "Ordem dos confrontos", "Whose tie comes first", "Que confronto vem primeiro", Choice(&[("first_pair", "The first pair by the order", "O primeiro par pela ordem"), ("every_pair", "Every pair by the order", "Todos os pares pela ordem")])),
    f("prizes", "Prizes after them", "Prêmios depois deles", "The prizes of the table are paid after these matches", "Os prêmios da tabela são pagos depois destes jogos", Bool),
];

pub static STAGE: &[Field] = &[
    f("type", "Type", "Tipo", "How the stage is played", "Como a fase é jogada", Choice(&[
        ("groups", "Groups", "Grupos"),
        ("knockout", "Knockout", "Mata-mata"),
        ("league", "Table", "Tabela"),
        ("playoff", "Play-off", "Play-off"),
        ("final", "Final", "Final"),
        ("third_place", "Third place", "Disputa do 3º lugar"),
    ])).null("Number taken by another stage", "Número usado por outra fase").always(),
    f("name", "Name", "Nome", "The name of the stage in this file", "O nome da fase neste arquivo", OneOf(&[Choice(&[
        ("preliminary", "Preliminary", "Preliminar"),
        ("qualifying", "Qualifying", "Classificatória"),
        ("zone_qualifying", "Qualifying by zone", "Classificatória por zona"),
        ("first_round", "First stage", "Primeira fase"),
        ("second_round", "Second stage", "Segunda fase"),
        ("main", "Main stage", "Fase principal"),
        ("main_draw", "Main draw", "Chave principal"),
        ("league", "League", "Liga"),
        ("groups", "Group stage", "Fase de grupos"),
        ("first_group_stage", "First group stage", "Primeira fase de grupos"),
        ("second_group_stage", "Second group stage", "Segunda fase de grupos"),
        ("last_group", "Last group", "Último grupo"),
        ("hexagonal", "Hexagonal", "Hexagonal"),
        ("semi_final_groups", "Semi-final groups", "Grupos da semifinal"),
        ("final_groups", "Final groups", "Grupos finais"),
        ("knockout", "Knockout", "Mata-mata"),
        ("playoff", "Play-off", "Play-off"),
        ("runners_up", "Runners-up", "Vice-líderes"),
        ("intercontinental", "Intercontinental play-off", "Repescagem intercontinental"),
        ("finals", "Finals", "Fase final"),
        ("final", "Final", "Final"),
        ("north", "North", "Norte"),
        ("south", "South", "Sul"),
        ("section_odd", "Odd half", "Metade ímpar"),
        ("section_even", "Even half", "Metade par"),
        ("caribbean", "Caribbean", "Caribe"),
        ("central_american", "Central America", "América Central"),
    ]), Text])),
    f("role", "Part", "Papel", "What the stage decides", "O que a fase decide", Choice(&[
        ("group", "Group", "Grupo"),
        ("section", "Section", "Seção"),
        ("conference", "Conference", "Conferência"),
        ("first_half", "First half", "Primeiro turno"),
        ("second_half", "Second half", "Segundo turno"),
        ("playoffs", "Play-offs", "Play-offs"),
        ("title_playoff", "Title play-off", "Play-off do título"),
        ("championship_final", "Championship final", "Final do campeonato"),
        ("cup_final", "Cup final", "Final da copa"),
        ("promotion_playoff", "Promotion play-off", "Play-off do acesso"),
        ("promotion_group", "Promotion group", "Grupo do acesso"),
        ("promotion_playoff_group", "Group of the promotion play-off", "Grupo do play-off do acesso"),
        ("relegation_playoff", "Relegation play-off", "Play-off do rebaixamento"),
        ("relegation_playoff_final", "Final of the relegation play-off", "Final do play-off do rebaixamento"),
        ("relegation_playout", "Relegation play-out", "Play-out do rebaixamento"),
        ("classification_group", "Classification group", "Grupo de classificação"),
        ("tiebreak_match", "Deciding match", "Jogo de desempate"),
    ])),
    f("word_3a", "Name on the screen", "Nome na tela", "Shown before the name of the round", "Aparece antes do nome da rodada", OneOf(&[Code(STAGE_NAMES), Text])),
    f("labels", "Names on the screen", "Nomes na tela", "The stage and each group", "A fase e cada grupo", Group(LABELS)),
    f("dates", "Dates", "Datas", "When the stage starts and ends, for the calendar's generator", "Quando a fase começa e termina, para o gerador de calendário", Group(DATES)),
    f("generator", "Generator", "Gerador", "How the rounds of the stage are made when they are not listed", "Como as rodadas da fase são geradas quando não estão listadas", Group(GENERATOR)),
    f("conflicts", "Clashes", "Choques", "What happens to a round of the stage on a forbidden day", "O que acontece com uma rodada da fase num dia proibido", Group(CONFLICTS)),
    f("label", "Name on the screen", "Nome na tela", "Shown next to the competition's name; \"Names on the screen\" goes over it", "Aparece ao lado do nome da competição; os \"Nomes na tela\" valem mais", NAME_OF_STAGE),
    f("label_base", "Name of stage 0", "Nome da fase 0", "Each group takes the name as many places after this one as the number of its stage; stage -1 takes the one before", "Cada grupo leva o nome tantas posições depois deste quanto o número da fase dele; a fase -1 leva o de antes", Code(STAGE_NAMES)),
    f("division_code", "Name of the division", "Nome da divisão", "Shown next to the competition's name", "Aparece ao lado do nome da competição", Code(STAGE_NAMES)),
    // who plays
    f("sides", "Who plays", "Quem joga", "One side after the other: the first two meet, then the next two", "Um lado depois do outro: os dois primeiros se enfrentam, depois os dois seguintes", OneOf(&[List(&OneOf(&[Side, Group(KEPT), Group(ENTRANT)])), List(&List(&Side)), Group(SIDES)])),
    f("decides", "What is at stake", "O que está em jogo", "What the places of this stage give", "O que as posições desta fase dão", Choice(&[
        ("title", "The title", "O título"),
        ("final", "A place in the final", "Uma vaga na final"),
        ("promotion", "The promotion", "O acesso"),
        ("relegation", "Staying in the division", "A permanência"),
        ("places", "The final places", "As posições finais"),
    ])),
    f("winner", "Its winner", "O vencedor dela", "What the winner of a stretch of the season gets", "O que o vencedor de um trecho da temporada ganha", Group(WINNER)),
    f("fill_to", "Play-off filled up to", "Play-off completado até", "The table completes the winners of the stretches up to so many clubs", "A tabela completa os vencedores dos trechos até tantos clubes", Int(2, 64)),
    f("records", "Records of the staff", "Registros da comissão", "What goes into the careers of players and managers", "O que entra na carreira de jogadores e técnicos", Group(STAGE_RECORDS)),
    f("made", "Played", "Jogada", "Off for a stage that is only in the calendar (the game has its dates and never plays it) or, in a change by year, that those seasons do not have", "Desligado para uma fase que só está no calendário (o jogo tem as datas dela e nunca a joga) ou, numa mudança por ano, que essas temporadas não têm", Bool),
    f("phase", "When it is made", "Quando é montada", "0 with the table of the season; each number after it when all of the ones before are over", "0 com a tabela da temporada; cada número seguinte quando todas as anteriores acabam", Int(0, 99)),
    f("after", "After the stages", "Depois das fases", "Made as soon as these stages are over, by their numbers in the game", "Montada assim que estas fases acabam, pelos números delas no jogo", List(&Int(0, 99))),
    f("groups", "Groups", "Grupos", "How many groups, or who is in each one", "Quantos grupos, ou quem está em cada um", OneOf(&[Int(1, 64), List(&List(&Side))])).null("By the entrants", "Pelos participantes"),
    f("size", "Teams per group", "Times por grupo", "How many teams each group has", "Quantos times cada grupo tem", OneOf(&[Int(2, 64), List(&Int(2, 64)), Fixed])).null("By the entrants", "Pelos participantes"),
    f("sizes", "Teams in each group", "Times em cada grupo", "How many teams each group has, in order", "Quantos times cada grupo tem, em ordem", List(&Int(2, 32))).null("By the entrants", "Pelos participantes"),
    f("count", "How many", "Quantos", "How many equal stages there are", "Quantas fases iguais são", OneOf(&[Int(1, 64), Fixed])),
    f("clubs", "Clubs", "Clubes", "How many clubs play the stage", "Quantos clubes jogam a fase", OneOf(&[Int(2, 1024), PARENT])),
    f("teams", "Teams", "Times", "How many teams play the stage", "Quantos times jogam a fase", COUNTED),
    f("club_list", "Where they come from", "De onde vêm", "The list the clubs are taken from", "A lista de onde saem os clubes", OneOf(&[Choice(&[
        ("table_order", "The order of the table", "A ordem da tabela"),
        ("play_off_groups", "The groups of the play-off", "Os grupos do play-off"),
        ("promotion_playoff_group", "The group of the promotion play-off", "O grupo do play-off do acesso"),
        ("split_half", "One half of the table", "Uma metade da tabela"),
        ("second_eight_by_seed", "The second eight, by seed", "Os oito seguintes, pela força"),
        ("both_groups", "Both groups", "Os dois grupos"),
        ("title_or_relegation_group", "The title or the relegation group", "O grupo do título ou do rebaixamento"),
    ]), Group(&[
        f("division", "Division", "Divisão", "The clubs of a division", "Os clubes de uma divisão", Comp),
        f("section", "Section", "Seção", "The clubs of a section", "Os clubes de uma seção", Group(COMP_REF)),
    ])])),
    f("from_groups", "From the groups", "Dos grupos", "Who comes from the groups before", "Quem vem dos grupos anteriores", Fixed),
    f("first_in_table", "Starts with the first", "Começa pelo primeiro", "The sides are taken from the top of the table", "Os lados são tirados do alto da tabela", Bool),
    f("against", "Against", "Contra", "The competition the other side comes from", "A competição de onde vem o outro lado", OneOf(&[Comp, Fixed])),
    f("half", "Half of the table", "Metade da tabela", "Which half of the league plays", "Que metade da liga joga", Choice(&[("top", "Top", "De cima"), ("bottom", "Bottom", "De baixo")])),
    f("zones", "Zones", "Zonas", "The geographic zones of the groups", "As zonas geográficas dos grupos", List(&Choice(&[("east", "East", "Leste"), ("west", "West", "Oeste")]))),
    f("qualified", "Entry list", "Lista de classificados", "Who the list of the stage holds, in order", "Quem forma a lista da fase, em ordem", List(&Side)),
    f("order", "List ordered by the campaign", "Lista pela campanha", "The sides put in order by the table", "Os lados postos em ordem pela tabela", List(&Side)),
    f("draw", "Draw", "Sorteio", "How the groups are drawn", "Como os grupos são sorteados", Choice(&[
        ("open", "Open", "Livre"),
        ("seeded_pots_by_reputation", "Pots by reputation", "Potes pela reputação"),
        ("seeded_pots_by_continent", "Pots by continent", "Potes por continente"),
        ("champions_league", "Champions League", "Liga dos Campeões"),
        ("no_same_group_no_same_nation", "Not from the same group or nation", "Nem do mesmo grupo nem do mesmo país"),
    ])),
    f("draw_attempts", "Tries of the draw", "Tentativas do sorteio", "How many times the draw is tried again", "Quantas vezes o sorteio é refeito", Int(1, 999)),
    f("pots", "Pots", "Potes", "The draw of a knockout: a club of the first pot, at home first, against one of the second, or the clubs of the only pot among themselves", "O sorteio de um mata-mata: um clube do primeiro pote, com o primeiro mando, contra um do segundo, ou os clubes do único pote entre si", List(&List(&Side))),
    APART, HALVES, MOST,
    f("pairs", "Pairs", "Confrontos", "How the pairs are made", "Como os confrontos são feitos", OneOf(&[Choice(&[("sorteio", "Drawn", "Sorteados")]), List(&Group(CUP_ROUND))])),
    f("separate", "Kept apart", "Separados", "Who does not meet in the draw", "Quem não se enfrenta no sorteio", Choice(&[("origem", "Those who come from the same place", "Quem vem do mesmo lugar")])),
    f("seeds", "Seeds", "Cabeças de chave", "A number for each side, in order, or by the season so far, the best the lowest: in a seeded draw the highest do not meet, and where the better placed goes through in a draw it is the lowest", "Um número para cada lado, na ordem, ou pela temporada até ali, o melhor com o menor: no sorteio dirigido os mais altos não se enfrentam, e onde o mais bem colocado passa no empate é o mais baixo", OneOf(&[
        Choice(&[("places", "By the place in the last table", "Pela posição na última tabela"), ("campaign", "By the points of the whole competition", "Pelos pontos da competição inteira"), ("ranking", "By the ranking of clubs", "Pelo ranking de clubes"),
            ("places_campaign", "By the place in the group, then its points", "Pela posição no grupo, depois os pontos dele")]),
        Group(CAMPAIGN), Bool, List(&Int(0, 512)), Fixed,
    ])),
    f("first_home", "Host of the first round", "Mando da primeira rodada", "Who is at home first in the ties of the first round; without it, the side listed first", "Quem recebe primeiro nos confrontos da primeira rodada; sem isto, o lado citado primeiro", Choice(&[("drawn", "Drawn by lot in each tie", "Sorteado em cada confronto"), ("every_round", "Drawn by lot, in every round", "Sorteado, em todas as rodadas")])).null("The side listed first", "O lado citado primeiro"),
    f("tree", "Fixed bracket", "Chaveamento fixo", "The winners meet by their places in the bracket, without a draw", "Os vencedores se cruzam pelo lugar no chaveamento, sem sorteio", Bool),
    f("by_order", "Home by the order", "Mando pela ordem", "The side listed first has the advantage of the ground", "O lado citado primeiro tem a vantagem do mando", Bool),
    f("first_round", "First round", "Primeira rodada", "How the ties of the first round are made", "Como os confrontos da primeira rodada são feitos", Choice(&[
        ("set_up", "By the order of the sides", "Pela ordem dos lados"),
        ("draw", "Drawn when the stage is made", "Sorteados quando a fase é montada"),
        ("draw_day", "Drawn on the day of the draw", "Sorteados no dia do sorteio"),
    ])),
    f("within_points", "Played within so many points", "Jogada até tantos pontos de diferença", "Played only when its two clubs are so many points apart in the table of the season, or fewer (0: level on points); otherwise the better placed wins it without a match",
        "Só se joga quando os dois clubes dela têm tantos pontos de diferença na tabela da temporada, ou menos (0: empatados em pontos); senão, o mais bem colocado a vence sem jogo", OneOf(&[Int(0, 200), Group(WITHIN_POINTS)])),
    f("level", "And level also on", "E iguais também em", "Played only when its two clubs are level on points and on the tie-breaks of their table too: on all of them but the lots, or up to one", "Só se joga quando os dois clubes dela estão iguais em pontos e também nos desempates da tabela deles: em todos menos o sorteio, ou até um deles", LEVEL_ON),
    f("extra_time", "Extra time", "Prorrogação", "Whom it is for, whatever the rules of the last match say of a draw", "Para quem é, digam o que disserem do empate as regras do último jogo", Choice(&[("if_level", "Only for clubs level on points in the table; of others the one with more goes through", "Só para clubes empatados em pontos na tabela; dos outros, passa o que tem mais")])),
    f("repeated", "Club already in", "Clube que já entrou", "What happens when a side is a club that is already in", "O que acontece quando um lado é um clube que já entrou", Choice(&[("next", "The next of its list", "O seguinte da lista dele")])),
    WIPE_BOOKINGS,
    f("bookings", "Bans by bookings", "Suspensões por amarelos", "The table of bans of this stage alone, in the place of the one of its disciplinary body; the rest of the rule is the body's, and so is the count, unless the bookings start again",
        "A tabela de suspensões só desta fase, no lugar da do órgão disciplinar dela; o resto da regra é do órgão, e a conta também, a não ser que os cartões sejam zerados", Group(&[BANS, THEN])),
    f("best_by", "Best of the groups by", "Melhores dos grupos por", "What separates the clubs of the same place in different groups", "O que separa os clubes da mesma posição em grupos diferentes", Choice(&[("points", "Points alone, then the order of the groups", "Só os pontos, depois a ordem dos grupos"),
        ("average", "Points, goal difference and goals a match: groups of different sizes", "Pontos, saldo e gols por jogo: grupos de tamanhos diferentes")])),
    f("tie_matches", "Matches between level clubs", "Jogos entre empatados", "Clubs level on points at a cut play for the place when the table ends", "Clubes empatados em pontos num corte jogam pela posição quando a tabela acaba", Group(TIE_MATCHES)),
    f("cross", "Best against worst", "Melhor contra pior", "What puts the sides in order, the best meeting the worst: places (in the last table each played in), campaign (the points of the whole competition) or ranking (of clubs)",
        "O que põe os lados em ordem, o melhor contra o pior: places (a posição na última tabela de cada um), campaign (os pontos da competição inteira) ou ranking (de clubes)", OneOf(&[Text, Group(CAMPAIGN)])),
    f("home", "Second leg at home", "Decide em casa", "Who plays the second leg, or the single match, at home", "Quem joga a volta, ou o jogo único, em casa", MODE_OF_CAMPAIGN),
    f("advantage", "Goes through in a draw", "Passa no empate", "The campaign that gives the advantage of the draw", "A campanha que dá a vantagem do empate", MODE_OF_CAMPAIGN),
    f("if_equal", "Same club on both sides", "Mesmo clube nos dois lados", "What happens when one club won both halves", "O que acontece quando um clube venceu os dois turnos", Choice(&[("campeao", "Champion without a final", "Campeão sem final")])),
    // rules of its table
    f("legs", "Legs", "Turnos", "How many times each pair meets", "Quantas vezes cada par se enfrenta", Int(0, 8)),
    f("points", "Points", "Pontos", "For a win and for a draw", "Por vitória e por empate", Tuple(&[
        f("win", "Win", "Vitória", "Points for a win", "Pontos por vitória", Int(0, 10)),
        f("draw", "Draw", "Empate", "Points for a draw", "Pontos por empate", Int(0, 10)),
    ])),
    STAGE_RULES[0], STAGE_RULES[1], STAGE_RULES[2], // the points, the tie-breaks
    TIEBREAKS_THREE,
    f("final_tiebreak", "Last tie-break", "Último desempate", "The order of the grounds and clubs in the database", "A ordem dos estádios e clubes na base", Fixed),
    f("carry", "Points brought in", "Pontos trazidos", "From the table before: all, half (of the points, rounded up) or half_down; or sum: every result of the season, in a table with no matches of its own",
        "Da tabela anterior: all (tudo), half (metade dos pontos, arredondada para cima) ou half_down (para baixo); ou sum: a soma da temporada inteira, numa tabela sem jogos próprios", MODE_OF_CAMPAIGN),
    f("points_carried", "Points brought in", "Pontos trazidos", "How much of the points comes along", "Quanto dos pontos vem junto", Choice(&[("half", "Half", "Metade"), ("all", "All", "Todos")])),
    f("bonus", "Extra points", "Pontos extras", "Points given before the stage, and to whom", "Pontos dados antes da fase, e a quem", List(&List(&Text))),
    STARTING_POINTS,
    DEDUCTIONS,
    PLACE_PRIZES,
    f("deduct", "First round does not count", "1ª rodada não conta", "The first round of these groups is left out of the campaign", "A primeira rodada destes grupos fica fora da campanha", Switch(1)),
    // who goes on
    STAGE_RULES[3], STAGE_RULES[4], // up and down
    f("qualify", "Go through from each group", "Passam por grupo", "How many teams of each group go on", "Quantos times de cada grupo avançam", Int(0, 64)),
    f("best_runners_up", "Best second places", "Melhores segundos", "How many of the second places go on", "Quantos dos segundos colocados avançam", Int(0, 32)),
    f("best_thirds", "Best third places", "Melhores terceiros", "How many of the third places go on", "Quantos dos terceiros colocados avançam", Int(0, 32)),
    f("thirds", "Table of the best thirds", "Tabela dos melhores terceiros", "Whom each of them meets, for every set of groups they may come from: a word for each set, with the letter of a group (A is the first) for each of the sides \"thirds:1\", \"thirds:2\"...", "Quem cada um deles enfrenta, para cada conjunto de grupos de que eles podem vir: uma palavra para cada um, com a letra de um grupo (A é o primeiro) para cada um dos lados \"thirds:1\", \"thirds:2\"...", List(&Text)),
    f("best_against", "Compared against the first", "Comparados contra os primeiros", "The teams in the same place of different groups are compared only by their matches against the first so many of their group, so that a group of more teams counts no more; the ties of the groups need the head to head among their rules", "Os times na mesma posição de grupos diferentes são comparados só pelos jogos contra os primeiros tantos do grupo deles, para que um grupo de mais times não conte mais; os desempates dos grupos precisam do confronto direto entre as regras", Int(2, 32)),
    f("third_to", "Third places go to", "Terceiros vão para", "The competition the third places go to", "A competição para onde vão os terceiros", Comp),
    f("bands", "Bands of each group", "Faixas de cada grupo", "How many go through, to the play-off, to the other play-off and out", "Quantos passam, vão ao play-off, ao outro play-off e caem", Tuple(PROMOTION)),
    f("places", "Bands of the stage", "Faixas da fase", "What the places of the stage mean", "O que valem as posições da fase", OneOf(&[Group(PROMOTION), PARENT, Fixed])),
    LINES, SHOW, // only for the screen
    // when and how
    f("matchdays", "Match days", "Datas dos jogos", "The rounds of the groups", "As rodadas dos grupos", List(&Group(LEAGUE_ROUND))),
    f("rounds", "Rounds", "Rodadas", "Dates and rules of each round", "Datas e regras de cada rodada", OneOf(&[List(&Group(CUP_ROUND)), List(&Group(LEAGUE_ROUND)), Int(0, 99), Map(BY_ROUND, &Group(CUP_ROUND))])).null("None of its own", "Nenhuma própria"),
    f("rounds_from", "Rounds of the original", "Rodadas do original", "A table of the original program", "Uma tabela do programa original", Fixed),
    GROUP_ROUNDS[0], GROUP_ROUNDS[1], GROUP_ROUNDS[2], GROUP_ROUNDS[3],
    f("split_round_index", "Round of the split", "Rodada da divisão", "From which round the stage starts", "A partir de qual rodada a fase começa", Nth(0, 99)),
    f("period", "Period", "Período", "Which period of the season it is", "Qual período da temporada é", Nth(0, 9)),
    f("starts_with_league", "Starts with the league", "Começa com a liga", "Played from the start, not after the table", "Jogada desde o começo, não depois da tabela", Switch(1)),
    f("together", "At the same time as the one before", "Junto com a anterior", "Both stages are played in the same period", "As duas fases são jogadas no mesmo período", Switch(1)),
    f("parallel", "Does not hold the others", "Não segura as outras", "The next stages do not wait for this one", "As fases seguintes não esperam por esta", Switch(1)),
    f("display_only", "Only shown", "Só para ver", "Groups shown on the screen, without matches of their own", "Grupos mostrados na tela, sem jogos próprios", Switch(1)),
    f("only_if", "Only if", "Só se", "The condition for the stage to be played", "A condição para a fase ser jogada", OneOf(&[Choice(&[("empate", "The two halves ended level", "Os dois turnos acabaram empatados")]), Fixed])),
    f("only_year", "Only in the year", "Só no ano", "The year the stage is played", "O ano em que a fase é jogada", Int(1990, 2100)),
    f("skip_if_same_winner", "Skipped if one club won both", "Pulada se um clube venceu os dois", "No final when the same club won both halves: it wins the stage without a match, and the next ones go on", "Sem final quando o mesmo clube venceu os dois turnos: ele vence a fase sem jogar, e as seguintes continuam", Bool),
    f("play", "Matches", "Jogos", "Who meets whom inside the stage", "Quem enfrenta quem dentro da fase", Choice(&[("cruzamento", "Against the other group", "Contra o outro grupo"), ("dentro", "Inside the group", "Dentro do grupo")])),
    f("ground", "Ground", "Estádio", "The ground of the stage, by its name in the database", "O estádio da fase, pelo nome na base", Text),
    f("final_venue", "Ground of the final", "Estádio da final", "Where the final is played", "Onde a final é jogada", OneOf(&[Code(VENUES), Choice(&[("neutral", "Neutral ground", "Campo neutro")])])),
    f("match_category", "Kind of match", "Tipo de jogo", "How the matches count in the records", "Como os jogos contam nos registros", OneOf(&[Code(MATCH_CATEGORIES), PARENT])),
    f("bits", "Marks of the table", "Marcas da tabela", "What the first places mean", "O que as primeiras posições valem", OneOf(&[Bits(LEAGUE_FLAGS), PARENT])),
    f("match_rules", "In a draw", "No empate", "Extra time and penalties", "Prorrogação e pênaltis", Bits(MATCH_RULES)),
    STAGE_RULES[5], STAGE_RULES[6], STAGE_RULES[7], STAGE_RULES[8], STAGE_RULES[9], // the bench to the importance
    STAGE_RULES[10], STAGE_RULES[11], STAGE_RULES[12], STAGE_RULES[13], // the ground, the prizes
    f("coefficient", "UEFA points on entry", "Pontos da UEFA na entrada", "For the nation of each club that reaches the stage", "Para o país de cada clube que chega à fase", Int(0, 10)),
    f("prize_on_entry", "Paid on entry", "Pago na entrada", "Paid to each club that reaches the stage", "Pago a cada clube que chega à fase", Money),
    f("variants", "Other formats", "Outros formatos", "What changes with the format of the edition", "O que muda com o formato da edição", List(&Group(STAGE_VARIANT))),
    // the record of the original
    f("stage", "Number in the game", "Número no jogo", "The place of the stage in the original's list", "O lugar da fase na lista do original", OneOf(&[Int(-1, 99), List(&Int(-1, 99))])),
    f("stage_index", "Index in the game", "Índice no jogo", "The place of the stage in the original's list", "O lugar da fase na lista do original", Int(-1, 99)),
    f("group", "Group in the game", "Grupo no jogo", "The place of the group in the original's list", "O lugar do grupo na lista do original", Int(0, 99)),
    f("games_per_club", "Matches per club", "Jogos por clube", "Set when it does not follow from clubs and legs", "Definido quando não sai de clubes e turnos", Int(-1, 99)),
    OPPONENTS_FIELD,
    f("round_count", "Rounds", "Rodadas", "How many rounds the stage has", "Quantas rodadas a fase tem", Int(0, 99)),
    f("club_sides", "Played by clubs", "Jogada por clubes", "Clubs, not national teams", "Clubes, não seleções", Switch(1)),
    f("league_above", "League above", "Liga de cima", "Where the promoted go", "Para onde vão os que sobem", COMP_OR_REF).null("None", "Nenhuma"),
    f("league_below", "League below", "Liga de baixo", "Where the relegated go", "Para onde vão os que caem", COMP_OR_REF).null("None", "Nenhuma"),
    f("competition", "Competition", "Competição", "Whose stage it is", "De quem é a fase", OneOf(&[PARENT, Comp])),
    f("year", "Year", "Ano", "The year of the stage", "O ano da fase", PARENT),
    f("transient", "Thrown away at the end", "Descartada no fim", "The stage is not kept after it ends", "A fase não é guardada depois de acabar", Bool),
    f("single", "Single stage", "Fase única", "One stage for the whole cup", "Uma fase para a copa toda", Bool),
    f("field_11", "Field without a name", "Campo sem nome", "A field of the original's round without a name yet", "Um campo da rodada do original ainda sem nome", Switch(1)),
    f("progress_codes", "Progress marks", "Marcas de avanço", "The marks of how far a club went: its own, and the ones of the club of the league above", "As marcas de até onde o clube foi: as dele, e as do clube da liga de cima", Fixed),
    f("relegation_record", "League of the record", "Liga do registro", "The league named in the record of the club that goes down", "A liga citada no registro do clube que cai", Comp),
    f("created", "Created", "Criada", "When the original creates the stage", "Quando o original cria a fase", Fixed),
    f("groups_built_by", "Groups made by", "Grupos feitos por", "How the original makes the groups", "Como o original faz os grupos", Fixed),
    f("source", "Source", "Origem", "Where it is in the original", "Onde está no original", Fixed),
    f("note", "Note", "Nota", "Note of whoever made the file", "Nota de quem fez o arquivo", Fixed),
    f("extra", "Kept as it came", "Guardado como veio", "Values without a field yet", "Valores ainda sem campo", Fixed),
];

pub static STAGE_VARIANT: &[Field] = &[
    f("when", "When", "Quando", "The format or year it holds for", "O formato ou ano em que vale", Choice(CONDITIONS)),
    f("rounds", "Rounds", "Rodadas", "The rounds of this format", "As rodadas deste formato", OneOf(&[List(&Group(CUP_ROUND)), List(&Group(LEAGUE_ROUND)), List(&List(&Group(LEAGUE_ROUND)))])),
    f("from", "From the year", "A partir do ano", "The first year it holds", "O primeiro ano em que vale", Int(1990, 2100)),
    f("until", "Until the year", "Até o ano", "The last year it holds", "O último ano em que vale", Int(1990, 2100)),
    f("made", "Played", "Jogada", "Whether the stage is played in this format", "Se a fase é jogada neste formato", Bool),
    f("sides", "Who plays", "Quem joga", "The sides of this format", "Os lados deste formato", OneOf(&[List(&OneOf(&[Side, Group(ENTRANT)])), List(&List(&Side)), Group(SIDES)])),
    f("places", "Bands of the stage", "Faixas da fase", "What the places of the stage mean in this format", "O que valem as posições da fase neste formato", Group(PROMOTION)),
    GROUP_ROUNDS[0], GROUP_ROUNDS[1], GROUP_ROUNDS[2], GROUP_ROUNDS[3],
    f("pairs", "Rounds of ties", "Rodadas de confrontos", "The knockout rounds of this format", "As rodadas de mata-mata deste formato", List(&Group(CUP_ROUND))),
    f("teams", "Teams", "Times", "Teams, ties, teams that enter and the first of them", "Times, confrontos, times que entram e o primeiro deles", List(&Int(0, 512))),
    f("final_venue", "Ground of the final", "Estádio da final", "Where the final is played", "Onde a final é jogada", Code(VENUES)),
    STAGE_RULES[0], STAGE_RULES[1], STAGE_RULES[2], STAGE_RULES[3], STAGE_RULES[4], STAGE_RULES[5], STAGE_RULES[6],
    STAGE_RULES[7], STAGE_RULES[8], STAGE_RULES[9], STAGE_RULES[10], STAGE_RULES[11], STAGE_RULES[12], STAGE_RULES[13],
];

pub static PLAYOFF: &[Field] = &[
    f("pairings", "Pairings", "Confrontos", "Places of the table that meet: 6x3", "Posições da tabela que se enfrentam: 6x3", List(&Text)),
    f("word_3a", "Name on the screen", "Nome na tela", "Shown before the name of the round", "Aparece antes do nome da rodada", Code(STAGE_NAMES)),
    f("rounds", "Rounds", "Rodadas", "Dates and rules of each round", "Datas e regras de cada rodada", List(&Group(CUP_ROUND))),
];

pub static GROUPS: &[Field] = &[
    f("count", "Groups", "Grupos", "How many groups the table has", "Quantos grupos a tabela tem", Int(1, 64)),
    f("sizes", "Clubs in each group", "Clubes em cada grupo", "When they are not equal", "Quando não são iguais", List(&Int(2, 64))),
    f("within", "Play inside the group", "Jogam dentro do grupo", "Each club meets only its own group", "Cada clube enfrenta só o próprio grupo", Switch(1)),
    f("cross", "Play the other group", "Jogam contra o outro grupo", "Group A meets B, C meets D", "O grupo A enfrenta o B, o C enfrenta o D", Switch(1)),
    f("others", "Play all the other groups", "Jogam contra os outros grupos", "Each club meets every other group", "Cada clube enfrenta todos os outros grupos", Switch(1)),
    f("play", "Matches", "Jogos", "Who meets whom", "Quem enfrenta quem", Choice(&[("cruzamento + dentro", "The other group and its own", "O outro grupo e o próprio"), ("cruzamento", "The other group", "O outro grupo"), ("dentro", "Its own group", "O próprio grupo")])),
    f("against", "Matches against each group", "Jogos contra cada grupo", "One line per group: how many matches against each one", "Uma linha por grupo: quantos jogos contra cada um", List(&List(&Text))),
    f("legs", "Legs of each group", "Turnos de cada grupo", "When the groups do not have the same number", "Quando os grupos não têm o mesmo número", List(&Int(1, 8))),
    f("pots", "Pots", "Potes", "The size of each pot of the draw", "O tamanho de cada pote do sorteio", List(&Int(1, 64))),
    f("series", "Order of the divisions", "Ordem das divisões", "The leagues that put the clubs in order for the pots, from the top", "As ligas que ordenam os clubes para os potes, da de cima para baixo", List(&Comp)),
    f("regroup", "By region", "Por região", "The groups follow the map", "Os grupos seguem o mapa", Choice(&[("latitude", "By latitude", "Pela latitude"), ("longitude", "By longitude", "Pela longitude")])),
    f("tradition", "First of their division", "Primeiros da divisão", "Clubs put ahead inside their division", "Clubes que ficam à frente dentro da divisão deles", List(&OneOf(&[Club, Text, Group(&[f("db", "Club", "Clube", "The club's name in the database", "O nome do clube na base", Text).always()])]))),
    f("derbies", "Derbies", "Clássicos", "Pairs of clubs that meet when the groups cross", "Pares de clubes que se enfrentam quando os grupos se cruzam", List(&List(&CLUB_OR_NAME))),
    f("derbies_leftover", "Other derbies", "Clássicos que sobram", "How the clubs without a pair are paired", "Como os clubes sem par são pareados", Choice(&[("proximidade", "By distance", "Pela proximidade")])),
    f("fixed", "Fixed places", "Lugares fixos", "The group of each club", "O grupo de cada clube", List(&Text)),
    f("extra", "Kept as it came", "Guardado como veio", "Values without a field yet", "Valores ainda sem campo", Fixed),
];

pub static END: &[Field] = &[
    f("champion", "Champion", "Campeão", "The stage that gives the champion: its winner, or the first of its table", "A fase que dá o campeão: o vencedor dela, ou o 1º da tabela dela", Text),
    f("third", "Third place", "Terceiro lugar", "The stage that gives the third place", "A fase que dá o terceiro lugar", Int(0, 99)),
    f("moves", "Clubs that change competition", "Clubes que mudam de competição", "Places, then the competition they go to", "As posições, depois a competição para onde vão", List(&Text)),
    f("keep", "Places kept", "Posições guardadas", "Places kept as the table of another competition", "Posições guardadas como a tabela de outra competição", List(&Text)),
    f("restart", "Competitions that start over", "Competições que recomeçam", "Set up again when this one closes", "Montadas de novo quando esta fecha", List(&List(&Text))),
    f("mode", "Records", "Registros", "Which records are written", "Que registros são escritos", Choice(&[("continental_records", "Continental records", "Registros continentais")])),
    f("writes", "What is written", "O que é escrito", "The records of the end of the edition", "Os registros do fim da edição", List(&Choice(&[
        ("history", "History of the competition", "História da competição"),
        ("coefficient_points", "Points of the coefficient", "Pontos do coeficiente"),
        ("staff_records", "Records of players and managers", "Registros de jogadores e técnicos"),
    ]))),
];

pub static NEW_COMPETITION: &[Field] = &[
    f("name", "Name", "Nome", "The full name, in place of the database's when it has the competition", "O nome completo, no lugar do da base quando ela tem a competição", TEXT_IN_TWO),
    f("short_name", "Short name", "Nome curto", "Used where space is short; without it, the full name", "Usado onde falta espaço; sem ele, o nome completo", TEXT_IN_TWO),
    f("gender", "Gender of the name", "Gênero do nome", "For \"o\" or \"a\" before the name, in the languages that have them", "Para o \"o\" ou \"a\" antes do nome: o Paulistão, a Série A", GENDER),
    f("abbreviation", "Abbreviation", "Sigla", "Three letters", "Três letras", TEXT_IN_TWO),
    f("reputation", "Reputation", "Reputação", "From 1 to 20: how the competition ranks among the others", "De 1 a 20: o lugar da competição entre as outras", Int(1, 20)),
    f("built_by", "Set up with", "Montada com", "What sets the competition up", "O que monta a competição", Fixed),
    f("promoted", "Promoted", "Quem sobe", "Who goes up at the end", "Quem sobe no fim", List(&Text)),
];

// ------------------------------------------------------------------------------------------------ entrants

/// Where entrants come from, when it is not a single file.
pub static SOURCE: &[Field] = &[
    f("db", "Competition of the database", "Competição da base", "A competition without a file, by its name", "Uma competição sem arquivo, pelo nome", CompName),
    f("db_aliases", "Other names", "Outros nomes", "Names in other databases, tried in this order", "Nomes em outras bases, procurados nesta ordem", List(&Text)),
    f("nation", "Nation", "País", "The clubs of a nation, or of several", "Os clubes de um país, ou de vários", OneOf(&[Nation, NationName, List(&OneOf(&[Nation, NationName]))])),
    f("confederation", "Confederation", "Confederação", "The national teams of a confederation, or of several; in a competition of clubs, the clubs of its nations", "As seleções de uma confederação, ou de várias; numa competição de clubes, os clubes dos países dela", OneOf(&[Choice(CONFEDERATIONS), List(&Choice(CONFEDERATIONS))])),
    f("divisions", "Divisions", "Divisões", "Which divisions of the nation", "Quais divisões do país", OneOf(&[Choice(&[
        ("lowest", "The lowest", "A mais baixa"),
        ("lower", "The lower ones", "As de baixo"),
        ("second_and_below", "The second and below", "Da segunda para baixo"),
        ("non_league_below_conference", "Below the last league", "Abaixo da última liga"),
    ]), List(&OneOf(&[Comp, Choice(&[("none", "No division", "Sem divisão")]), Group(COMP_REF)])), Group(ANY_BUT)])),
    f("not", "Any but", "Qualquer uma, menos", "The clubs that are not in these", "Os clubes que não estão nestas", OneOf(&[Comp, NONE, Group(COMP_REF), List(&ONE_OR_NONE)])),
    f("outside_divisions", "Clubs without a division", "Clubes sem divisão", "Clubs that are in no league", "Clubes que não estão em nenhuma liga", Bool),
    f("role", "By role", "Pelo papel", "The competition with this role", "A competição com este papel", Choice(ROLES)),
    f("rank", "Places in the ranking", "Lugares no ranking", "The first and the last country, by the ranking of the confederation", "O primeiro e o último país, pelo ranking da confederação", Tuple(&[
        f("first", "First", "Primeiro", "The first country", "O primeiro país", Int(1, 256)),
        f("last", "Last", "Último", "The last country", "O último país", Int(1, 256)),
    ])),
    f("without", "Out of the count", "Fora da conta", "Countries that have no place in the ranking: the ones after them move up", "Países sem lugar no ranking: os que vêm depois sobem", List(&OneOf(&[Nation, NationName]))),
    f("of", "Ranking of", "Ranking da", "The confederation: in Europe the coefficient of UEFA, elsewhere the ranking of FIFA among its countries", "A confederação: na Europa, o coeficiente da UEFA; nas outras, o ranking da FIFA entre os países dela", Choice(CONFEDERATIONS)),
    f("nations", "National teams", "Seleções", "The teams of these nations, in order, the first ones that are not in it yet", "As seleções destes países, em ordem, as primeiras que ainda não estão nela", List(&NationName)),
];

pub static FROM: Kind = OneOf(&[Comp, NO_FILE, Group(SOURCE), List(&OneOf(&[Comp, Group(SOURCE)]))]);
/// The sources that are not one competition.
static NO_FILE: Kind = Choice(&[("organiser", "Chosen by the organiser", "Escolhidos pelo organizador"), ("continental main cup", "Main cup of the continent", "Principal copa do continente")]);
static ORDERS: Kind = Choice(&[
    ("reputation", "Reputation", "Reputação"),
    ("ranking", "The ranking (\"Ranking of clubs\")", "O ranking (\"Ranking de clubes\")"),
    ("strength", "Strength", "Força"),
    ("previous_division", "Division of the season before", "Divisão da temporada anterior"),
    ("last_season", "Division of the season before, then place", "Divisão da temporada anterior, depois posição"),
    ("position", "Place in the season before", "Posição na temporada anterior"),
    ("worst", "Place in the season before, from the last", "Posição na temporada anterior, a partir da última"),
    ("database", "Order of the database", "Ordem da base"),
    ("reverse", "Last to first", "Do último ao primeiro"),
    ("drawn", "Drawn", "Sorteada"),
    ("latitude", "Latitude", "Latitude"),
    ("longitude", "Longitude", "Longitude"),
    ("nation_table_order", "Order of the nations", "Ordem dos países"),
    ("reputation, top band shuffled", "Reputation, the best ones shuffled", "Reputação, os melhores embaralhados"),
]);

/// By the names of the database.
static CONTINENT: Kind = Choice(&[
    ("Europe", "Europe", "Europa"),
    ("South America", "South America", "América do Sul"),
    ("North America", "North America", "América do Norte"),
    ("CONCACAF", "North America (CONCACAF)", "América do Norte (CONCACAF)"),
    ("Africa", "Africa", "África"),
    ("Asia", "Asia", "Ásia"),
    ("Oceania", "Oceania", "Oceania"),
]);
static HAS_A_PLACE: Kind = Choice(&[
    ("hosts", "The hosts", "As sedes"),
    ("World Cup hosts", "The hosts of the World Cup", "As sedes da Copa do Mundo"),
    ("last World Cup winner", "The last World Cup winner", "O último campeão do mundo"),
]);

static REPEAT: Kind = Choice(&[
    ("runner_up", "The runner-up", "O vice"),
    ("next_in_table", "The next in the table", "O seguinte da tabela"),
    ("best_of_league", "The best of the league", "O melhor da liga"),
    ("place_lost", "Nobody", "Ninguém"),
    ("2 of the 3 best of the league", "Two of the three best of the league", "Dois dos três melhores da liga"),
]);

/// What a club is in: a competition, one of several, none, or any but these.
static AMONG: Kind = OneOf(&[Comp, NONE, Group(COMP_REF), List(&ONE_OR_NONE), Group(ANY_BUT)]);
static NONE: Kind = Choice(&[("none", "None", "Nenhuma")]);
static ONE_OR_NONE: Kind = OneOf(&[Comp, NONE, Group(COMP_REF)]);
static ANY_BUT: &[Field] = &[
    f("not", "Any but", "Qualquer uma, menos", "The clubs that are not in these", "Os clubes que não estão nestas", OneOf(&[Comp, NONE, Group(COMP_REF), List(&ONE_OR_NONE)])).always(),
];
static DRAW_CLASS: Kind = OneOf(&[Int(0, 255), Choice(&[("last_position", "Its place in the season before", "A posição dele na temporada anterior"),
    ("entry", "The round the game's distribution gave it", "A fase que a distribuição do jogo deu a ele")]), Group(DRAWN_CLASS), Fixed]);
static DRAWN_CLASS: &[Field] = &[
    f("drawn", "Drawn among", "Sorteada entre", "Each club gets a number of its own, from 0 to this one less 1", "Cada clube recebe um número, de 0 a este menos 1", Int(1, 256)).always(),
];
/// Who a line leaves out, by a word.
static LEFT_OUT: Kind = Choice(&[
    ("european", "Clubs in European competitions", "Clubes em competições europeias"),
    ("intertoto", "Clubs in the Intertoto Cup", "Clubes na Copa Intertoto"),
    ("cup_winner", "The winner of the cup", "O campeão da copa"),
    ("b_teams", "B teams", "Times B"),
    ("second_teams", "Teams with a 2 in the short name", "Times com 2 no nome curto"),
    ("orphan B teams", "B teams without a first team here", "Times B sem o principal aqui"),
    ("from_cfa", "Clubs from the French CFA", "Clubes do CFA francês"),
]);

/// A source whose clubs a line leaves out.
static LEFT_SOURCE: &[Field] = &[
    f("from", "From", "De onde", "The clubs of this competition", "Os clubes desta competição", FROM),
    f("positions", "Places", "Posições", "Only these places", "Só estas posições", Positions),
    f("winner", "The champion", "O campeão", "Only the champion", "Só o campeão", Bool),
    f("runner_up", "The runner-up", "O vice", "Only the runner-up", "Só o vice", Bool),
    f("third", "The third", "O terceiro", "Only the third", "Só o terceiro", Bool),
    f("clubs", "Clubs", "Clubes", "Clubs picked one by one", "Clubes escolhidos um a um", List(&CLUB_OR_NAME)),
    f("nations", "Nations", "Países", "The teams of these nations, by their names in the database", "Os times destes países, pelos nomes na base", List(&NationName)),
    f("hosts", "The hosts", "As sedes", "The teams of the host countries", "Os times dos países-sede", HOSTS_OF),
    f("places", "Places", "Lugares", "The ones in these places", "Os que estão nestes lugares", List(&Side)),
    f("order", "Order", "Ordem", "What puts the clubs in order", "O que põe os clubes em ordem", ORDERS),
    f("count", "How many", "Quantos", "How many of them", "Quantos deles", Int(0, 512)),
];

/// The hosts of this edition, or of another competition's.
static HOSTS_OF: Kind = OneOf(&[Bool, Group(&[
    f("of", "Of the competition", "Da competição", "The hosts of another competition", "As sedes de outra competição", Comp).always(),
    f("years", "Years later", "Anos depois", "How many years after this edition its edition is", "Quantos anos depois desta edição é a edição dela", Int(-8, 8)),
])]);

/// A place of a stage for the first of some clubs that has none.
static KEPT: &[Field] = &[
    f("first_of", "The first of", "O primeiro de", "The first of these who is not in the stage by another side", "O primeiro destes que não está na fase por outro lado", List(&Side)).always(),
    f("without", "But for", "Menos", "Who has a place elsewhere and does not take this one", "Quem já tem lugar em outra parte e não fica com este", List(&Side)),
];

/// The clubs whose points say whether a stage is played.
static WITHIN_POINTS: &[Field] = &[
    f("points", "Points", "Pontos", "The most points between them", "O máximo de pontos entre eles", Int(0, 200)).always(),
    f("between", "Between", "Entre", "The two clubs of the season compared, when they are not the two of the stage", "Os dois clubes da temporada comparados, quando não são os dois da fase", List(&Side)),
];

/// A source inside another: the one that takes its place, or the one whose clubs have another class.
static OTHER_SOURCE: &[Field] = &[
    f("from", "From", "De onde", "The competition these clubs come from", "A competição de onde vêm estes clubes", FROM).always(),
    f("last_season", "Of the season before", "Da temporada anterior", "The clubs of its division of the season before", "Os clubes da divisão dela na temporada anterior", Bool),
    f("places", "Places of other competitions", "Lugares de outras competições", "The ones in these places, as the sides of a stage", "Os que estão nestes lugares, como os lados de uma fase", List(&Side)),
    f("winner", "The champion", "O campeão", "The winner of its last edition", "O vencedor da última edição dela", Bool),
    f("runner_up", "The runner-up", "O vice", "The second of its last edition", "O segundo da última edição dela", Bool),
    f("third", "The third", "O terceiro", "The third of its last edition", "O terceiro da última edição dela", Bool),
    f("positions", "Places", "Posições", "Places of its final table", "Posições da tabela final dela", Positions),
    f("order", "Order", "Ordem", "What puts the clubs in order", "O que põe os clubes em ordem", ORDERS),
    f("count", "How many", "Quantos", "How many of them, the first ones", "Quantos deles, os primeiros", Int(0, 512)),
    f("came_from", "In the season before in", "Na temporada anterior em", "The division of the season before", "A divisão da temporada anterior", AMONG),
    f("section", "Group or section", "Grupo ou seção", "The group or section the club plays in", "O grupo ou a seção em que o clube joga", AMONG),
    f("continental", "In the continental cup", "Na copa continental", "The continental cup of this season", "A copa continental desta temporada", AMONG),
    f("class", "Class in the draw", "Classe no sorteio", "What the draw goes by", "Pelo que o sorteio se guia", DRAW_CLASS),
    f("round", "Enters in", "Entra em", "The round they enter, from 1", "A fase em que entram, a partir de 1", Int(0, 32)),
    f("in_front", "Ahead of the others", "À frente dos outros", "Enters before everyone, not after", "Entra antes de todos, e não depois", Bool),
];

/// Who a source leaves out.
static EXCLUDED: Kind = OneOf(&[LEFT_OUT, Group(LEFT_SOURCE), List(&OneOf(&[LEFT_OUT, NationName, Group(LEFT_SOURCE)]))]);

/// The places a condition looks at.
const PLACED: Field = f("places", "Places of other competitions", "Lugares de outras competições", "The ones in these places, as the sides of a stage", "Os que estão nestes lugares, como os lados de uma fase", List(&Side));

/// The source nobody comes from, or the competition the career does not play.
static IF_NOT: &[Field] = &[
    f("from", "From", "De onde", "The competition these clubs come from", "A competição de onde vêm estes clubes", FROM),
    f("winner", "The champion", "O campeão", "The winner of its last edition", "O vencedor da última edição dela", Bool),
    f("runner_up", "The runner-up", "O vice", "The second of its last edition", "O segundo da última edição dela", Bool),
    f("third", "The third", "O terceiro", "The third of its last edition", "O terceiro da última edição dela", Bool),
    f("positions", "Places", "Posições", "Places of its final table", "Posições da tabela final dela", Positions),
    f("came_from", "In the season before in", "Na temporada anterior em", "The division of the season before", "A divisão da temporada anterior", AMONG),
    f("section", "Group or section", "Grupo ou seção", "The group or section the club plays in", "O grupo ou a seção em que o clube joga", AMONG),
    f("continental", "In the continental cup", "Na copa continental", "The continental cup of this season", "A copa continental desta temporada", AMONG),
    f("exclude", "Leave out", "Deixar de fora", "Who does not enter by this line", "Quem não entra por esta linha", EXCLUDED),
    PLACED,
    f("plays", "The career plays", "A carreira joga", "The line does not hold when this competition is played in the career", "A linha não vale quando esta competição é jogada na carreira", COMP_OR_REF),
];

/// A source as a condition of another: it has clubs or, with `not`, it has none. Or a competition the career plays or does not.
static IF_CLUBS: &[Field] = &[
    f("not", "Nobody comes from", "Ninguém vem de", "The line holds when this source has no club", "A linha vale quando esta origem não tem nenhum clube", Group(IF_NOT)),
    f("plays", "The career plays", "A carreira joga", "The line holds when this competition is played in the career", "A linha vale quando esta competição é jogada na carreira", COMP_OR_REF),
    f("from", "Somebody comes from", "Alguém vem de", "The line holds when this source has a club", "A linha vale quando esta origem tem algum clube", FROM),
    f("winner", "The champion", "O campeão", "The winner of its last edition", "O vencedor da última edição dela", Bool),
    f("runner_up", "The runner-up", "O vice", "The second of its last edition", "O segundo da última edição dela", Bool),
    f("third", "The third", "O terceiro", "The third of its last edition", "O terceiro da última edição dela", Bool),
    f("positions", "Places", "Posições", "Its place in the season before", "A posição dele na temporada anterior", Positions),
    f("section", "Group or section", "Grupo ou seção", "The group or section the club plays in", "O grupo ou a seção em que o clube joga", AMONG),
    f("exclude", "Leave out", "Deixar de fora", "Who does not enter by this line", "Quem não entra por esta linha", EXCLUDED),
    PLACED,
];

/// Who a nation sends to a continental cup, in the words of an entrant.
static WHO_GOES: &[Field] = &[
    f("from", "From", "De onde", "The competition they come from", "A competição de onde vêm", FROM),
    f("winner", "The champion", "O campeão", "The winner of the last edition", "O vencedor da última edição", Bool),
    f("runner_up", "The runner-up", "O vice", "The second of the last edition", "O segundo da última edição", Bool),
    f("third", "The third", "O terceiro", "The third of the last edition", "O terceiro da última edição", Bool),
    f("positions", "Places", "Posições", "Places of the final table: 1, 2, 5; 1-4; 6..; all", "Posições da tabela final: 1, 2, 5; 1-4; 6..; todas", Positions),
    f("clubs", "Clubs", "Clubes", "Clubs picked one by one", "Clubes escolhidos um a um", List(&CLUB_OR_NAME)),
    f("order", "Order", "Ordem", "What puts the clubs in order; last season's division and place when it is not said", "O que põe os clubes em ordem; a divisão e a posição da última temporada, quando não se diz", ORDERS),
    f("count", "How many", "Quantos", "How many go by this line", "Quantos vão por esta linha", Int(0, 512)),
    f("last_season", "Of the season before", "Da temporada anterior", "The places are those of the season before", "As posições são as da temporada anterior", Bool),
];

/// A place given to a nation or a continent.
static NATION_PLACES: &[Field] = &[
    f("nation", "Nation", "País", "The nation, by its file or by its name in the database", "O país, pelo arquivo ou pelo nome na base", OneOf(&[Nation, NationName])).always(),
    f("places", "Places", "Vagas", "How many places it has", "Quantas vagas tem", Int(0, 64)),
    f("groups", "Groups", "Grupos", "Clubs that enter in the groups", "Clubes que entram nos grupos", Int(0, 64)),
    f("first_round", "First round", "Primeira fase", "Clubs that enter in the first round", "Clubes que entram na primeira fase", Int(0, 64)),
    f("qualifying", "Qualifying", "Classificatória", "Clubs that enter in the qualifying round", "Clubes que entram na fase classificatória", Int(0, 64)),
    f("qualifying_3", "Third qualifying phase", "3ª fase classificatória", "Clubs that enter in it", "Clubes que entram nela", Int(0, 64)),
    f("qualifying_2", "Second qualifying phase", "2ª fase classificatória", "Clubs that enter in it", "Clubes que entram nela", Int(0, 64)),
    f("qualifying_1", "First qualifying phase", "1ª fase classificatória", "Clubs that enter in it", "Clubes que entram nela", Int(0, 64)),
    f("from", "Who goes", "Quem vai", "Where its clubs come from, the first ones first; without it, as the game picks them", "De onde vêm os clubes dele, os primeiros antes; sem isso, como o jogo escolhe", List(&Group(WHO_GOES))),
];

pub static ENTRANT: &[Field] = &[
    f("from", "From", "De onde", "The competition, or the clubs of a nation, they come from", "A competição, ou os clubes de um país, de onde vêm", FROM),
    f("winner", "The champion", "O campeão", "The winner of the last edition", "O vencedor da última edição", Bool),
    f("runner_up", "The runner-up", "O vice", "The second of the last edition", "O segundo da última edição", Bool),
    f("third", "The third", "O terceiro", "The third of the last edition", "O terceiro da última edição", Bool),
    f("positions", "Places", "Posições", "Places of the final table: 1, 2, 5; 1-4; 6..; all", "Posições da tabela final: 1, 2, 5; 1-4; 6..; todas", Positions),
    f("round", "Enters in", "Entra em", "The round they enter, from 1, or its name", "A fase em que entram, a partir de 1, ou o nome dela", OneOf(&[Int(0, 32), Choice(&[
        ("first_round", "First round", "Primeira fase"),
        ("second_round", "Second round", "Segunda fase"),
        ("qualifying", "Qualifying", "Fase classificatória"),
        ("groups", "Groups", "Grupos"),
        ("quarter_finals", "Quarter-finals", "Quartas de final"),
    ])])),
    f("stage", "Enters in the stage", "Entra na etapa", "The stage they enter", "A etapa em que entram", Choice(&[("first_group_stage", "First group stage", "Primeira fase de grupos")])),
    f("clubs", "Clubs", "Clubes", "Clubs picked one by one", "Clubes escolhidos um a um", List(&CLUB_OR_NAME)),
    f("repeat", "Already has a place", "Já tem vaga", "Who takes the place of a club that is already in; several, the first that has somebody", "Quem fica com a vaga de um clube que já entrou; vários, o primeiro que tiver alguém", OneOf(&[REPEAT, List(&REPEAT)])),
    f("if_same_club", "Champion of both", "Campeão das duas", "Who enters when one club won both competitions", "Quem entra quando um clube venceu as duas competições", Group(OTHER_SOURCE)).first(r#"{"from": "", "runner_up": true}"#),
    f("fallback", "Otherwise", "Senão", "Who enters when the competition is turned off", "Quem entra quando a competição está desligada", FROM),
    // filters
    f("came_from", "In the season before in", "Na temporada anterior em", "Only the clubs that were in this division in the season before", "Só os clubes que estavam nesta divisão na temporada anterior", AMONG),
    f("section", "Group or section", "Grupo ou seção", "Only the clubs that play in this group or section", "Só os clubes que jogam neste grupo ou nesta seção", AMONG),
    f("continental", "In the continental cup", "Na copa continental", "Only the clubs that are in this continental cup this season", "Só os clubes que estão nesta copa continental nesta temporada", AMONG),
    f("entry", "Round given by the game", "Fase dada pelo jogo", "Only the clubs the game's own distribution of the year put in these rounds of that cup, counted as it counts them", "Só os clubes que a distribuição do ano do próprio jogo pôs nestas fases daquela copa, contadas como ele conta", Positions),
    f("city", "City", "Cidade", "Only the clubs with their ground in one of these cities; the start of a name with * at the end", "Só os clubes com o estádio numa destas cidades; o começo do nome, com * no fim", OneOf(&[Text, List(&Text)])),
    f("nation", "Nation", "País", "Only clubs of this nation", "Só clubes deste país", Nation),
    f("continent", "Continent", "Continente", "Only teams of this continent", "Só times deste continente", CONTINENT),
    f("region", "Region", "Região", "Only clubs of this region or city", "Só clubes desta região ou cidade", OneOf(&[Text, List(&Text)])),
    f("places", "Places of other competitions", "Lugares de outras competições", "Who is in these places of other competitions, in this order, or of the last edition of this one, as the sides of a stage: \"uefa_x:2\", \"uefa_x:stage:3:1\", \"stage:0:1\"", "Quem está nestes lugares de outras competições, nesta ordem, ou da última edição desta, como os lados de uma fase: \"uefa_x:2\", \"uefa_x:stage:3:1\", \"stage:0:1\"", List(&Side)),
    f("nations", "Nations", "Países", "Only these nations, in this order, by their names in the database: their national teams or, in a competition of clubs, their clubs", "Só estes países, nesta ordem, pelos nomes na base: as seleções deles ou, numa competição de clubes, os clubes deles", List(&NationName)),
    f("max_per_nation", "At most of each nation", "No máximo de cada país", "The most clubs a nation has in the competition after this line", "O máximo de clubes que um país tem na competição depois desta linha", Int(1, 64)),
    f("exclude", "Leave out", "Deixar de fora", "Who does not enter by this line", "Quem não entra por esta linha", EXCLUDED),
    f("exclude_from_above", "Not those who came down", "Não os que caíram", "Leaves out the clubs relegated from the league above", "Deixa de fora os clubes rebaixados da liga de cima", Bool),
    f("order", "Order", "Ordem", "What puts the clubs in order", "O que põe os clubes em ordem", OneOf(&[ORDERS, Fixed])),
    f("count", "How many", "Quantos", "How many enter by this line; by year when it changes", "Quantos entram por esta linha; por ano quando muda", OneOf(&[Int(0, 512), Map(BY_YEAR, &Int(0, 512))])),
    f("count_each", "How many of each", "Quantos de cada", "How many enter from each source", "Quantos entram de cada origem", Int(0, 64)),
    f("max", "At most", "No máximo", "The most that enter by this line", "O máximo que entra por esta linha", Int(0, 512)),
    f("fill_to", "Fill up to", "Completar até", "Clubs enter until the cup has this many; by year when it changes", "Entram clubes até a copa ter este número; por ano quando muda", OneOf(&[Int(0, 512), Map(BY_YEAR, &Int(0, 512))])),
    f("total", "Total", "Total", "Entrants after this line", "Participantes depois desta linha", Int(0, 512)),
    f("to", "Up to the place", "Até a posição", "The last place that enters", "A última posição que entra", Int(0, 512)),
    f("best", "The best", "Os melhores", "How many of the best enter", "Quantos dos melhores entram", Int(0, 512)),
    f("shuffle_best", "Shuffle the best", "Embaralhar os melhores", "The best ones are drawn among themselves: three times this number, or three times how many enter", "Os melhores são sorteados entre si: três vezes este número, ou três vezes quantos entram", OneOf(&[Int(0, 512), Bool])),
    f("weighted", "By reputation", "Pela reputação", "In a draw, each club has a chance as large as its reputation", "Num sorteio, cada clube tem a chance do tamanho da reputação", Bool),
    f("swaps", "Drawn swaps", "Trocas sorteadas", "How many pairs of drawn places change clubs", "Quantos pares de lugares sorteados trocam de clube", Int(0, 9999)),
    f("shuffled", "Shuffled", "Embaralhados", "The order is drawn", "A ordem é sorteada", Bool),
    f("shuffled_with", "Shuffled with", "Embaralhados com", "Drawn together with the line before", "Sorteados junto com a linha anterior", Choice(&[("previous", "The line before", "A linha anterior")])),
    f("shuffle", "Shuffle", "Embaralho", "How the order is drawn", "Como a ordem é sorteada", Fixed),
    f("pool", "Drawn among", "Sorteados entre", "How many clubs the draw is among", "Entre quantos clubes é o sorteio", COUNTED).null("All of them", "Todos"),
    f("pots_of", "Pots of", "Potes de", "So many in a row are drawn among themselves", "Tantos em seguida são sorteados entre si", Int(1, 64)),
    f("read", "Clubs looked at", "Clubes examinados", "Only the first ones found, in the order of the database", "Só os primeiros achados, na ordem da base", Int(0, 9999)),
    f("in_front", "Ahead of the others", "À frente dos outros", "Each one enters before everyone, not after", "Cada um entra antes de todos, e não depois", Bool),
    f("one_drawn_to_round", "One of them enters in", "Um deles entra em", "One of these clubs, drawn, waits for this round, from 1", "Um destes clubes, sorteado, espera esta fase, a partir de 1", Int(1, 32)),
    f("mix", "Shuffle everyone", "Embaralhar todos", "Everyone who is in so far is drawn among themselves after this line", "Todos os que já entraram são sorteados entre si depois desta linha", Bool),
    f("sort_by_class", "In the order of the classes", "Na ordem das classes", "These places of the list, the highest class first", "Estes lugares da lista, da maior classe para a menor", Positions),
    f("cut", "Beyond the number", "Além do número", "What happens to those beyond the number", "O que acontece com os que passam do número", Choice(&[("excess", "Left out", "Ficam de fora")])),
    f("overflow", "Too many", "Se sobrarem", "Where those beyond the number go", "Para onde vão os que passam do número", Choice(&[("next_round", "The next round", "A fase seguinte")])),
    f("fill", "Places left", "Vagas que sobram", "Who takes them", "Quem fica com elas", OneOf(&[Choice(&[("empty_slots", "These clubs", "Estes clubes")]), Fixed])),
    // when
    f("season", "In which season", "Em que temporada", "Only the first season of the career, or the next ones", "Só a primeira temporada da carreira, ou as seguintes", Choice(&[("first", "The first", "A primeira"), ("after_first", "The next ones", "As seguintes")])),
    f("from_year", "From the year", "A partir do ano", "The line holds from this year on", "A linha vale a partir deste ano", Int(1990, 2100)),
    f("until", "Until the year", "Até o ano", "The line holds up to this year", "A linha vale até este ano", Int(1990, 2100)),
    f("if", "Only if", "Só se", "The condition for the line to hold", "A condição para a linha valer", OneOf(&[LOWER_DIVISIONS, Group(IF_CLUBS)])),
    f("if_year", "Only in the year", "Só no ano", "The line holds in this year", "A linha vale neste ano", Int(1990, 2100)),
    f("unless_year", "Not in the year", "Menos no ano", "The line does not hold in this year", "A linha não vale neste ano", Int(1990, 2100)),
    f("last_season", "Of the season before", "Da temporada anterior", "The places are those of the season before", "As posições são as da temporada anterior", Bool),
    f("same_year", "Of the same year", "Do mesmo ano", "The places are those of the same year", "As posições são as do mesmo ano", Bool),
    f("when", "When", "Quando", "The condition for the line", "A condição da linha", Choice(&[
        ("slot_empty", "The place is still empty", "O lugar ainda está vago"),
        ("names_missing", "Names of the list are missing", "Faltam nomes da lista"),
        ("all twelve state leagues complete", "All the state leagues have ended", "Todos os estaduais acabaram"),
    ])),
    f("if_selected", "If the nation is chosen", "Se o país foi escolhido", "The line holds when the nation is played in the career", "A linha vale quando o país é jogado na carreira", Bool),
    f("if_missing", "If there is none", "Se não houver", "Who enters when the source has nobody", "Quem entra quando a origem não tem ninguém", Fixed),
    f("if_no_selected_nation", "Without a chosen nation", "Sem país escolhido", "Who enters when no nation of the source is played", "Quem entra quando nenhum país da origem é jogado", Fixed),
    // cups of several nations
    f("holder", "The holder", "O atual campeão", "The champion of the last edition of this cup", "O campeão da última edição desta copa", Bool),
    f("hosts", "The hosts", "As sedes", "The national teams of the host countries; in a competition of clubs, their clubs", "As seleções dos países-sede; numa competição de clubes, os clubes deles", HOSTS_OF),
    f("by_nation", "Places by nation", "Vagas por país", "How many places each nation has", "Quantas vagas cada país tem", OneOf(&[List(&Group(NATION_PLACES)), Group(BY_NATION)])),
    f("by_nation_rank", "Places by ranking", "Vagas pelo ranking", "How many clubs of each band of the ranking enter each round", "Quantos clubes de cada faixa do ranking entram em cada fase", List(&Group(BY_RANK))),
    f("by_continent", "Places by continent", "Vagas por continente", "How many places each continent has", "Quantas vagas cada continente tem", OneOf(&[List(&Group(BY_CONTINENT)), Fixed])),
    f("by_region", "Places by region", "Vagas por região", "How many places each region has", "Quantas vagas cada região tem", List(&Group(&[
        f("region", "Region", "Região", "The name of the region", "O nome da região", Text).always(),
        f("places", "Places", "Vagas", "How many places it has", "Quantas vagas tem", Int(0, 64)).always(),
        f("from_best", "Drawn among the best", "Sorteadas entre os melhores", "How many of the best the draw is among", "Entre quantos dos melhores é o sorteio", Int(0, 512)),
    ]))),
    f("capacity", "Places of each round", "Vagas de cada fase", "How many clubs each round takes", "Quantos clubes cada fase recebe", Map(("Round", "Fase"), &Int(0, 512))),
    f("zones", "Zones", "Zonas", "How many places each zone has", "Quantas vagas cada zona tem", Group(&[
        f("east", "East", "Leste", "Places of the east", "Vagas do leste", Int(0, 512)),
        f("west", "West", "Oeste", "Places of the west", "Vagas do oeste", Int(0, 512)),
        f("east_nations", "Nations of the east", "Países do leste", "The list of the original", "A lista do original", Fixed),
    ])),
    f("minus", "Without", "Sem", "Who already has a place", "Quem já tem vaga", OneOf(&[List(&HAS_A_PLACE), HAS_A_PLACE])),
    f("in_quota", "Uses a place of the nation", "Usa uma vaga do país", "Counts among the places of its nation", "Conta entre as vagas do país dele", Bool),
    f("outside_quota", "Outside the nation's places", "Fora das vagas do país", "Does not count among the places of its nation", "Não conta entre as vagas do país dele", Bool),
    f("outside_bands", "Outside the ranking", "Fora do ranking", "Does not count in the bands of the ranking", "Não conta nas faixas do ranking", Bool),
    f("nation_loses_one", "The nation loses a place", "O país perde uma vaga", "The nation of the club gets one place less", "O país do clube fica com uma vaga a menos", Bool),
    f("losers_of", "Losers of", "Eliminados de", "Those knocked out of this round", "Os eliminados desta fase", Choice(&[
        ("qualifying_1", "First qualifying phase", "1ª fase classificatória"),
        ("qualifying_2", "Second qualifying phase", "2ª fase classificatória"),
        ("qualifying_3", "Third qualifying phase", "3ª fase classificatória"),
    ])),
    f("winners_of", "Winners of", "Vencedores de", "The champions of these competitions", "Os campeões destas competições", List(&Comp)),
    f("from_qualifying", "From the qualifiers", "Das eliminatórias", "Those who came through these qualifiers", "Os que passaram por estas eliminatórias", OneOf(&[Comp, List(&Comp)])),
    f("default_field", "Fixed list", "Lista fixa", "The teams when there is no qualified list", "Os times quando não há classificados", List(&NationName)),
    f("guests", "Guests", "Convidados", "The guest of each year", "O convidado de cada ano", Map(BY_YEAR, &NationName)),
    f("fair_play", "Fair play places", "Vagas por disciplina", "Places given to the best behaved nations", "Vagas dadas aos países mais disciplinados", Fixed),
    f("pairs", "Pairs", "Pares", "The ties, side by side", "Os confrontos, lado a lado", List(&List(&Group(&[
        f("region", "Region", "Região", "The team of this region", "O time desta região", Text),
        f("best_of", "Best of", "Melhor de", "The best club of this nation", "O melhor clube deste país", NationName),
        f("from", "From", "De onde", "The competition it comes from", "A competição de onde vem", FROM),
        f("winner", "The champion", "O campeão", "The champion of that competition", "O campeão dessa competição", Bool),
        f("count", "How many", "Quantos", "How many teams", "Quantos times", Int(0, 64)),
        f("different_nations", "From different nations", "De países diferentes", "Not two of the same nation", "Não dois do mesmo país", Bool),
    ])))),
    f("under_21", "Under 21", "Sub-21", "The under-21 teams", "As seleções sub-21", Bool),
    f("year_2000", "Teams of 2000", "Times de 2000", "The list of the 2000 edition", "A lista da edição de 2000", List(&NationName)),
    f("year_2001", "Teams of 2001", "Times de 2001", "The list of the 2001 edition", "A lista da edição de 2001", List(&NationName)),
    f("concacaf", "North American team", "Time da América do Norte", "How the North American team is chosen", "Como o time da América do Norte é escolhido", Fixed),
    f("england", "English team", "Time da Inglaterra", "How the English team is chosen", "Como o time da Inglaterra é escolhido", Fixed),
    f("europe_second", "Second European", "Segundo europeu", "The competition the second European club comes from", "A competição de onde vem o segundo clube europeu", Comp),
    f("rounds_by_nation_order", "Round by the ranking", "Fase pelo ranking", "The round by the place of the nation", "A fase pela posição do país", Fixed),
    // cups of the states
    f("mode", "Mode", "Modo", "How the places of the states are given", "Como as vagas dos estados são dadas", Choice(&[
        ("state_champions", "State champions", "Campeões estaduais"),
        ("state_places", "Fixed place per state", "Vaga fixa por estado"),
        ("state_quota_fill", "Number of places per state", "Número de vagas por estado"),
    ])),
    f("states", "States", "Estados", "The state leagues and the place of each one", "Os estaduais e a vaga de cada um", OneOf(&[List(&Comp), List(&Group(STATE))])),
    f("steps", "Steps", "Passos", "The steps that give the places, in order", "Os passos que dão as vagas, em ordem", List(&Group(&[
        f("each_state", "Each state", "Cada estado", "How many places each state has", "Quantas vagas cada estado tem", List(&Group(&[
            f("state", "State league", "Estadual", "The league of the state", "O campeonato do estado", Comp).always(),
            f("quota", "Places", "Vagas", "How many places it has", "Quantas vagas tem", Int(0, 64)).always(),
        ]))),
        f("from", "From", "De onde", "The competition they come from", "A competição de onde vêm", Comp),
        f("positions", "Places", "Posições", "Places of the final table", "Posições da tabela final", Positions),
        f("quota", "Within the state's places", "Dentro das vagas do estado", "Counts among the places of the state", "Conta entre as vagas do estado", Bool),
        f("note", "Note", "Nota", "Note of whoever made the file", "Nota de quem fez o arquivo", Fixed),
    ]))),
    f("slot", "Place in the list", "Lugar na lista", "The place of the entry list they take", "O lugar que ocupam na lista de participantes", Nth(0, 512)),
    f("slots", "Places in the list", "Lugares na lista", "Who takes each place", "Quem fica com cada lugar", Fixed),
    f("sizes", "Sizes", "Tamanhos", "The size of each group of the list", "O tamanho de cada grupo da lista", List(&Int(1, 64))),
    f("positions_in_groups", "Places in the groups", "Posições nos grupos", "Places of each group that enter", "Posições de cada grupo que entram", List(&Int(1, 64))),
    f("place", "Place", "Posição", "The place that gives the entry", "A posição que dá a vaga", OneOf(&[Int(0, 64), Fixed])),
    f("plus", "And also", "E também", "Clubs of another competition added to these", "Clubes de outra competição somados a estes", Group(&[
        f("from", "From", "De onde", "The competition they come from", "A competição de onde vêm", Comp).always(),
        f("count", "How many", "Quantos", "How many clubs", "Quantos clubes", Int(0, 64)).always(),
        f("group", "Group", "Grupo", "The group they join", "O grupo a que se juntam", Nth(0, 64)),
    ])),
    f("promoted", "The promoted", "Os que subiram", "The clubs that came up", "Os clubes que subiram", Bool),
    f("relegated", "The relegated", "Os que caíram", "The clubs that came down", "Os clubes que caíram", Bool),
    f("amateur", "Amateur clubs", "Clubes amadores", "Only amateur clubs", "Só clubes amadores", Bool),
    f("from_cfa", "From the French CFA", "Do CFA francês", "The clubs of the French CFA", "Os clubes do CFA francês", Bool),
    f("linked_to", "Linked to", "Ligados a", "Clubs linked to this competition", "Clubes ligados a esta competição", Group(COMP_REF)),
    f("by", "By", "Por", "Which division of the club decides", "Qual divisão do clube decide", Choice(&[("reserve_division", "The second one (state league)", "A segunda (estadual)")])),
    f("band", "Band", "Faixa", "The band the clubs come from", "A faixa de onde vêm os clubes", Fixed),
    // the record of the original
    f("class", "Class in the draw", "Classe no sorteio", "What the draw goes by, as in the original", "Pelo que o sorteio se guia, como no original", DRAW_CLASS),
    f("class_if", "Another class for", "Outra classe para", "The clubs of this line that also come from here, and their class in the draw", "Os clubes desta linha que também vêm daqui, e a classe deles no sorteio", Group(OTHER_SOURCE)).first(r#"{"from": "", "winner": true, "class": 1}"#),
    f("seed", "Strength in the draw", "Força no sorteio", "The strength the original gives them in the draw", "A força que o original dá a eles no sorteio", OneOf(&[Int(0, 9999), Fixed])),
    f("status", "Mark", "Marca", "The mark the original gives them", "A marca que o original dá a eles", Int(0, 99)),
    f("club_key", "Club of the original", "Clube do original", "A fixed club of the original program", "Um clube fixo do programa original", Fixed),
    f("key", "Key of the original", "Chave do original", "A fixed key of the original program", "Uma chave fixa do programa original", Fixed),
    f("replaced_by", "Replaced by", "Trocado por", "Who takes the place later", "Quem fica com o lugar depois", Fixed),
    f("defect", "Defect of the original", "Defeito do original", "A defect kept as in the original", "Um defeito mantido como no original", Fixed),
    f("source", "Source", "Origem", "Where it is in the original", "Onde está no original", Fixed),
    f("stored_by", "Stored by", "Guardado por", "Where the original keeps it", "Onde o original guarda", Fixed),
    f("written_by", "Written by", "Escrito por", "Where the original writes it", "Onde o original escreve", Fixed),
    f("note", "Note", "Nota", "Note of whoever made the file", "Nota de quem fez o arquivo", Fixed),
];

static BY_NATION: &[Field] = &[
    f("nations", "Nations", "Países", "The places of each nation", "As vagas de cada país", List(&Group(NATION_PLACES))),
    f("max_nations", "Nations at most", "Países no máximo", "How many nations may have a place", "Quantos países podem ter vaga", Int(0, 256)),
    f("others", "Other nations", "Outros países", "Places of each of the others", "Vagas de cada um dos outros", Int(0, 64)),
    f("one", "With one place", "Com uma vaga", "Nations with a single place", "Países com uma vaga só", List(&NationName)),
    f("zero", "Without a place", "Sem vaga", "Nations without a place", "Países sem vaga", List(&NationName)),
    f("others_by_rank", "Others by the ranking", "Outros pelo ranking", "Places by the band of the ranking", "Vagas pela faixa do ranking", Fixed),
    f("england", "England", "Inglaterra", "The places of England", "As vagas da Inglaterra", Fixed),
    f("year_2001", "In 2001", "Em 2001", "Places of each nation in 2001", "Vagas de cada país em 2001", Map(BY_NATION_NAME, &Int(0, 64))),
];

static BY_RANK: &[Field] = &[
    f("ranks", "Ranking", "Ranking", "The first and the last nation of the band", "O primeiro e o último país da faixa", Tuple(&[
        f("first", "From", "Do", "The first nation of the band", "O primeiro país da faixa", Int(1, 256)),
        f("last", "To", "Ao", "The last nation of the band", "O último país da faixa", Int(1, 256)).null("The last one", "O último"),
    ])).always(),
    f("groups", "Groups", "Grupos", "Clubs that enter in the groups", "Clubes que entram nos grupos", Int(0, 64)),
    f("first_round", "First round", "Primeira fase", "Clubs that enter in the first round", "Clubes que entram na primeira fase", Int(0, 64)),
    f("qualifying", "Qualifying", "Classificatória", "Clubs that enter in the qualifying round", "Clubes que entram na fase classificatória", Int(0, 64)),
    f("qualifying_1", "First qualifying phase", "1ª fase classificatória", "Clubs that enter in it", "Clubes que entram nela", Int(0, 64)),
    f("qualifying_2", "Second qualifying phase", "2ª fase classificatória", "Clubs that enter in it", "Clubes que entram nela", Int(0, 64)),
    f("qualifying_3", "Third qualifying phase", "3ª fase classificatória", "Clubs that enter in it", "Clubes que entram nela", Int(0, 64)),
];

static BY_CONTINENT: &[Field] = &[
    f("continent", "Continent", "Continente", "The continent, by its name in the database", "O continente, pelo nome na base", CONTINENT).always(),
    f("places", "Places", "Vagas", "How many places it has", "Quantas vagas tem", Int(0, 64)).always(),
    f("host", "Host", "Sede", "Places when it is the host", "Vagas quando é a sede", Int(0, 64)),
    f("winner", "The champion", "O campeão", "The champion of the competition", "O campeão da competição", Bool),
    f("from", "From", "De onde", "The competition it comes from", "A competição de onde vem", FROM),
];

static STATE: &[Field] = &[
    f("state", "State league", "Estadual", "The league of the state", "O campeonato do estado", Comp).always(),
    f("slot", "Place in the list", "Lugar na lista", "The place of the entry list", "O lugar na lista de participantes", Nth(0, 512)),
    f("group", "Group", "Grupo", "The group", "O grupo", Nth(0, 64)),
    f("cap", "At most", "No máximo", "The most clubs of the state", "O máximo de clubes do estado", Int(0, 64)),
];

/// The continental places of a league, as the converted files hold them.
pub static CONTINENTAL_ENTRANTS: &[Field] = &[
    f("continental", "Continental places", "Vagas continentais", "The places this competition gives", "As vagas que esta competição dá", List(&Group(&[
        f("competition", "Competition", "Competição", "Where the places are", "Onde são as vagas", Text).always(),
        f("slots", "Places", "Vagas", "Who takes each place, in order", "Quem fica com cada vaga, em ordem", List(&Text)).always(),
        f("separate", "On its own", "Avulsa", "Does not share the places with the others", "Não divide as vagas com as outras", Bool),
        f("id", "Variable of the original", "Variável do original", "An address of the original program", "Um endereço do programa original", Fixed),
        f("vtable", "Table of the original", "Tabela do original", "An address of the original program", "Um endereço do programa original", Fixed),
    ]))),
    f("extra", "Kept as it came", "Guardado como veio", "Values without a field yet", "Valores ainda sem campo", Fixed),
];

pub static DEAL: &[Field] = &[
    f("entries", "Entrants", "Participantes", "The first and the last of the list the step is for; without it, all of them", "O primeiro e o último da lista a que o passo se aplica; sem isso, todos", List(&Int(1, 512))),
    f("sort", "Order", "Ordem", "What puts them in order", "O que os põe em ordem", SORT),
    f("shuffle", "Shuffled", "Embaralhados", "All of them drawn", "Todos sorteados", Bool),
    f("shuffle_each", "Shuffled in lots of", "Embaralhados de tantos em tantos", "So many at a time, each lot by itself", "Tantos por vez, cada lote à parte", Int(1, 512)),
    f("pots", "Groups filled together", "Grupos preenchidos juntos", "A club for each of so many groups in turn, until they are full", "Um clube para cada um destes grupos por vez, até encher", Int(1, 64)),
    APART, MOST,
    f("note", "Note", "Nota", "A note of whoever made the file", "Uma nota de quem fez o arquivo", Text),
];

pub static ENTRANTS_RULES: &[Field] = &[
    f("mode", "Mode", "Modo", "How the places of the continent are worked out", "Como as vagas do continente são calculadas", Choice(&[
        ("uefa_seeding", "UEFA coefficients", "Coeficientes da UEFA"),
        ("conmebol_seeding", "CONMEBOL nations", "Países da CONMEBOL"),
    ])),
    f("coefficient", "Coefficient", "Coeficiente", "How the coefficient is worked out", "Como o coeficiente é calculado", Fixed),
    f("points", "Points of the coefficient", "Pontos do coeficiente", "Points of each result", "Pontos de cada resultado", Group(&[
        f("win", "Win", "Vitória", "Points for a win", "Pontos por vitória", Int(0, 10)),
        f("draw", "Draw", "Empate", "Points for a draw", "Pontos por empate", Int(0, 10)),
        f("group_entry", "Reaching the groups", "Chegar aos grupos", "Points for reaching the groups", "Pontos por chegar aos grupos", Int(0, 10)),
    ])),
    f("rollover", "Renewed", "Renovadas", "When the places are worked out again", "Quando as vagas são calculadas de novo", Fixed),
    f("club_pool", "Clubs", "Clubes", "The clubs that are looked at", "Os clubes que são examinados", Fixed),
    f("screen_counts", "Places on the screen", "Vagas na tela", "The places by ranking shown on the screens", "As vagas pelo ranking mostradas nas telas", Map(("Cup", "Copa"), &List(&Group(&[
        f("ranks", "Ranking", "Ranking", "The first and the last nation of the band", "O primeiro e o último país da faixa", Tuple(&[
            f("first", "From", "Do", "The first nation of the band", "O primeiro país da faixa", Int(1, 256)),
            f("last", "To", "Ao", "The last nation of the band", "O último país da faixa", Int(1, 256)),
        ])).always(),
        f("places", "Places", "Vagas", "How many places it has", "Quantas vagas tem", Int(0, 64)).always(),
    ])))),
    f("screen_counts_note", "Note on the places", "Nota sobre as vagas", "Note of whoever made the file", "Nota de quem fez o arquivo", Fixed),
    f("see", "Explained in", "Explicado em", "The file that holds the rule", "O arquivo que traz a regra", Comp),
    f("total", "Total", "Total", "How many clubs enter the cup", "Quantos clubes entram na copa", Int(0, 512)),
    f("european", "European places", "Vagas europeias", "How many clubs in Europe enter later, and from which leagues", "Quantos clubes que jogam na Europa entram depois, e de quais ligas", Fixed),
    f("european_cap", "European clubs at most", "Europeus no máximo", "The most clubs that enter as European; 99 is all of them", "O máximo de clubes que entram como europeus; 99 são todos", Int(0, 99)),
    f("order", "Order", "Ordem", "The routine of the original that puts them in order", "A rotina do original que os ordena", Fixed),
    f("passes", "Passes", "Passadas", "The lists that enter, one after the other", "As listas que entram, uma depois da outra", Fixed),
    f("placed", "Placed clubs", "Colocados", "Clubs that enter by their place", "Clubes que entram pela posição", Fixed),
    f("if_repeated", "Already in", "Já inscritos", "What happens to a club that is already in", "O que acontece com o clube que já entrou", Fixed),
    f("final_class", "Classes in the draw", "Classes no sorteio", "The class of each league in the draw", "A classe de cada liga no sorteio", Fixed),
    f("source", "Source", "Origem", "Where it is in the original", "Onde está no original", Fixed),
];

pub static HOSTS: &[Field] = &[
    f("mode", "Choice of the host", "Escolha da sede", "How the host is chosen", "Como a sede é escolhida", Choice(&[("bid_table", "Table of bids", "Tabela de candidaturas")])),
    f("bidding", "Bidding", "Candidaturas", "When the bids and the draw are", "Quando são as candidaturas e o sorteio", Fixed),
    f("decision_jitter_days", "Days around the decision", "Dias em torno da decisão", "The decision is drawn between these days before and after", "A decisão é sorteada entre estes dias antes e depois", Tuple(&[
        f("before", "Before", "Antes", "Days before, as a negative number", "Dias antes, em número negativo", Int(-365, 0)),
        f("after", "After", "Depois", "Days after", "Dias depois", Int(0, 365)),
    ])),
    f("editions", "Editions", "Edições", "The bids of each edition", "As candidaturas de cada edição", List(&Group(&[
        f("year", "Year", "Ano", "The year of the edition", "O ano da edição", Int(1990, 2100)).null("The other years", "Os outros anos").always(),
        f("bids", "Bids", "Candidaturas", "The nations of each bid, one or two; up to three bids, one of them drawn five years before", "Os países de cada candidatura, um ou dois; até três candidaturas, uma delas sorteada cinco anos antes", List(&List(&NationName))).always(),
        f("status", "Situation", "Situação", "Decided, or still to be: the bids open eight years before, and are drawn five years before", "Decidida, ou ainda por decidir: as candidaturas abrem oito anos antes, e o sorteio é cinco anos antes", Choice(&[
            ("fixed", "Decided", "Decidida"),
            ("closed", "Closed", "Encerrada"),
            ("open", "Open", "Aberta"),
            ("chosen:0", "First bid chosen", "Primeira candidatura escolhida"),
            ("chosen:1", "Second bid chosen", "Segunda candidatura escolhida"),
            ("chosen:2", "Third bid chosen", "Terceira candidatura escolhida"),
        ])).always(),
        f("decision", "Decision", "Decisão", "The day of the decision", "O dia da decisão", Date).null("None", "Nenhuma"),
    ]))),
    f("source", "Source", "Origem", "Where it is in the original", "Onde está no original", Fixed),
];

// ------------------------------------------------------------------------------------------------ turnover, variants and presets

/// A division, one section of it, or every other division of the country.
static RUNG: &[Field] = &[
    f("db", "Name in the database", "Nome na base", "A division without a file, by its name", "Uma divisão sem arquivo, pelo nome", CompName),
    f("db_aliases", "Other names", "Outros nomes", "Names in other databases, tried in this order", "Nomes em outras bases, procurados nesta ordem", List(&Text)),
    f("division", "Division", "Divisão", "The division the clubs are in", "A divisão em que os clubes estão", COMP_OR_REF),
    f("section", "Section", "Seção", "Only the ones of this section of it", "Só os desta seção dela", COMP_OR_REF),
    f("others", "All the others", "Todas as outras", "Every other division of the country's clubs", "Todas as outras divisões dos clubes do país", Bool),
];
/// One level of the ladder: a league, parallel leagues, or a division nobody plays.
static LEVEL: Kind = OneOf(&[Comp, Group(RUNG), List(&OneOf(&[Comp, Group(RUNG)]))]);

pub static TURNOVER: &[Field] = &[
    f("ladder", "Ladder of the divisions", "Escada das divisões", "The levels, from the top down, that exchange clubs; side by side, the parallel leagues of one level", "Os níveis, de cima para baixo, que trocam clubes; lado a lado, as ligas paralelas de um nível", List(&LEVEL)),
    f("by", "Division of the clubs", "Divisão dos clubes", "The clubs of these levels have them as their other division, as the ones of a state of Brazil", "Os clubes destes níveis os têm como a outra divisão deles, como os de um estado do Brasil", Choice(&[("reserve_division", "The second one (state league)", "A segunda (estadual)")])),
    f("same_year", "Changes division in the same year", "Troca de divisão no mesmo ano", "A league starts its season when the one beside it ends, with the clubs that have just gone down or up from it; the ones that go the other way move at the turnover. Yes: each level, with the relegated of the one above; or only between some leagues", "Uma liga começa a temporada quando a vizinha acaba, com os clubes que acabam de cair ou de subir dela; quem faz o caminho contrário vai na virada. Sim: cada nível, com os que caem do de cima; ou só entre algumas ligas", OneOf(&[Bool, List(&Tuple(&[
        f("from", "The one that ends", "A que acaba", "Its clubs play the other in the same year", "Os clubes dela jogam a outra no mesmo ano", Comp),
        f("to", "The one that starts then", "A que começa depois", "The league above or below it, whose first match is after the last one of the other", "A liga de cima ou de baixo dela, com o primeiro jogo depois do último da outra", Comp),
    ]))])),
    f("pairs", "Swap in pairs", "Troca aos pares", "Each club that goes up changes places with one that goes down; one answer for all, or one for each exchange from the top", "Cada clube que sobe troca de lugar com um que cai; uma resposta para todas, ou uma para cada troca, de cima para baixo", OneOf(&[Bool, List(&Bool)])),
    f("ground", "Up only with the ground", "Só sobe com o estádio", "The leagues a club goes up to only with the ground they ask for (or one its board makes to their measure); without it, it stays and the best placed of the relegated ones too", "As ligas a que um clube só sobe com o estádio que elas pedem (ou que a diretoria faça na medida); sem ele, fica, e o melhor dos rebaixados também", OneOf(&[Comp, List(&Comp)])),
    f("feeder", "From the divisions nobody plays", "Das divisões que ninguém joga", "How they send clubs up for the ones that go down to them", "Como elas mandam clubes para cima no lugar dos que caem nelas", Group(&[
        f("picks", "Drawn among", "Sorteados entre", "How many of the best by reputation the draw is among", "Entre quantos dos melhores pela reputação é o sorteio", Int(1, 512)),
        f("count", "How many", "Quantos", "How many come up; as many as go down when it is not said", "Quantos sobem; tantos quantos caem, quando não se diz", Int(0, 64)),
        f("weighted", "By reputation", "Pela reputação", "All of them are in the draw, each with a chance as large as its reputation", "Todos entram no sorteio, cada um com a chance do tamanho da reputação", Bool),
        f("to", "The relegated go to", "Os rebaixados vão para", "One division for all of them (of a list, the one of the level that feeds); the place of the club that came up when it is not said", "Uma divisão para todos (de uma lista, a do nível que alimenta); o lugar do clube que subiu, quando não se diz", LEVEL),
        f("one_each", "One of each division", "Um de cada divisão", "The best of each division first, or of each list of divisions that count as one", "Primeiro o melhor de cada divisão, ou de cada lista de divisões que contam como uma só", OneOf(&[Bool, List(&List(&COMP_OR_REF))])),
        f("to_each", "The relegated go, one by one, to", "Os rebaixados vão, um a um, para", "The division of each one, from the last of the table", "A divisão de cada um, a começar pelo último da tabela", List(&COMP_OR_REF)),
        f("b_teams", "B teams", "Times B", "Whether a B team may come up", "Se um time B pode subir", Choice(&[("never", "Never", "Nunca"), ("below_first_team", "Only below its first team", "Só abaixo do time principal")])),
    ])),
    f("areas", "Areas of the parallel divisions", "Áreas das divisões paralelas", "Each takes only the clubs with their ground near its city, and the ones without a city all the others: the relegated from above go to the one of their area", "Cada uma só recebe os clubes com o estádio perto da cidade dela, e as sem cidade todos os outros: quem cai de cima vai para a da área dele", List(&Group(&[
        f("division", "Division", "Divisão", "One of the parallel divisions of a level", "Uma das divisões paralelas de um nível", COMP_OR_REF).always(),
        f("city", "City", "Cidade", "By its name in the database; one where a club of the country plays", "Pelo nome na base; uma em que joga um clube do país", Text),
        f("km", "Distance", "Distância", "Up to how many km from the city", "Até quantos km da cidade", Int(0, 5000)),
    ]))),
    f("joins", "Clubs that join", "Clubes que entram", "A club that comes into this league in a season, whatever it played before", "Um clube que entra nesta liga numa temporada, jogasse o que jogasse antes", List(&Group(&[
        f("club", "Club", "Clube", "The club, or only its name in the database", "O clube, ou só o nome dele na base", CLUB_OR_NAME).always(),
        f("in", "In the season", "Na temporada", "The year the season starts", "O ano em que a temporada começa", Int(1990, 2100)).always(),
    ]))),
    f("regroup", "Parallel divisions", "Divisões paralelas", "The clubs of a level split again by the map", "Os clubes de um nível repartidos de novo pelo mapa", List(&Group(&[
        f("of", "Of the division", "Da divisão", "The division these are sections of, or one section of it to be split again", "A divisão de que estas são seções, ou uma seção dela para repartir de novo", LEVEL),
        f("divisions", "Divisions", "Divisões", "The parallel ones, in the order of the map", "As paralelas, na ordem do mapa", List(&COMP_OR_REF)).always(),
        f("by", "By", "Por", "What puts the clubs in order", "O que põe os clubes em ordem", Choice(&[("latitude", "Latitude, from the south", "Latitude, a partir do sul"), ("longitude", "Longitude, from the west", "Longitude, a partir do oeste")])).always(),
        f("as_the_game", "As the game does", "Como o jogo faz", "The game's own way for the divisions that have one (the German Regionalliga, the Spanish Second Division B, the Swedish Second Division), with as many clubs as it splits", "O jeito do próprio jogo para as divisões que têm um (a Regionalliga alemã, a Segunda B espanhola, a segunda divisão sueca), com tantos clubes quantos ele reparte", Bool),
        f("size", "Clubs in each", "Clubes em cada", "So many in each, in their order, until the clubs end; shared out evenly when it is not said", "Tantos em cada uma, na ordem delas, até os clubes acabarem; repartidos por igual, quando não se diz", Int(1, 512)),
        f("if", "Only if", "Só se", "When they are split again; every season when it is not said", "Quando são repartidas de novo; em toda temporada, quando não se diz", Choice(&[("held", "This career plays them", "Esta carreira as joga")])),
    ]))),
    f("at_start", "At the start of a career", "No começo da carreira", "Clubs the database keeps under a name that is no league's, moved to the division they play in", "Clubes que a base guarda sob um nome que não é de liga nenhuma, levados para a divisão em que jogam", List(&Group(&[
        f("from", "From", "De onde", "Where the database has them", "Onde a base os tem", OneOf(&[LEVEL, Group(&[
            f("outside", "Outside", "Fora de", "The country's clubs in any other division than these", "Os clubes do país em qualquer divisão que não estas", List(&COMP_OR_REF)).always(),
        ])])).always(),
        f("to", "To", "Para", "The division they play in", "A divisão em que jogam", COMP_OR_REF).always(),
        f("section", "Section", "Seção", "What becomes of the name they come from", "O que acontece com o nome de onde vêm", Choice(&[("from", "It is their section in the division", "É a seção deles na divisão")])).null("No section", "Nenhuma seção"),
    ]))),
    f("driver", "Drives the turnover", "Conduz a virada", "This competition moves the clubs of all the others", "Esta competição move os clubes de todas as outras", Bool),
    f("mode", "Mode", "Modo", "How the clubs are moved", "Como os clubes são movidos", Choice(&[("pyramid_chain", "Down the chain of leagues", "Pela corrente de ligas"), ("pairs", "In pairs", "Aos pares"), ("block", "All at once", "Em bloco")])),
    f("driven_by", "Moved by", "Movida por", "The competition that moves the clubs of this one", "A competição que move os clubes desta", Comp),
    f("led_by", "Led by", "Puxada por", "The top league of the chain", "A liga de cima da corrente", Comp),
    f("chain", "Chain of leagues", "Corrente de ligas", "The leagues, from the top down", "As ligas, de cima para baixo", List(&Comp)),
    f("swaps", "Swaps", "Trocas", "Pairs of leagues that exchange clubs", "Pares de ligas que trocam clubes", List(&Tuple(&[
        f("upper", "The one above", "A de cima", "Its last ones go down", "Os últimos dela caem", Comp),
        f("lower", "The one below", "A de baixo", "Its first ones go up", "Os primeiros dela sobem", Comp),
    ]))),
    f("access", "Access", "Acessos", "Pairs of leagues with clubs that only go up", "Pares de ligas com clubes que só sobem", List(&List(&Comp))),
    f("steps", "Steps", "Passos", "What the turnover does, in order", "O que a virada faz, em ordem", List(&OneOf(&[Choice(&[
        ("chain", "The chain of leagues", "A corrente de ligas"),
        ("caps", "The limits of each league", "Os limites de cada liga"),
        ("restart", "Start the leagues over", "Recomeçar as ligas"),
        ("rebuild", "Build the groups again", "Refazer os grupos"),
        ("conference", "The leagues below the last one", "As ligas abaixo da última"),
        ("brazilian_cup", "The places of the Brazilian Cup", "As vagas da Copa do Brasil"),
        ("serie_c_entry", "The entry of Série C", "A entrada da Série C"),
        ("state_exchange", "The exchange between states", "A troca entre os estaduais"),
    ]), Fixed]))),
    f("caps", "Limits", "Limites", "How many clubs may enter each league", "Quantos clubes podem entrar em cada liga", List(&Group(&[
        f("league", "League", "Liga", "The league with the limit", "A liga com o limite", COMP_OR_REF).always(),
        f("args", "Limits", "Limites", "The numbers of the original's rule", "Os números da regra do original", Fixed),
        f("if", "Only if", "Só se", "When the limit holds", "Quando o limite vale", Choice(&[("lowest", "It is of the last level this career plays", "É do último nível que esta carreira joga")])),
    ]))),
    f("restart", "Start over", "Recomeçam", "Competitions set up again after the turnover", "Competições montadas de novo depois da virada", List(&COMP_OR_REF)),
    f("bottom", "Below the last league", "Abaixo da última liga", "The last league and the one that feeds it", "A última liga e a que a alimenta", List(&COMP_OR_REF)),
    f("feeders", "Leagues below", "Ligas de baixo", "How many leagues feed the last one", "Quantas ligas alimentam a última", Int(0, 32)),
    f("swaps_if_unplayed", "Swaps without the league", "Trocas sem a liga", "What happens to a league that is not played", "O que acontece com uma liga que não é jogada", Fixed),
    f("serie_c_entry", "Entry of Série C", "Entrada da Série C", "Who enters the third division each season", "Quem entra na terceira divisão a cada temporada", Group(&[
        f("clubs", "Clubs", "Clubes", "How many clubs enter", "Quantos clubes entram", Int(0, 128)),
        f("shuffle_best", "Shuffle the best", "Embaralhar os melhores", "Among how many of the best", "Entre quantos dos melhores", Int(0, 512)),
        f("leave", "Who leaves", "Quem sai", "The clubs that give their places", "Os clubes que dão os lugares", Choice(&[("first_round_eliminated", "Those out in the first stage", "Os eliminados na primeira fase")])),
    ])),
    f("state_exchange", "Exchange between states", "Troca entre os estaduais", "Clubs that enter the state leagues", "Clubes que entram nos estaduais", Group(&[
        f("candidates", "Candidates", "Candidatos", "How many clubs are looked at", "Quantos clubes são examinados", Int(0, 9999)),
        f("order", "Order", "Ordem", "What puts them in order", "O que os põe em ordem", ORDERS),
        f("shuffle_best", "Shuffle the best", "Embaralhar os melhores", "Among how many of the best", "Entre quantos dos melhores", Int(0, 9999)),
    ])),
    f("nation", "Nation of the original", "País do original", "A variable of the original program", "Uma variável do programa original", Fixed),
    f("outside", "Outside", "Fora", "A variable of the original program", "Uma variável do programa original", Fixed),
    f("note", "Note", "Nota", "What the original's own code does otherwise", "O que o código próprio do original faz diferente", Fixed),
    f("source", "Source", "Origem", "Where it is in the original", "Onde está no original", Fixed),
];

/// When a change by year holds; the rest of it is made of the file's members, each over the file's own. Of the changes
/// that hold in a year, the last in the list wins.
pub static VARIANT: &[Field] = &[
    f("from", "From the year", "A partir do ano", "The first year it holds", "O primeiro ano em que vale", Int(1990, 2100)),
    f("until", "Until the year", "Até o ano", "The last year it holds", "O último ano em que vale", Int(1990, 2100)),
    f("when", "Only in", "Só em", "The years, or the format of the edition, it holds for", "Os anos, ou o formato da edição, em que vale", Choice(CONDITIONS)),
    f("stages", "Stages", "Fases", "The stages, or only the values of some of them", "As fases, ou só os valores de algumas delas", SOME_STAGES),
];

/// The stages one by one, each with only what it changes: in a list, or by their places in the file's.
static SOME_STAGES: Kind = OneOf(&[List(&Group(STAGE)), Map(BY_STAGE, &Group(STAGE))]);
/// The key of a map whose keys are the places of the stages in the file's list, from 0.
pub const BY_STAGE: Text2 = ("Stage", "Fase");

/// What a preset's patch may hold besides the file's blocks.
pub static PATCH: &[Field] = &[
    f("variants", "Changes by year", "Mudanças por ano", "Changes for some years, added to the file's", "Mudanças para alguns anos, somadas às do arquivo", List(&Patch(VARIANT))),
    f("cycle", "Editions", "Edições", "How often the competition is played", "De quanto em quanto tempo a competição é jogada", Group(CYCLE)),
    f("stages", "Stages", "Fases", "The stages, or only the values of some of them", "As fases, ou só os valores de algumas delas", SOME_STAGES),
];

pub static PRESET: &[Field] = &[
    f("label", "Name", "Nome", "The name shown to the player", "O nome mostrado ao jogador", Text).always(),
    f("name", "Code", "Código", "The name by which the options cite it", "O nome pelo qual as opções a citam", Text).always(),
    f("patch", "Values", "Valores", "The values it puts in place of the file's", "Os valores que ela põe no lugar dos do arquivo", Patch(PATCH)).null("Not filled in yet", "Ainda não preenchidos").always(),
    f("targets", "Also for", "Também para", "Other competitions it holds for", "Outras competições em que vale", List(&Comp)),
    f("with_the_hub", "On by itself", "Ligada sozinha", "It holds without being asked for in a new career with a competition of the hub, under the player's file; only the original library's do", "Vale sem ninguém pedir numa carreira nova com uma competição da central, por baixo do arquivo do jogador; só as da biblioteca original", Fixed),
    f("note", "Note", "Nota", "Note of whoever made the file", "Nota de quem fez o arquivo", Fixed),
    f("affects", "Changes", "Muda", "The value it changes in the original", "O valor que muda no original", Fixed),
    f("rule", "Kind of rule", "Tipo de regra", "How the original applies it", "Como o original a aplica", Fixed),
    f("source", "Source", "Origem", "Where it is in the original", "Onde está no original", Fixed),
    f("packs", "Season packs", "Pacotes de temporada", "The season packs of the options it belongs to", "Os pacotes de temporada das opções a que pertence", Fixed),
];
