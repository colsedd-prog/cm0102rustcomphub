//! A JSON value: the hub's files, with the members of an object in the order they were written.
use crate::database::say;
use crate::lang::Lang;

/// Deeper than any hub file (the library's deepest is 10); a file made to overflow the stack is refused.
const MAX_DEPTH: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

static NULL: Json = Json::Null;

/// The text of a file as text editors save it: UTF-8, UTF-16 with its mark, or the Windows page (Latin letters), without the mark.
pub fn file_text(file: &[u8]) -> String {
    let wide = |pair: fn([u8; 2]) -> u16| String::from_utf16_lossy(&file[2..].chunks_exact(2).map(|c| pair([c[0], c[1]])).collect::<Vec<u16>>());
    let text = match file {
        [0xff, 0xfe, ..] => wide(u16::from_le_bytes),
        [0xfe, 0xff, ..] => wide(u16::from_be_bytes),
        _ => core::str::from_utf8(file).map_or_else(|_| file.iter().map(|&b| b as char).collect(), str::to_string),
    };
    text.trim_start_matches('\u{feff}').to_string()
}

impl Json {
    pub fn parse(s: &str) -> Result<Json, String> {
        Json::parse_in(s, Lang::En)
    }

    /// `parse`, with the error in the asked language.
    pub fn parse_in(s: &str, lang: Lang) -> Result<Json, String> {
        let b = s.trim_start_matches('\u{feff}').as_bytes();
        let mut p = Parser { b, i: 0, depth: 0, lang };
        p.ws();
        let v = p.value()?;
        p.ws();
        if p.i != b.len() {
            return p.err("text after the value", "há texto depois do fim do valor");
        }
        Ok(v)
    }

    /// Reads a file as text editors save it: UTF-8, UTF-16 with its mark, or the Windows page (Latin letters).
    pub fn read(file: &[u8]) -> Result<Json, String> {
        Json::read_in(file, Lang::En)
    }

    /// `read`, with the error in the asked language.
    pub fn read_in(file: &[u8], lang: Lang) -> Result<Json, String> {
        Json::parse_in(&file_text(file), lang)
    }

    /// The member `k` of an object (Null when absent or not an object).
    pub fn get(&self, k: &str) -> &Json {
        match self {
            Json::Obj(m) => m.iter().find(|(n, _)| n == k).map_or(&NULL, |(_, v)| v),
            _ => &NULL,
        }
    }

    /// Whether an object has the member `k` (a `null` member is there; an absent one is not).
    pub fn has(&self, k: &str) -> bool {
        matches!(self, Json::Obj(m) if m.iter().any(|(n, _)| n == k))
    }

    /// The value at a dotted path ("rules.promotion.relegated"); a number indexes a list ("stages.0.rounds").
    pub fn at(&self, path: &str) -> &Json {
        path.split('.').fold(self, |v, k| match v {
            Json::Arr(a) => k.parse::<usize>().ok().and_then(|i| a.get(i)).unwrap_or(&NULL),
            _ => v.get(k),
        })
    }

