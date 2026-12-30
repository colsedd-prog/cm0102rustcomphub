//! `hub`: the competition hub's files from the command line (docs/COMPETITION_FILES.md, sections 10 and 11).
use cm0102_central::calendar::fill_all;
use cm0102_central::database::{Database, MANY_MISSING};
use cm0102_central::fit::fit;
use cm0102_central::json::{object, Json};
use cm0102_central::lang::{pick, Lang};
use cm0102_central::library::LIBRARY;
use cm0102_central::pack::{export, has_more, import_in, key_of, optional, original, over_made, valid_id, whole, write_ids, Unresolved};
use cm0102_central::validate::{validate, Level};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: (&str, &str) = (
    "hub: the files of the competition hub

  hub list [FILES OR FOLDERS]
      the files: id, name, nation, type and source
  hub validate [--data FOLDER] [FILES OR FOLDERS]
      what is wrong with them, against each other and the database of a Data folder
  hub ids --data FOLDER FILES OR FOLDERS
      writes the ID and the name of each club of the database into the files
  hub dates [--year YEAR] FILES OR FOLDERS
      writes the dates of the competitions that have none, from their \"dates\" and \"generator\" (section 4.1), the ones of a
      country together and clear of one another; the season is the one that begins in YEAR (2001)
  hub fit --data FOLDER [--names FILE] [--out PACK]
      the pack that makes the game play that database, whose competitions have other names or other numbers of clubs, and
      what it does; --names is a file with the names already known, as the names of the world file
  hub export --label NAME --era ERA [--data FOLDER] [--inactive ID,ID] --out PACK FILES, FOLDERS OR IDS
      one pack with the files, the clubs with the IDs and names of the database
  hub import PACK [--data FOLDER] [--replace] --out FOLDER
      the files of a pack, the clubs with the IDs of the database; --replace writes over the ones already there

Without files, list and validate read the original library, built in. --lang pt answers in Portuguese.
Exit code: 0 when all is well; 1 when validate finds errors, when ids, export or import leave clubs for you to choose, or when
the command could not be carried out.",
    "hub: os arquivos da central de competições

  hub list [ARQUIVOS OU PASTAS]
      os arquivos: id, nome, país, tipo e origem
  hub validate [--data PASTA] [ARQUIVOS OU PASTAS]
      o que há de errado neles, entre si e contra a base de uma pasta Data
  hub ids --data PASTA ARQUIVOS OU PASTAS
      escreve nos arquivos o ID e o nome de cada clube da base
  hub dates [--year ANO] ARQUIVOS OU PASTAS
      escreve as datas das competições que não as têm, pelos \"dates\" e \"generator\" delas (seção 4.1), as de um país juntas e
      sem choque entre si; a temporada é a que começa no ANO (2001)
  hub fit --data PASTA [--names ARQUIVO] [--out PACOTE]
      o pacote que faz o jogo rodar essa base, cujas competições têm outros nomes ou outros números de clubes, e o que ele
      faz; --names é um arquivo com os nomes já conhecidos, como os names do arquivo do mundo
  hub export --label NOME --era ÉPOCA [--data PASTA] [--inactive ID,ID] --out PACOTE ARQUIVOS, PASTAS OU IDS
      um pacote com os arquivos, os clubes com os IDs e os nomes da base
  hub import PACOTE [--data PASTA] [--replace] --out PASTA
      os arquivos de um pacote, os clubes com os IDs da base; --replace grava por cima dos que já existem

Sem arquivos, list e validate leem a biblioteca original, embutida. --lang en responde em inglês.
Código de saída: 0 quando está tudo certo; 1 quando o validate acha erros, quando ids, export ou import deixam clubes para você
escolher, ou quando o comando não pôde ser feito.",
);

/// A file read, from the disk or from inside a pack.
struct Doc {
    /// The key its name gives it; inside a pack, its id.
    key: String,
    shown: String,
    json: Json,
    in_pack: bool,
}

#[derive(Default)]
struct Args {
    data: Option<PathBuf>,
    out: Option<PathBuf>,
    label: Option<String>,
    era: Option<String>,
    inactive: Option<String>,
    names: Option<PathBuf>,
    year: Option<i32>,
    replace: bool,
    paths: Vec<String>,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match language(&args).and_then(|lang| run(&args, lang)) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(1)
        }
    }
}

/// The language of `--lang`, by its first part ("pt-BR" is "pt"); English without it.
fn language(args: &[String]) -> Result<Lang, String> {
    let Some(given) = args.windows(2).find(|w| w[0] == "--lang").map(|w| &w[1]) else { return Ok(Lang::En) };
    match given.to_lowercase().split(['-', '_']).next() {
        Some("en") => Ok(Lang::En),
        Some("pt") => Ok(Lang::Pt),
        _ => Err(format!("--lang {given}: the languages are en and pt / as línguas são en e pt")),
    }
}

