//! Parser JSON kecil tanpa dependensi, cukup untuk manifest ekstensi dan berkas
//! konfigurasi Ompong. Menolak masukan rusak, duplikat kunci tidak diistimewakan,
//! kedalaman dibatasi agar berkas jahat tidak meledakkan stack.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(BTreeMap<String, Json>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(m) => m.get(key),
            _ => None,
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_arr(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(a) => Some(a),
            _ => None,
        }
    }
    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Json::Num(n) if *n >= 0.0 && n.fract() == 0.0 && *n <= u64::MAX as f64 => {
                Some(*n as u64)
            }
            _ => None,
        }
    }
    /// Daftar string dari array; entri bukan string diabaikan pemanggil lewat hitungan.
    pub fn string_list(&self) -> Vec<String> {
        self.as_arr()
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    }
}

const MAX_DEPTH: usize = 64;
const MAX_INPUT: usize = 4 * 1024 * 1024;

pub fn parse(input: &str) -> Result<Json, String> {
    if input.len() > MAX_INPUT {
        return Err("json terlalu besar".into());
    }
    let b = input.as_bytes();
    let mut p = Parser { b, i: 0 };
    p.ws();
    let v = p.value(0)?;
    p.ws();
    if p.i != b.len() {
        return Err(format!("sisa data di byte {}", p.i));
    }
    Ok(v)
}

struct Parser<'a> {
    b: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }
    fn peek(&self) -> Result<u8, String> {
        self.b
            .get(self.i)
            .copied()
            .ok_or_else(|| "json terpotong".to_string())
    }
    fn value(&mut self, depth: usize) -> Result<Json, String> {
        if depth > MAX_DEPTH {
            return Err("json terlalu dalam".into());
        }
        match self.peek()? {
            b'{' => self.object(depth),
            b'[' => self.array(depth),
            b'"' => Ok(Json::Str(self.string()?)),
            b't' => self.lit("true", Json::Bool(true)),
            b'f' => self.lit("false", Json::Bool(false)),
            b'n' => self.lit("null", Json::Null),
            b'-' | b'0'..=b'9' => self.number(),
            c => Err(format!("karakter tak terduga: {}", c as char)),
        }
    }
    fn lit(&mut self, word: &str, v: Json) -> Result<Json, String> {
        if self.b[self.i..].starts_with(word.as_bytes()) {
            self.i += word.len();
            Ok(v)
        } else {
            Err(format!("literal rusak, harap {word}"))
        }
    }
    fn object(&mut self, depth: usize) -> Result<Json, String> {
        self.i += 1;
        let mut map = BTreeMap::new();
        self.ws();
        if self.peek()? == b'}' {
            self.i += 1;
            return Ok(Json::Obj(map));
        }
        loop {
            self.ws();
            let key = self.string()?;
            self.ws();
            if self.peek()? != b':' {
                return Err("harap ':' di objek".into());
            }
            self.i += 1;
            self.ws();
            let val = self.value(depth + 1)?;
            map.insert(key, val);
            self.ws();
            match self.peek()? {
                b',' => self.i += 1,
                b'}' => {
                    self.i += 1;
                    return Ok(Json::Obj(map));
                }
                _ => return Err("harap ',' atau '}' di objek".into()),
            }
        }
    }
    fn array(&mut self, depth: usize) -> Result<Json, String> {
        self.i += 1;
        let mut out = Vec::new();
        self.ws();
        if self.peek()? == b']' {
            self.i += 1;
            return Ok(Json::Arr(out));
        }
        loop {
            self.ws();
            out.push(self.value(depth + 1)?);
            self.ws();
            match self.peek()? {
                b',' => self.i += 1,
                b']' => {
                    self.i += 1;
                    return Ok(Json::Arr(out));
                }
                _ => return Err("harap ',' atau ']' di array".into()),
            }
        }
    }
    fn string(&mut self) -> Result<String, String> {
        if self.peek()? != b'"' {
            return Err("harap string".into());
        }
        self.i += 1;
        let mut out = String::new();
        loop {
            let c = self.peek()?;
            self.i += 1;
            match c {
                b'"' => return Ok(out),
                b'\\' => {
                    let e = self.peek()?;
                    self.i += 1;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hi = self.hex4()?;
                            if (0xD800..0xDC00).contains(&hi) {
                                // Pasangan surrogate: wajib diikuti \uDC00-\uDFFF.
                                if self.b[self.i..].starts_with(b"\\u") {
                                    self.i += 2;
                                    let lo = self.hex4()?;
                                    if (0xDC00..0xE000).contains(&lo) {
                                        let cp = 0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00);
                                        out.push(char::from_u32(cp).ok_or("surrogate rusak")?);
                                    } else {
                                        return Err("surrogate rendah rusak".into());
                                    }
                                } else {
                                    return Err("surrogate tak berpasangan".into());
                                }
                            } else {
                                out.push(char::from_u32(hi).ok_or("unicode rusak")?);
                            }
                        }
                        _ => return Err("escape rusak".into()),
                    }
                }
                0x00..=0x1F => return Err("karakter kontrol di string".into()),
                _ => {
                    // Salin satu char UTF-8 utuh dari posisi sebelum byte pertama.
                    let start = self.i - 1;
                    let rest = std::str::from_utf8(&self.b[start..]).map_err(|_| "utf-8 rusak")?;
                    let ch = rest.chars().next().ok_or("utf-8 rusak")?;
                    out.push(ch);
                    self.i = start + ch.len_utf8();
                }
            }
        }
    }
    fn hex4(&mut self) -> Result<u32, String> {
        let s = self.b.get(self.i..self.i + 4).ok_or("unicode terpotong")?;
        let s = std::str::from_utf8(s).map_err(|_| "unicode rusak")?;
        self.i += 4;
        u32::from_str_radix(s, 16).map_err(|_| "unicode rusak".to_string())
    }
    fn number(&mut self) -> Result<Json, String> {
        let start = self.i;
        if self.peek()? == b'-' {
            self.i += 1;
        }
        while self.i < self.b.len()
            && matches!(
                self.b[self.i],
                b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-'
            )
        {
            self.i += 1;
        }
        let s = std::str::from_utf8(&self.b[start..self.i]).map_err(|_| "angka rusak")?;
        s.parse::<f64>()
            .map(Json::Num)
            .map_err(|_| "angka rusak".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_manifest_like() {
        let v = parse(r#"{"name":"Uji","manifest_version":3,"permissions":["tabs","https://*/*"],"ok":true,"n":null}"#).unwrap();
        assert_eq!(v.get("name").unwrap().as_str(), Some("Uji"));
        assert_eq!(v.get("manifest_version").unwrap().as_u64(), Some(3));
        assert_eq!(v.get("permissions").unwrap().string_list().len(), 2);
    }

    #[test]
    fn rejects_broken_and_deep() {
        assert!(parse("{").is_err());
        assert!(parse("[1,]").is_err());
        assert!(parse("{\"a\":1} sisa").is_err());
        let deep = "[".repeat(200) + &"]".repeat(200);
        assert!(parse(&deep).is_err());
    }

    #[test]
    fn unicode_escape_and_surrogate() {
        let v = parse(r#""Aé😀""#).unwrap();
        assert_eq!(v.as_str(), Some("Aé😀"));
        assert!(parse(r#""\ud800x""#).is_err());
    }
}