    /// The value at a dotted path, `None` when it is not there (a `null` is).
    pub fn find(&self, path: &str) -> Option<&Json> {
        path.split('.').try_fold(self, |v, k| match v {
            Json::Arr(a) => a.get(k.parse::<usize>().ok()?),
            Json::Obj(m) => m.iter().find(|(n, _)| n == k).map(|(_, v)| v),
            _ => None,
        })
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Json::Null)
    }

    pub fn int(&self) -> Option<i64> {
        match self {
            Json::Num(n) if n.fract() == 0.0 => Some(*n as i64),
            _ => None,
        }
    }

    pub fn num(&self) -> Option<f64> {
        match self {
            Json::Num(n) => Some(*n),
            _ => None,
        }
    }

    pub fn bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn arr(&self) -> &[Json] {
        match self {
            Json::Arr(a) => a,
            _ => &[],
        }
    }

    /// The members of an object, in the file's order.
    pub fn members(&self) -> &[(String, Json)] {
        match self {
            Json::Obj(m) => m,
            _ => &[],
        }
    }

    pub fn arr_mut(&mut self) -> Option<&mut Vec<Json>> {
        match self {
            Json::Arr(a) => Some(a),
            _ => None,
        }
    }

    /// The value at a dotted path, to be changed: the objects on the way are created, an index outside a list is `None`.
    pub fn at_mut(&mut self, path: &str) -> Option<&mut Json> {
        let mut v = self;
        for k in path.split('.') {
            if v.is_null() {
                *v = Json::Obj(Vec::new());
            }
            v = match v {
                Json::Arr(a) => a.get_mut(k.parse::<usize>().ok()?)?,
                Json::Obj(m) => {
                    let i = m.iter().position(|(n, _)| n == k).unwrap_or_else(|| {
                        m.push((k.to_string(), Json::Null));
                        m.len() - 1
                    });
                    &mut m[i].1
                }
                _ => return None,
            };
        }
        Some(v)
    }

    /// Writes `v` at a dotted path; whether there was a place for it.
    pub fn set(&mut self, path: &str, v: impl Into<Json>) -> bool {
        self.at_mut(path).map(|at| *at = v.into()).is_some()
    }

    /// Takes a member (or a list's item) out; whether it was there.
    pub fn remove(&mut self, path: &str) -> bool {
        let (parent, k) = match path.rsplit_once('.') {
            Some((p, _)) if self.at(p).is_null() => return false,
            Some((p, k)) => (self.at_mut(p), k),
            None => (Some(self), path),
        };
        match parent {
            Some(Json::Obj(m)) => m.iter().position(|(n, _)| n == k).map(|i| m.remove(i)).is_some(),
            Some(Json::Arr(a)) => k.parse::<usize>().ok().filter(|&i| i < a.len()).map(|i| a.remove(i)).is_some(),
            _ => false,
        }
    }

    /// The file's text: one space of indentation and accents as they are (Python's `json.dumps(indent=1,
    /// ensure_ascii=False)`, what the library's generators write), with the line end of the last line.
    pub fn text(&self) -> String {
        let mut out = String::new();
        self.write(&mut out, 0);
        out.push('\n');
        out
    }

    fn write(&self, out: &mut String, level: usize) {
        fn line(out: &mut String, level: usize) {
            out.push('\n');
            out.extend(core::iter::repeat_n(' ', level));
        }
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Num(n) if n.is_finite() => out.push_str(&n.to_string()),
            Json::Num(_) => out.push_str("null"), // JSON has no infinity
            Json::Str(s) => quote(out, s),
            Json::Arr(a) if a.is_empty() => out.push_str("[]"),
            Json::Obj(m) if m.is_empty() => out.push_str("{}"),
            Json::Arr(a) => {
                out.push('[');
                for (i, v) in a.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    line(out, level + 1);
                    v.write(out, level + 1);
                }
                line(out, level);
                out.push(']');
            }
            Json::Obj(m) => {
                out.push('{');
                for (i, (k, v)) in m.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    line(out, level + 1);
                    quote(out, k);
                    out.push_str(": ");
                    v.write(out, level + 1);
                }
                line(out, level);
                out.push('}');
            }
        }
    }
}