fn run(args: &[String], lang: Lang) -> Result<bool, String> {
    let usage = || pick(lang, USAGE.0, USAGE.1).to_string();
    let mut a = Args::default();
    let mut words = args.iter();
    let command = words.next().ok_or_else(usage)?;
    while let Some(w) = words.next() {
        let mut value = || words.next().cloned().ok_or_else(|| format!("{} {w}\n\n{}", pick(lang, "a value is missing after", "falta um valor depois de"), usage()));
        match w.as_str() {
            "--lang" => drop(value()?),
            "--data" => a.data = Some(value()?.into()),
            "--out" => a.out = Some(value()?.into()),
            "--names" => a.names = Some(value()?.into()),
            "--year" => {
                let year = value()?;
                a.year = Some(year.parse().map_err(|_| format!("--year {year}: {}", pick(lang, "a year, such as 2026", "um ano, como 2026")))?);
            }
            "--label" => a.label = Some(value()?),
            "--era" => a.era = Some(value()?),
            "--inactive" => a.inactive = Some(value()?),
            "--replace" => a.replace = true,
            _ if w.starts_with("--") => return Err(format!("{} {w}\n\n{}", pick(lang, "unknown option", "opção desconhecida:"), usage())),
            _ => a.paths.push(w.clone()),
        }
    }
    let mut db = a.data.as_ref().map(|d| Database::open_in(d, lang)).transpose()?;
    if let (Some(db), Some(data)) = (&mut db, &a.data) {
        // the other names of its rows: from the world's file among the files given, else from the one of its game
        let of_the_game = std::path::absolute(data).ok().and_then(|d| Some(d.parent()?.join("central").display().to_string())).filter(|c| Path::new(c).is_dir());
        let files = a.paths.iter().cloned().chain(of_the_game).filter_map(|p| json_files(&[p]).ok()).flatten();
        let docs: Vec<Doc> = files.filter_map(|f| read(&[f.display().to_string()], lang).ok()).flatten().collect();
        db.learn(docs.iter().map(|d| &d.json));
    }
    let need = |what: &str| format!("{} {what}\n\n{}", pick(lang, "missing:", "falta:"), usage());
    match command.as_str() {
        "list" => {
            for d in read(&a.paths, lang)? {
                let json = whole(&d.json);
                let at = |p: &str| json.at(p).str().unwrap_or("-");
                let name = ["label", "new_competition.name", "identity.db"].iter().find_map(|p| cm0102_central::menu::text(json.at(p), lang)).unwrap_or("-");
                println!("{}\t{name}\t{}\t{}\t{}", d.key, at("identity.nation"), at(if at("kind") == "competition" { "class.type" } else { "kind" }), at("source"));
            }
            Ok(true)
        }
        "validate" => check(&a.paths, db.as_mut(), lang),
        "ids" => {
            let db = db.as_ref().ok_or_else(|| need("--data"))?;
            if a.paths.is_empty() {
                return Err(need(pick(lang, "the files", "os arquivos")));
            }
            ids(&a.paths, db, lang)
        }
        "dates" if a.paths.is_empty() => Err(need(pick(lang, "the files", "os arquivos"))),
        "dates" => dates(&a.paths, a.year.unwrap_or(2001), lang),
        "fit" => fit_out(&a, db.as_mut().ok_or_else(|| need("--data"))?, lang),
        "export" => send_out(&a, db.as_ref(), lang, &need),
        "import" => {
            let ([pack], Some(out)) = (&a.paths[..], &a.out) else { return Err(need("PACK, --out")) };
            bring_in(Path::new(pack), out, a.replace, db.as_ref(), lang)
        }
        _ => Err(usage()),
    }
}

fn parse(path: &Path, lang: Lang) -> Result<Json, String> {
    std::fs::read(path).map_err(|e| e.to_string()).and_then(|bytes| Json::read_in(&bytes, lang)).map_err(|e| format!("{}: {e}", path.display()))
}

fn write(path: &Path, json: &Json) -> Result<(), String> {
    std::fs::write(path, json.text()).map_err(|e| format!("{}: {e}", path.display()))
}

fn is_pack(json: &Json) -> bool {
    json.get("kind").str() == Some("pack")
}

/// The `.json` files of the paths: of a folder, its own in order and then those of the folders inside it.
fn json_files(paths: &[String]) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    for given in paths {
        let mut inside = vec![PathBuf::from(given)];
        let mut found = Vec::new();
        while let Some(p) = inside.pop() {
            if p.is_dir() {
                inside.extend(std::fs::read_dir(&p).map_err(|e| format!("{}: {e}", p.display()))?.flatten().map(|e| e.path()).filter(|x| x.is_dir() || x.extension().is_some_and(|x| x.eq_ignore_ascii_case("json"))));
            } else {
                found.push(p);
            }
        }
        // the card of a set of the catalogue ("_pacote.json") says what the set is, and is no file of the game
        found.retain(|f| f == Path::new(given) || !f.file_name().is_some_and(|n| n.to_string_lossy().starts_with('_')));
        found.sort();
        found.sort_by_key(|f| f.parent() != Some(Path::new(given)));
        out.extend(found);
    }
    Ok(out)
}

