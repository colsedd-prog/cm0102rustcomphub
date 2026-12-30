//! The competition hub (docs/COMPETITION_FILES.md), without the game: what the engine (`rust/`) and the
//! editor (`central-editor/`) both need. No dependencies.
//!
//! - `awards`: what each individual award of a nation goes by, and the seasons they are of.
//! - `calendar`: the calendar generator, a season's rounds and the conflicts between competitions.
//! - `country`: what the competitions of a nation take from its file.
//! - `entrants`: who plays a competition and the numbers of a knockout.
//! - `json`: the files' value, read, edited and written.
//! - `key_names`, `key_places`: the names the game looks for in the database, and where the original's has them.
//! - `lang`: the two languages of the texts shown to people.
//! - `library`: the original library (`central/biblioteca`), built in.
//! - `points`: the points a club begins with and the averages of several seasons.
//! - `mend`: what a competition that is broken is put right with.
//! - `nations`: the nations a list of a file says, by their files, their names or groups of them.
//! - `menu`: the menus of competitions as a person lays them out.
//! - `order`: the tie-breaks of a table that the game has no code for.
//! - `pairs`: who meets whom in a table where it is not everyone, and the draws that keep clubs apart.
//! - `saved`: the file a saved game has of a competition, read whole.
//! - `season`: what a file says in one season (its variants).
//! - `rules`: the rules a file may change, where the game keeps them and the values it takes.
//! - `rounds`: the rounds of a stage, checked, as the game keeps them.
//! - `sides`: the words by which a stage says who plays it.
//! - `table_view`: how the Table tab shows a table: its lines, its groups and its columns.
//! - `teams`: the youth teams of a competition, by their names.
//! - `discipline`: the card rules of the ruling bodies, read and judged.
//! - `schema`: the members of the files as a table: names, help, kinds and ranges.
//! - `database`: the names and IDs of a database (the game's `Data` folder), read only.
//! - `places`: which row of a renamed database is each competition and award, by its place in the files.
//! - `fit`: the pack that fits a database: the names it gives the competitions, and the leagues at the sizes it has.
//! - `pack`: files out to be shared and in from another person, each club looked for in the importer's database.
//! - `validate`: what is wrong with the files, for the player.

pub mod awards;
pub mod calendar;
pub mod country;
pub mod database;
pub mod discipline;
pub mod entrants;
pub mod fit;
pub mod json;
pub mod key_names;
pub mod key_places;
pub mod lang;
pub mod library;
pub mod mend;
pub mod menu;
pub mod nations;
pub mod order;
pub mod pack;
pub mod pairs;
pub mod places;
pub mod points;
pub mod ranking;
pub mod rounds;
pub mod rules;
pub mod schema;
pub mod saved;
pub mod season;
pub mod sides;
pub mod table_view;
pub mod teams;
pub mod validate;