fn quote(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

impl From<i64> for Json {
    fn from(v: i64) -> Json {
        Json::Num(v as f64)
    }
}

impl From<f64> for Json {
    fn from(v: f64) -> Json {
        Json::Num(v)
    }
}

impl From<bool> for Json {
    fn from(v: bool) -> Json {
        Json::Bool(v)
    }
}

impl From<&str> for Json {
    fn from(v: &str) -> Json {
        Json::Str(v.to_string())
    }
}

impl From<String> for Json {
    fn from(v: String) -> Json {
        Json::Str(v)
    }
}

impl From<Vec<Json>> for Json {
    fn from(v: Vec<Json>) -> Json {
        Json::Arr(v)
    }
}

/// An object from its members: `object([("date", "18/08".into()), ("year", 0i64.into())])`.
pub fn object<const N: usize>(members: [(&str, Json); N]) -> Json {
    Json::Obj(members.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
    depth: usize,
    lang: Lang,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while matches!(self.b.get(self.i), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            self.i += 1;
        }
    }

    /// The error with its place in the file, as a person finds it in a text editor.
    fn err<T>(&self, en: &str, pt: &str) -> Result<T, String> {
        let before = &self.b[..self.i.min(self.b.len())];
        let line = before.iter().filter(|&&c| c == b'\n').count() + 1;
        let column = before.iter().rev().take_while(|&&c| c != b'\n').count() + 1;
        let what = match self.lang {
            Lang::En => en,
            Lang::Pt => pt,
        };
        Err(say!(self.lang, "{what} (line {line}, column {column})", "{what} (linha {line}, coluna {column})", what = what, line = line, column = column))
    }

    fn lit(&mut self, w: &str, v: Json) -> Result<Json, String> {
        if self.b[self.i..].starts_with(w.as_bytes()) {
            self.i += w.len();
            Ok(v)
        } else {
            self.err("bad literal", "palavra desconhecida")
        }
    }

    fn hex4(&mut self) -> Result<u32, String> {
        let h = self.b.get(self.i + 1..self.i + 5).and_then(|h| core::str::from_utf8(h).ok()).unwrap_or("");
        match u32::from_str_radix(h, 16) {
            Ok(u) if h.len() == 4 && !h.starts_with('+') => {
                self.i += 4;
                Ok(u)
            }
            _ => self.err("bad \\u", "\\u inválido"),
        }
    }

    fn string(&mut self) -> Result<String, String> {
        self.i += 1;
        let mut out = Vec::new();
        loop {
            match self.b.get(self.i) {
                None => return self.err("unterminated string", "texto sem as aspas do fim"),
                Some(b'"') => {
                    self.i += 1;
                    return String::from_utf8(out).or_else(|_| self.err("bad UTF-8", "UTF-8 inválido"));
                }
                Some(b'\\') => {
                    self.i += 1;
                    let c = match self.b.get(self.i) {
                        Some(b'n') => '\n',
                        Some(b't') => '\t',
                        Some(b'r') => '\r',
                        Some(b'b') => '\u{8}',
                        Some(b'f') => '\u{c}',
                        Some(b'u') => {
                            let mut u = self.hex4()?;
                            // a character outside the first plane comes as two escapes
                            if (0xd800..0xdc00).contains(&u) && self.b.get(self.i + 1..self.i + 3) == Some(b"\\u") {
                                self.i += 2;
                                let low = self.hex4()?;
                                u = 0x10000 + ((u - 0xd800) << 10) + (low.wrapping_sub(0xdc00) & 0x3ff);
                            }
                            char::from_u32(u).unwrap_or('\u{fffd}')
                        }
                        Some(&c @ (b'"' | b'\\' | b'/')) => c as char,
                        _ => return self.err("bad escape", "escape inválido"),
                    };
                    out.extend_from_slice(c.encode_utf8(&mut [0u8; 4]).as_bytes());
                    self.i += 1;
                }
                Some(&c) => {
                    out.push(c);
                    self.i += 1;
                }
            }
        }
    }

    /// The items of a list or the members of an object, from its opening to its closing bracket.
    fn items(&mut self, close: u8, mut item: impl FnMut(&mut Self) -> Result<(), String>) -> Result<(), String> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return self.err("too deep", "níveis demais");
        }
        self.i += 1;
        self.ws();
        if self.b.get(self.i) != Some(&close) {
            loop {
                self.ws();
                item(self)?;
                self.ws();
                match self.b.get(self.i) {
                    Some(b',') => self.i += 1,
                    Some(c) if *c == close => break,
                    _ if close == b']' => return self.err("',' or ']' expected", "falta ',' ou ']'"),
                    _ => return self.err("',' or '}' expected", "falta ',' ou '}'"),
                }
            }
        }
        self.i += 1;
        self.depth -= 1;
        Ok(())
    }

    fn value(&mut self) -> Result<Json, String> {
        match self.b.get(self.i) {
            None => self.err("end of text", "o texto acaba antes do valor"),
            Some(b'{') => {
                let mut m: Vec<(String, Json)> = Vec::new();
                self.items(b'}', |p| {
                    if p.b.get(p.i) != Some(&b'"') {
                        return p.err("a member's name in quotes expected", "falta o nome de um campo entre aspas");
                    }
                    let k = p.string()?;
                    if m.iter().any(|(n, _)| *n == k) {
                        return p.err(&format!("member {k:?} repeated"), &format!("campo {k:?} repetido"));
                    }
                    p.ws();
                    if p.b.get(p.i) != Some(&b':') {
                        return p.err("':' expected", "falta ':'");
                    }
                    p.i += 1;
                    p.ws();
                    m.push((k, p.value()?));
                    Ok(())
                })?;
                Ok(Json::Obj(m))
            }
            Some(b'[') => {
                let mut a = Vec::new();
                self.items(b']', |p| {
                    a.push(p.value()?);
                    Ok(())
                })?;
                Ok(Json::Arr(a))
            }
            Some(b'"') => self.string().map(Json::Str),
            Some(b't') => self.lit("true", Json::Bool(true)),
            Some(b'f') => self.lit("false", Json::Bool(false)),
            Some(b'n') => self.lit("null", Json::Null),
            Some(_) => {
                let start = self.i;
                while matches!(self.b.get(self.i), Some(b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9')) {
                    self.i += 1;
                }
                match core::str::from_utf8(&self.b[start..self.i]).ok().and_then(|t| t.parse::<f64>().ok()) {
                    Some(n) if n.is_finite() => Ok(Json::Num(n)),
                    _ => {
                        self.i = start;
                        self.err("bad value", "valor inválido")
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::LIBRARY;

    /// Every file of the library reads, and is written back byte for byte (the file's line ends apart).
    #[test]
    fn the_library_round_trips() {
        for (id, text) in LIBRARY {
            let v = Json::parse(text).unwrap_or_else(|e| panic!("{}: {}", id, e));
            assert_eq!(v.get("id").str(), Some(id.trim_start_matches("nation:")));
            assert_eq!(v.text().trim_end(), text.replace("\r\n", "\n").trim_end(), "{}", id);
        }
    }

    #[test]
    fn values() {
        let v = Json::parse("\u{feff} {\"a\": [1, -2.5e1, \"x\u{e9}\\n\\u00e9\\ud83d\\ude00\", true, null], \"b\": {}}").unwrap();
        assert_eq!(v.at("a.1"), &Json::Num(-25.0));
        assert_eq!(v.at("a.2").str(), Some("x\u{e9}\n\u{e9}\u{1f600}"));
        assert_eq!((v.at("a.9"), v.has("b"), v.has("c")), (&Json::Null, true, false));
        for bad in ["{\"a\": 1,}", "{\"a\": 1} x", "[1 2]", "{\"a\": 1, \"a\": 2}", "1e999", "\"\\q\"", "+", ""] {
            assert!(Json::parse(bad).is_err(), "{}", bad);
        }
        assert!(Json::parse(&"[".repeat(100_000)).is_err());
        let missing = "{\n \"a\": 1\n \"b\": 2}";
        assert_eq!(Json::parse(missing).unwrap_err(), "',' or '}' expected (line 3, column 2)");
        assert_eq!(Json::read_in(missing.as_bytes(), Lang::Pt).unwrap_err(), "falta ',' ou '}' (linha 3, coluna 2)");
        assert_eq!(Json::parse_in("{\"a\": 1, \"a\": 2}", Lang::Pt).unwrap_err(), "campo \"a\" repetido (linha 1, coluna 13)");
    }

    #[test]
    fn edits() {
        let mut v = Json::parse("{\"a\": {\"b\": [1, 2]}}").unwrap();
        assert!(v.set("a.b.1", 5i64) && v.set("c.d", "x") && !v.set("a.b.7", 1i64) && !v.set("a.b.1.z", 1i64));
        assert!(v.remove("a.b.0") && !v.remove("a.q") && !v.remove("n.o"));
        assert_eq!(v, Json::parse("{\"a\": {\"b\": [5]}, \"c\": {\"d\": \"x\"}}").unwrap());
        assert_eq!(object([("n", 0.5f64.into()), ("s", "a\"b".into())]).text(), "{\n \"n\": 0.5,\n \"s\": \"a\\\"b\"\n}\n");
    }
}