/// The key a file's name gives it: `<id>.json`, `nation_<id>.json`, or `nation.json` in the folder of the nation, as in the
/// library. A pack's is no competition's.
fn key_by_name(path: &Path, json: &Json) -> String {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
    match json.get("kind").str() {
        Some("nation") if stem == "nation" => key_of(json).unwrap_or(stem),
        Some("nation") => format!("nation:{}", stem.strip_prefix("nation_").unwrap_or(&stem)),
        Some("pack") => format!("pack:{}", stem.strip_prefix("pack_").unwrap_or(&stem)),
        _ => stem,
    }
}

/// The files of the paths, those inside packs too; an id of the original library stands for its file. Without paths, the
/// original library.
fn read(paths: &[String], lang: Lang) -> Result<Vec<Doc>, String> {
    let built_in = |f: &(&str, &str)| original(f.0).cloned().ok_or(String::new()).map(|json| Doc { key: f.0.to_string(), shown: f.0.to_string(), json, in_pack: false });
    if paths.is_empty() {
        return LIBRARY.iter().map(built_in).collect();
    }
    let mut out = Vec::new();
    for p in paths {
        if let Some(f) = LIBRARY.iter().find(|f| f.0 == p) {
            out.push(built_in(f)?);
            continue;
        }
        if !Path::new(p).exists() {
            return Err(format!("{p}: {}", pick(lang, "no such file, folder or id of the original library", "não há esse arquivo, pasta ou id da biblioteca original")));
        }
        for path in json_files(std::slice::from_ref(p))? {
            let json = parse(&path, lang)?;
            let shown = path.display().to_string();
            // one without an id is told with the pack
            for (key, f) in json.get("files").arr().iter().filter(|_| is_pack(&json)).filter_map(|f| Some((key_of(f)?, f))) {
                out.push(Doc { shown: format!("{shown} [{key}]"), key, json: f.clone(), in_pack: true });
            }
            out.push(Doc { key: key_by_name(&path, &json), shown, json, in_pack: false });
        }
    }
    Ok(out)
}

/// The files in the order the game takes them, the single ones before the packs, without the ones it leaves out: those of a
/// pack with the id of a file before them, returned with why.
fn in_force(docs: Vec<Doc>, lang: Lang) -> (Vec<Doc>, Vec<(String, String)>) {
    let (singles, packs): (Vec<Doc>, Vec<Doc>) = docs.into_iter().partition(|d| !d.in_pack && !is_pack(&d.json));
    let (mut kept, mut left_out, mut ids) = (Vec::new(), Vec::new(), HashMap::new());
    for d in singles.into_iter().chain(packs) {
        let id = key_of(&d.json);
        match id.as_ref().and_then(|id| ids.get(id)).filter(|_| d.in_pack) {
            Some(first) => left_out.push((d.shown, format!("{first} {}", pick(lang, "has the same id and is the one that holds: this one is left out.", "tem o mesmo id e é o que vale: este fica de fora.")))),
            None => {
                id.map(|id| ids.entry(id).or_insert(d.shown.clone()));
                kept.push(d);
            }
        }
    }
    (kept, left_out)
}

