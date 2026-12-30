//! The members of a pack: files to be shared, and what goes with them.

use super::competition::{ABOUT, PRESET};
use super::Kind::*;
use super::{f, Field};

pub static PACK: &[Field] = &[
    f("format", "Format", "Formato", "The mark of the hub's files", "A marca dos arquivos da central", Fixed),
    f("version", "Version", "Versão", "The version of the format", "A versão do formato", Fixed),
    f("kind", "Kind of file", "Tipo de arquivo", "Competition, nation or pack", "Competição, país ou pacote", Fixed),
    f("id", "File", "Arquivo", "The name of the pack's file", "O nome do arquivo do pacote", Fixed),
    f("source", "Source", "Origem", "Where the values come from: the original game or a season", "De onde vêm os valores: o jogo original ou uma temporada", Text),
    f("status", "What is missing", "O que falta", "What the files do not describe yet", "O que os arquivos ainda não descrevem", Fixed),
    f("label", "Name", "Nome", "The name shown to the player", "O nome mostrado ao jogador", Text).always(),
    f("era", "Era", "Época", "The season or the years the pack is of", "A temporada ou os anos do pacote", Text).always(),
    f("about", "About it", "Sobre ele", "What a person who chooses the pack reads", "O que lê quem escolhe o pacote", Group(ABOUT)),
    f("files", "Files", "Arquivos", "The competitions and the nations of the pack", "As competições e os países do pacote", List(&Fixed)).always(),
    f("inactive", "Turned off", "Desligadas", "The competitions left out of the career", "As competições que ficam fora da carreira", List(&Text)),
    f("options", "Options it needs", "Opções de que precisa", "Options of the game's screens (NickPatcher and Rust Tweaks), by the key each has in options.cfg: they hold in the careers with this pack, whatever the player chose", "Opções das telas do jogo (NickPatcher e Rust Tweaks), pela chave que cada uma tem no options.cfg: valem nas carreiras com este pacote, seja qual for a escolha do jogador", Map(("Option", "Opção"), &OneOf(&[Int(0, 9_999), Bool, Text]))),
    f("presets", "Ready-made options", "Opções prontas", "Named sets of values for competitions", "Conjuntos de valores com nome para competições", List(&Group(PRESET))),
    f("clubs", "Clubs", "Clubes", "The clubs cited, with the IDs and the names of the database the pack was made on", "Os clubes citados, com os IDs e os nomes da base em que o pacote foi feito", List(&Club)),
];