/// The findings of the files, over the ones the game makes for the database and the original library, as a new career reads them. A file
/// that does not read is an error and the others go on.
fn check(paths: &[String], mut db: Option<&mut Database>, lang: Lang) -> Result<bool, String> {
    let (mut docs, mut unread, mut told) = (Vec::new(), Vec::new(), Vec::new());
    if paths.is_empty() {
        docs = read(paths, lang)?;
    }
    for given in paths {
        let files = json_files(std::slice::from_ref(given))?;
        let inside = Path::new(given).is_dir() && files.iter().any(|f| f.parent() != Some(Path::new(given)));
        // the library itself has a folder for each nation
        if inside && !files.iter().any(|f| f.file_name().is_some_and(|n| n == "nation.json")) {
            told.push((Level::Warning, given.clone(), String::new(), pick(lang, "the game reads the files of the folder itself, not those of the folders inside it.", "o jogo lê os arquivos da própria pasta, não os das pastas dentro dela.").to_string()));
        }
        for path in files {
            match read(&[path.display().to_string()], lang) {
                Ok(d) => docs.extend(d),
                Err(e) => unread.push(e),
            }
        }
    }
    let count = docs.len() + unread.len();
    let (mut docs, left_out) = in_force(docs, lang);
    told.extend(left_out.into_iter().map(|(shown, why)| (Level::Warning, shown, String::new(), why)));
    let library = read(&[], lang)?;
    let given = object([("files", docs.iter().map(|d| d.json.clone()).collect::<Vec<Json>>().into())]);
    let made = db.as_deref_mut().filter(|_| !docs.is_empty()).map_or(Json::Null, |db| fit(db, &given, lang).pack);
    let db = db.as_deref();
    for d in docs.iter_mut() {
        let under = made.get("files").arr().iter().find(|m| key_of(m).as_ref() == Some(&d.key));
        d.json = under.and_then(|m| over_made(m, &d.json)).unwrap_or(std::mem::replace(&mut d.json, Json::Null));
    }
    let there = |key: &str| docs.iter().any(|d| key_of(&d.json).as_deref() == Some(key));
    let of_this: Vec<(String, &Json)> = made.get("files").arr().iter().filter_map(|m| Some((key_of(m)?, m))).filter(|m| !there(&m.0)).collect();
    let below = library.iter().filter(|l| !there(&l.key) && !of_this.iter().any(|m| m.0 == l.key));
    let off = object([("inactive", made.get("inactive").arr().to_vec().into())]);
    let files: Vec<(String, &Json)> = docs.iter().map(|d| (d.key.clone(), &d.json)).chain(of_this.iter().cloned()).chain(below.map(|d| (d.key.clone(), &d.json))).chain([(String::new(), &off)]).collect();
    let mine = |key: &str| docs.iter().any(|d| d.key == key);
    for f in validate(&files, &mine, db, lang) {
        let mut same = docs.iter().filter(|d| d.key == f.file);
        // of two files with one id, what is said of the id is said of the second
        let shown = if f.path == "id" { same.next_back() } else { same.next() }.map_or(f.file.clone(), |d| d.shown.clone());
        told.push((f.level, shown, f.path, f.message));
    }
    for e in &unread {
        println!("{} {e}", pick(lang, "ERROR", "ERRO"));
    }
    for (level, shown, path, message) in &told {
        let level = if *level == Level::Error { pick(lang, "ERROR", "ERRO") } else { pick(lang, "warning", "aviso") };
        println!("{level} {shown} {}: {message}", if path.is_empty() { "-" } else { path });
    }
    let missing = db.map_or(Vec::new(), Database::missing);
    if missing.iter().map(|m| m.1.len()).sum::<usize>() > MANY_MISSING {
        println!("{}", pick(lang, "This database has no row for these names the game looks for; \"names\", of the world's file, gives them the ones it has:",
            "Esta base não tem linha para estes nomes que o jogo procura; \"names\", do arquivo do mundo, dá a eles os que ela tem:"));
        for (kind, names) in &missing {
            println!("  {kind}: {}: {}", names.len(), names.join(", "));
        }
    }
    let errors = unread.len() + told.iter().filter(|t| t.0 == Level::Error).count();
    println!("{}: {count}, {}: {errors}, {}: {}", pick(lang, "files", "arquivos"), pick(lang, "errors", "erros"), pick(lang, "warnings", "avisos"), told.len() + unread.len() - errors);
    Ok(errors == 0)
}

fn ids(paths: &[String], db: &Database, lang: Lang) -> Result<bool, String> {
    let docs = read(paths, lang)?;
    let all: Vec<&Json> = docs.iter().map(|d| &d.json).collect();
    let mut missing = Vec::new();
    for path in json_files(paths)? {
        let before = parse(&path, lang)?;
        let mut json = before.clone();
        missing.extend(write_ids(&mut json, &all, db));
        if json != before {
            write(&path, &json)?;
            println!("{}", path.display());
        }
    }
    Ok(report(&missing, Some(db), lang))
}

/// Writes the dates of a season in the competitions without them, the ones of a country together; `true` when all have theirs.
fn dates(paths: &[String], year: i32, lang: Lang) -> Result<bool, String> {
    let docs = json_files(paths)?.into_iter().map(|p| Ok((parse(&p, lang)?, p))).collect::<Result<Vec<(Json, PathBuf)>, String>>()?;
    let of = |d: &Json| (d.get("kind").str() == Some("competition")).then(|| d.at("identity.nation").str().unwrap_or("").to_string());
    let mut well = true;
    for nation in docs.iter().filter_map(|d| of(&d.0)).collect::<BTreeSet<_>>() {
        let key = format!("nation:{nation}");
        let own = docs.iter().find(|d| key_of(&d.0).as_ref() == Some(&key)).map(|d| whole(&d.0).into_owned()).or_else(|| original(&key).cloned()).unwrap_or(Json::Null);
        let mine: Vec<&(Json, PathBuf)> = docs.iter().filter(|d| of(&d.0).as_ref() == Some(&nation)).collect();
        for ((json, path), made) in mine.iter().zip(fill_all(&mine.iter().map(|d| &d.0).collect::<Vec<_>>(), &own, year, lang)) {
            match made {
                Ok(made) if made != *json => {
                    write(path, &made)?;
                    println!("{}", path.display());
                }
                Ok(_) => {}
                Err(e) => {
                    well = false;
                    println!("{}: {e}", path.display());
                }
            }
        }
    }
    Ok(well)
}

/// The pack for a database, and what is in it.
fn fit_out(a: &Args, db: &mut Database, lang: Lang) -> Result<bool, String> {
    let names = a.names.as_ref().map(|n| parse(n, lang)).transpose()?.unwrap_or(Json::Null);
    let of_names = |j: &Json| ["competitions", "awards", "nations", "clubs"].iter().any(|k| j.has(k));
    if !names.is_null() && !of_names(&names) && !of_names(names.get("names")) && !names.get("files").arr().iter().any(|f| of_names(f.get("names")) || f.get("kind").str() == Some("competition")) {
        return Err(pick(lang, "the file of --names has no names", "o arquivo de --names não tem nomes").to_string());
    }
    let made = fit(db, &names, lang);
    made.said.iter().for_each(|line| println!("{line}"));
    if made.pack.is_null() {
        println!("{}", pick(lang, "This database needs no pack: the game plays it as it is.", "Esta base não precisa de pacote: o jogo a roda como está."));
        return Ok(true);
    }
    if let Some(out) = &a.out {
        write(out, &made.pack)?;
        println!("{}: {}: {}", out.display(), pick(lang, "files", "arquivos"), made.pack.get("files").arr().len());
    }
    Ok(true)
}

/// Tells the clubs left for the person to choose; `true` when there is none.
fn report(missing: &[Unresolved], db: Option<&Database>, lang: Lang) -> bool {
    for m in missing {
        let same_name: Vec<String> = db.map_or(Vec::new(), |db| db.clubs_named(&m.name)).iter().map(|c| c.id.to_string()).collect();
        let why = if same_name.is_empty() {
            pick(lang, "is not in this database: choose the club", "não está nesta base: escolha o clube").to_string()
        } else {
            format!("{} (ID {}): {}", pick(lang, "is the name of several clubs of this database", "é o nome de vários clubes desta base"), same_name.join(", "), pick(lang, "choose one", "escolha um"))
        };
        println!("{} {}: \"{}\"{} {why}", m.file, m.path, m.name, m.id.map_or(String::new(), |i| format!(" (ID {i})")));
    }
    missing.is_empty()
}

/// One pack with the files of the paths, with what the packs among them had besides their files, and what `--inactive` turns off.
fn send_out(a: &Args, db: Option<&Database>, lang: Lang, need: &dyn Fn(&str) -> String) -> Result<bool, String> {
    let (label, era) = (a.label.as_ref().ok_or_else(|| need("--label"))?, a.era.as_ref().ok_or_else(|| need("--era"))?);
    let out = a.out.as_ref().ok_or_else(|| need("--out"))?;
    if a.paths.is_empty() && a.inactive.is_none() {
        return Err(need(pick(lang, "the files", "os arquivos")));
    }
    let (docs, left_out) = in_force(if a.paths.is_empty() { Vec::new() } else { read(&a.paths, lang)? }, lang);
    for (shown, why) in &left_out {
        println!("{shown}: {why}");
    }
    // what an import refuses does not go out; the files of a pack are checked with it
    for d in docs.iter().filter(|d| !d.in_pack) {
        import_in(&d.json, None, lang).map_err(|e| format!("{}: {e}", d.shown))?;
    }
    let mut files: HashMap<String, &Doc> = HashMap::new();
    for (key, d) in docs.iter().filter_map(|d| Some((key_of(&d.json)?, d))) {
        if let Some(first) = files.insert(key, d) {
            return Err(format!("{}, {}: {}", first.shown, d.shown, pick(lang, "two files with one id", "dois arquivos com um id só")));
        }
    }
    let had = |k: &str| docs.iter().filter(|d| is_pack(&d.json)).flat_map(|d| d.json.get(k).arr()).cloned().collect::<Vec<Json>>();
    let (mut off, presets) = (had("inactive"), had("presets"));
    for id in a.inactive.iter().flat_map(|i| i.split(',')).map(|i| i.trim()).filter(|i| !i.is_empty()) {
        if !optional(id, files.get(id).map_or(&Json::Null, |d| &d.json)) {
            return Err(format!("--inactive {id}: {}", pick(lang, "this is not a competition that may be turned off", "esta não é uma competição que pode ser desligada")));
        }
        off.push(id.into());
    }
    let mut asks = Json::Obj(Vec::new()); // of the options of the game: of two packs that ask for one, the first
    for (option, v) in docs.iter().filter(|d| is_pack(&d.json)).flat_map(|d| d.json.get("options").members()) {
        if !asks.has(option) {
            asks.set(option, v.clone());
        }
    }
    if files.is_empty() && off.is_empty() && presets.is_empty() && asks.members().is_empty() {
        return Err(pick(lang, "there is no competition and no nation in these files", "não há competição nem país nesses arquivos").to_string());
    }
    let mut pack = export(label, era, &docs.iter().filter(|d| key_of(&d.json).is_some()).map(|d| &d.json).collect::<Vec<_>>(), None);
    pack.set("inactive", off);
    pack.set("presets", presets);
    if !asks.members().is_empty() {
        pack.set("options", asks);
    }
    let missing = db.map_or(Vec::new(), |db| write_ids(&mut pack, &[], db));
    write(out, &pack)?;
    println!("{}: {}: {}, {}: {}", out.display(), pick(lang, "files", "arquivos"), pack.get("files").arr().len(), pick(lang, "clubs", "clubes"), pack.get("clubs").arr().len());
    Ok(report(&missing, db, lang))
}

/// Writes the files of a pack in a folder, each with the name the game looks for; what is not a file (`has_more`) stays in a
/// pack without files, whose name is not that of a competition. With `replace`, the one an older version of the pack left goes
/// away when this one has nothing for it.
fn bring_in(pack: &Path, out: &Path, replace: bool, db: Option<&Database>, lang: Lang) -> Result<bool, String> {
    let json = parse(pack, lang)?;
    let (files, mut missing) = import_in(&json, db, lang).map_err(|e| format!("{}: {e}", pack.display()))?;
    let rest = out.join(format!("pack_{}.json", json.get("id").str().filter(|i| valid_id(i)).unwrap_or("pack")));
    let has_rest = has_more(&json);
    let mut write_these: Vec<(PathBuf, Json)> = files.into_iter().map(|(key, f)| (out.join(format!("{}.json", key.replace(':', "_"))), f)).collect();
    if has_rest {
        let mut pack = json.clone();
        pack.set("files", Vec::new());
        if let Some(db) = db {
            missing.extend(write_ids(&mut pack, &write_these.iter().map(|w| &w.1).collect::<Vec<_>>(), db));
        }
        write_these.push((rest.clone(), pack));
    }
    if let Some((there, _)) = write_these.iter().find(|w| !replace && w.0.exists()) {
        return Err(format!("{} {}", there.display(), pick(lang, "is there already: --replace writes over it", "já existe: --replace grava por cima")));
    }
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    for (path, f) in &write_these {
        write(path, f)?;
    }
    if replace && is_pack(&json) && !has_rest && parse(&rest, lang).is_ok_and(|old| is_pack(&old) && old.get("files").arr().is_empty()) {
        std::fs::remove_file(&rest).map_err(|e| format!("{}: {e}", rest.display()))?;
        println!("{}: {}", rest.display(), pick(lang, "removed, because this version of the pack turns nothing off and brings no options", "apagado, porque esta versão do pacote não desliga nada e não traz opções"));
    }
    println!("{}: {}: {}, {}: {}", out.display(), pick(lang, "files", "arquivos"), write_these.len(), pick(lang, "clubs to choose", "clubes para escolher"), missing.len());
    Ok(report(&missing, db, lang))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Folder(PathBuf);

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    impl Folder {
        fn new(tag: &str) -> Folder {
            let folder = Folder(std::env::temp_dir().join(format!("hub_{tag}_{}", std::process::id())));
            std::fs::create_dir_all(&folder.0).unwrap();
            folder
        }

        fn at(&self, name: &str) -> String {
            self.0.join(name).display().to_string()
        }

        /// A file of the hub with these members after its header.
        fn put(&self, name: &str, text: &str) {
            std::fs::create_dir_all(self.0.join(name).parent().unwrap()).unwrap();
            std::fs::write(self.0.join(name), format!(r#"{{"format": "cm0102-central", "version": 2, {text}}}"#)).unwrap();
        }
    }

    fn hub(args: &[&str]) -> Result<bool, String> {
        run(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>(), Lang::En)
    }

    /// The competitions of a country without dates get them together; the ones written stay.
    #[test]
    fn dates_for_a_country() {
        let f = Folder::new("dates");
        let league = |id: &str, more: &str| format!(r#""kind": "competition", "id": "{id}", "identity": {{"nation": "eng"}}, "class": {{"type": "league"}}, "rules": {{"legs": 2}}, "table": {{"clubs": 4}}{more}"#);
        f.put("eng_x.json", &league("eng_x", r#", "dates": {"start": "15/08", "end": "20/05"}, "generator": {"weekdays": ["sat"], "breaks": [{"from": "20/12", "to": "05/01"}]}"#));
        f.put("eng_y.json", &league("eng_y", r#", "calendar": {"rounds": [{"date": "01/09", "year": 0, "weekday": "tue", "slot": "evening"}]}"#));
        assert_eq!(hub(&["dates", "--year", "2026", &f.at("")]), Ok(true));
        let of = |name: &str| Json::parse(&std::fs::read_to_string(f.at(name)).unwrap()).unwrap();
        let made = of("eng_x.json");
        let rounds = made.at("calendar.rounds").arr();
        assert_eq!((rounds.len(), rounds[0].get("weekday").str(), rounds[0].get("date").str()), (6, Some("sat"), Some("15/08")));
        assert_eq!(of("eng_y.json").at("calendar.rounds").arr().len(), 1);
        assert_eq!(hub(&["dates", "--year", "2026", &f.at("")]), Ok(true));
        assert_eq!(of("eng_x.json"), made);
        assert!(hub(&["dates"]).is_err() && hub(&["dates", "--year", "x", &f.at("")]).is_err());
    }

    /// Out of the library and into a folder: the files come back as they were, with what the pack turns off beside them,
    /// although the pack has the id of one of them.
    #[test]
    fn out_and_in() {
        let folder = Folder::new("out_and_in");
        let at = |name: &str| folder.at(name);
        assert!(hub(&["export", "--label", "Bra Cup", "--era", "2001", "--inactive", "bra_reg_rio, bra_reg_sp", "--out", &at("out.json"), "bra_cup", "nation:bra"]).unwrap());
        assert!(hub(&["import", &at("out.json"), "--out", &at("in")]).unwrap());
        let back = read(&[at("in")], Lang::En).unwrap();
        assert_eq!(back.iter().map(|d| d.key.as_str()).collect::<Vec<_>>(), ["bra_cup", "nation:bra", "pack:bra_cup"]);
        assert!(back[..2].iter().all(|d| original(&d.key) == Some(&d.json)) && back[2].json.get("inactive").arr().len() == 2);
        assert!(hub(&["import", &at("out.json"), "--out", &at("in")]).unwrap_err().contains("--replace"));
        assert_eq!((hub(&["validate", &at("in")]), hub(&["list", &at("in")])), (Ok(true), Ok(true)));
        std::fs::write(folder.0.join("in/broken.json"), "{").unwrap();
        assert_eq!((hub(&["validate", &at("in")]), hub(&["validate", &at("none")])), (Ok(false), Ok(false)));
        assert!([&[][..], &["ids", "bra_cup"], &["export", "bra_cup"], &["validate", "--dat", "x"], &["import", &at("none"), "--out", &at("in")]].iter().all(|a| hub(a).is_err()));
    }

    /// The game's order: a single file goes over the one of a pack, whatever their names, and that is no error; two single files
    /// with one id are.
    #[test]
    fn a_single_file_goes_over_a_pack() {
        let folder = Folder::new("order");
        folder.put("a_pack.json", r#""kind": "pack", "id": "a", "label": "A", "era": "2026", "files": [{"format": "cm0102-central", "version": 2, "kind": "competition", "id": "eng_prm", "rules": {"promotion": {"relegated": 9}}}]"#);
        folder.put("eng_prm.json", r#""kind": "competition", "id": "eng_prm", "rules": {"bench": 7}"#);
        let (kept, left_out) = in_force(read(&[folder.at("")], Lang::En).unwrap(), Lang::En);
        assert_eq!(kept.iter().map(|d| (d.key.as_str(), d.json.at("rules.bench").int())).collect::<Vec<_>>(), [("eng_prm", Some(7)), ("pack:a_pack", None)]);
        assert!(left_out.len() == 1 && left_out[0].0.ends_with("a_pack.json [eng_prm]") && left_out[0].1.contains("eng_prm.json has the same id and is the one that holds"), "{left_out:?}");
        assert_eq!(hub(&["validate", &folder.at("")]), Ok(true));
        // the one in force is the one that is wrong
        folder.put("eng_prm.json", r#""kind": "competition", "id": "eng_prm", "rules": {"promotion": {"relegated": 9}}"#);
        assert_eq!(hub(&["validate", &folder.at("")]), Ok(false));
        folder.put("eng_prm.json", r#""kind": "competition", "id": "eng_prm", "rules": {"bench": 7}"#);
        folder.put("inside/eng_prm.json", r#""kind": "competition", "id": "eng_prm", "rules": {"bench": 7}"#);
        assert_eq!(json_files(&[folder.at("")]).unwrap().iter().map(|f| f.file_name().unwrap().to_string_lossy()).collect::<Vec<_>>(), ["a_pack.json", "eng_prm.json", "eng_prm.json"]);
        assert_eq!(hub(&["validate", &folder.at("")]), Ok(false), "two single files with one id");
        assert!(hub(&["export", "--label", "x", "--era", "x", "--out", &folder.at("x"), &folder.at("")]).unwrap_err().contains("two files with one id"));
    }

    /// A pack that only turns competitions off goes out, comes in, and the next version of it takes back what it turned off.
    #[test]
    fn a_pack_without_files() {
        let folder = Folder::new("without_files");
        let out = |off: &str, more: &[&str]| hub(&[&["export", "--label", "P", "--era", "2026", "--inactive", off, "--out", &folder.at("p.json")], more].concat());
        assert_eq!(out("eng_charity", &[]), Ok(true));
        assert!(out("bra_reg_ri", &[]).unwrap_err().contains("--inactive bra_reg_ri") && out("eng_charity,eng_prm", &[]).unwrap_err().contains("--inactive eng_prm"));
        assert!(out("", &[]).unwrap_err().contains("no competition"));
        assert_eq!(hub(&["import", &folder.at("p.json"), "--out", &folder.at("in")]), Ok(true));
        let rest = folder.0.join("in/pack_p.json");
        assert_eq!(parse(&rest, Lang::En).unwrap().get("inactive").arr(), ["eng_charity".into()]);
        assert_eq!(hub(&["import", &folder.at("in/pack_p.json"), "--out", &folder.at("again")]), Ok(true));
        assert_eq!(out("", &["eng_first"]), Ok(true));
        assert_eq!(hub(&["import", &folder.at("p.json"), "--replace", "--out", &folder.at("in")]), Ok(true));
        assert!(!rest.exists() && folder.0.join("in/eng_first.json").exists());
        // the options of the game a pack needs go with it, out and in
        folder.put("needs.json", r#""kind": "pack", "id": "needs", "label": "N", "era": "2026", "files": [], "options": {"start_year": 2026}"#);
        assert_eq!(hub(&["export", "--label", "Asks", "--era", "2026", "--out", &folder.at("asks.json"), &folder.at("needs.json"), "eng_first"]), Ok(true));
        assert_eq!(hub(&["import", &folder.at("asks.json"), "--out", &folder.at("asked")]), Ok(true));
        assert_eq!(parse(&folder.0.join("asked/pack_asks.json"), Lang::En).unwrap().at("options.start_year").int(), Some(2026));
    }

    /// What an import would refuse does not go out, and the file that is wrong is named.
    #[test]
    fn what_does_not_go_out() {
        let folder = Folder::new("refused");
        folder.put("a/no_id.json", r#""kind": "competition""#);
        folder.put("b/p.json", r#""kind": "pack", "files": [{"format": "cm0102-central", "kind": "competition", "id": "eng_prm"}, {"format": "cm0102-central", "kind": "nation"}]"#);
        std::fs::write(folder.0.join("old.json"), r#"{"format": "cm0102-central", "version": 1, "kind": "competition", "id": "eng_prm"}"#).unwrap();
        for (files, why) in [("a", "no_id.json: This is not a competition or a nation with an id."), ("b", "p.json: files.1: This is not"), ("old.json", "old.json: The file is of version 1")] {
            let told = hub(&["export", "--label", "P", "--era", "2026", "--out", &folder.at("out.json"), "eng_first", &folder.at(files)]);
            assert!(told.as_ref().is_err_and(|e| e.contains(why)) && !folder.0.join("out.json").exists(), "{files}: {told:?}");
        }
    }

    /// `export`, `import` and `ids` against a small database: the clubs it has get their IDs, and one it does not have, or has two
    /// of, is left for the person, which the exit code says.
    #[test]
    fn the_clubs_left_to_choose() {
        let folder = Folder::new("clubs");
        for (file, size, names) in [("club.dat", 581, &["Chelsea", "Nacional", "Nacional", "Arsenal"][..]), ("nat_club.dat", 581, &["England"]), ("nation.dat", 290, &["England"]),
            ("club_comp.dat", 107, &["English Charity Shield"]), ("nation_comp.dat", 107, &["World Cup"]), ("continent.dat", 198, &["Europe"])] {
            let mut records = vec![0u8; size * names.len()];
            for (i, (name, r)) in names.iter().zip(records.chunks_exact_mut(size)).enumerate() {
                r[0] = i as u8;
                r[4..4 + name.len()].copy_from_slice(name.as_bytes());
            }
            std::fs::create_dir_all(folder.0.join("Data")).unwrap();
            std::fs::write(folder.0.join("Data").join(file), records).unwrap();
        }
        let (data, mine, pack) = (folder.at("Data"), folder.at("mine"), folder.at("p.json"));
        for (other, well) in [("Arsenal", true), ("Nowhere FC", false), ("Nacional", false)] {
            folder.put("mine/eng_charity.json", &format!(r#""kind": "competition", "id": "eng_charity", "entrants": [{{"clubs": ["chelsea", "{other}"]}}]"#));
            assert_eq!(hub(&["export", "--label", "P", "--era", "2026", "--data", &data, "--out", &pack, &mine]), Ok(well), "export {other}");
            assert_eq!(hub(&["import", &pack, "--data", &data, "--replace", "--out", &folder.at("in")]), Ok(well), "import {other}");
            assert_eq!(hub(&["ids", "--data", &data, &mine]), Ok(well), "ids {other}");
            for (file, at) in [("p.json", "files.0.entrants.0.clubs"), ("in/eng_charity.json", "entrants.0.clubs"), ("mine/eng_charity.json", "entrants.0.clubs")] {
                let clubs = parse(&folder.0.join(file), Lang::En).unwrap().at(at).clone();
                assert_eq!((clubs.at("0.id").int(), clubs.at("0.name").str(), clubs.at("1.id").int()), (Some(0), Some("Chelsea"), well.then_some(3)), "{file} {other}");
            }
        }
    }

    #[test]
    fn the_language() {
        let of = |lang: &str| language(&["list".to_string(), "--lang".to_string(), lang.to_string()]);
        assert_eq!((of("pt"), of("PT"), of("pt-BR"), of("en_US"), language(&[])), (Ok(Lang::Pt), Ok(Lang::Pt), Ok(Lang::Pt), Ok(Lang::En), Ok(Lang::En)));
        assert!(of("fr").is_err());
        let folder = Folder::new("language");
        std::fs::write(folder.0.join("x.json"), r#"{"points_win": 2,}"#).unwrap();
        assert!(parse(&folder.0.join("x.json"), Lang::Pt).unwrap_err().contains("linha 1, coluna"));
    }
}
