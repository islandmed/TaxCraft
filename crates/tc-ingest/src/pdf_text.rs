//! In-memory PDF text reader (no external tools; works inside WebAssembly).
//!
//! Reads compressed streams, object streams, embedded subset fonts and fillable form fields, then
//! rebuilds the page as fixed-width text so amounts stay underneath the box label they belong to.

use lopdf::content::Content;
use lopdf::{Dictionary, Document, Object, Stream};
use std::collections::{BTreeMap, HashMap};

const MAX_PAGES: usize = 20;
const MAX_FORM_DEPTH: usize = 6;
const MAX_GLYPHS: usize = 200_000;
const MAX_STREAM_BYTES: usize = 32 * 1024 * 1024;
const MAX_COLUMNS: usize = 400;

type Matrix = [f64; 6];
const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// `a` applied first, then `b` (PDF row-vector convention).
fn mul(a: Matrix, b: Matrix) -> Matrix {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

fn apply(m: Matrix, x: f64, y: f64) -> (f64, f64) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

struct Glyph {
    x0: f64,
    x1: f64,
    y: f64,
    size: f64,
    text: String,
}

struct Font {
    two_byte: bool,
    to_unicode: HashMap<u32, String>,
    differences: HashMap<u32, String>,
    widths: HashMap<u32, f64>,
    default_width: f64,
}

impl Font {
    fn load(doc: &Document, dict: &Dictionary) -> Font {
        let two_byte = name_of(doc, dict, b"Subtype") == Some(b"Type0");
        let mut font = Font {
            two_byte,
            to_unicode: HashMap::new(),
            differences: HashMap::new(),
            widths: HashMap::new(),
            default_width: if two_byte { 1000.0 } else { 500.0 },
        };
        if let Some(Object::Stream(s)) = lookup(doc, dict, b"ToUnicode") {
            if let Some(data) = stream_data(s) {
                font.to_unicode = parse_to_unicode(&data);
            }
        }
        if two_byte {
            let descendant = lookup(doc, dict, b"DescendantFonts")
                .and_then(|o| o.as_array().ok())
                .and_then(|a| a.first())
                .and_then(|o| resolve(doc, o).as_dict().ok());
            if let Some(d) = descendant {
                if let Some(w) = lookup(doc, d, b"DW").and_then(number) {
                    font.default_width = w;
                }
                if let Some(Ok(w)) = lookup(doc, d, b"W").map(|o| o.as_array()) {
                    font.read_cid_widths(doc, w);
                }
            }
        } else {
            let first = lookup(doc, dict, b"FirstChar")
                .and_then(number)
                .unwrap_or(0.0)
                .max(0.0) as u32;
            if let Some(Ok(w)) = lookup(doc, dict, b"Widths").map(|o| o.as_array()) {
                for (i, o) in w.iter().take(256).enumerate() {
                    if let Some(v) = number(resolve(doc, o)) {
                        font.widths.insert(first.saturating_add(i as u32), v);
                    }
                }
            }
            let differences = lookup(doc, dict, b"Encoding")
                .and_then(|o| o.as_dict().ok())
                .and_then(|e| lookup(doc, e, b"Differences"))
                .and_then(|o| o.as_array().ok());
            let mut code = 0u32;
            for o in differences.into_iter().flatten() {
                match resolve(doc, o) {
                    Object::Name(n) => {
                        if let Some(t) = glyph_name_to_text(n) {
                            font.differences.insert(code, t);
                        }
                        code = code.saturating_add(1);
                    }
                    other => {
                        if let Some(n) = number(other) {
                            code = n.max(0.0) as u32;
                        }
                    }
                }
            }
        }
        font
    }

    /// `/W` holds `c [w1 w2 ...]` and `cFirst cLast w` groups.
    fn read_cid_widths(&mut self, doc: &Document, w: &[Object]) {
        let mut i = 0;
        while i + 1 < w.len() {
            let Some(first) = number(resolve(doc, &w[i])).map(|n| n.max(0.0) as u32) else {
                return;
            };
            match resolve(doc, &w[i + 1]) {
                Object::Array(list) => {
                    for (k, o) in list.iter().enumerate() {
                        if let Some(v) = number(resolve(doc, o)) {
                            self.widths.insert(first.saturating_add(k as u32), v);
                        }
                    }
                    i += 2;
                }
                other => {
                    let last = number(other).map(|n| n.max(0.0) as u32);
                    let width = w.get(i + 2).and_then(|o| number(resolve(doc, o)));
                    let (Some(last), Some(width)) = (last, width) else {
                        return;
                    };
                    for c in first..=last.min(first.saturating_add(65_535)) {
                        self.widths.insert(c, width);
                    }
                    i += 3;
                }
            }
        }
    }

    /// Splits a shown string into (character code, text, width in text space).
    fn decode(&self, bytes: &[u8]) -> Vec<(u32, String, f64)> {
        let codes: Vec<u32> = if self.two_byte {
            bytes
                .chunks(2)
                .map(|c| c.iter().fold(0, |acc, b| acc << 8 | *b as u32))
                .collect()
        } else {
            bytes.iter().map(|b| *b as u32).collect()
        };
        codes
            .into_iter()
            .map(|c| {
                let text = self
                    .to_unicode
                    .get(&c)
                    .or_else(|| self.differences.get(&c))
                    .cloned()
                    .unwrap_or_else(|| {
                        if self.two_byte {
                            String::new()
                        } else {
                            win_ansi(c as u8)
                        }
                    });
                let width = self.widths.get(&c).copied().unwrap_or(self.default_width) / 1000.0;
                (c, text, width)
            })
            .collect()
    }
}

fn resolve<'a>(doc: &'a Document, o: &'a Object) -> &'a Object {
    doc.dereference(o).map(|(_, o)| o).unwrap_or(o)
}

fn lookup<'a>(doc: &'a Document, d: &'a Dictionary, key: &[u8]) -> Option<&'a Object> {
    d.get(key).ok().map(|o| resolve(doc, o))
}

fn name_of<'a>(doc: &'a Document, d: &'a Dictionary, key: &[u8]) -> Option<&'a [u8]> {
    lookup(doc, d, key).and_then(|o| o.as_name().ok())
}

fn number(o: &Object) -> Option<f64> {
    match o {
        Object::Integer(i) => Some(*i as f64),
        Object::Real(r) => Some(*r as f64).filter(|v| v.is_finite()),
        _ => None,
    }
}

fn numbers<const N: usize>(doc: &Document, items: &[Object]) -> Option<[f64; N]> {
    let mut out = [0.0; N];
    for (slot, i) in out.iter_mut().zip(0..N) {
        *slot = number(resolve(doc, items.get(i)?))?;
    }
    Some(out)
}

fn stream_data(s: &Stream) -> Option<Vec<u8>> {
    s.get_plain_content_with_limit(MAX_STREAM_BYTES).ok()
}

/// Windows-1252, the usual encoding of simple PDF fonts.
fn win_ansi(b: u8) -> String {
    const HIGH: [char; 32] = [
        '€', ' ', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', ' ', 'Ž', ' ', ' ', '\'',
        '\'', '"', '"', '•', '–', '—', '˜', '™', 'š', '›', 'œ', ' ', 'ž', 'Ÿ',
    ];
    match b {
        0..=31 | 127 => String::new(),
        128..=159 => HIGH[(b - 128) as usize].to_string(),
        160 => " ".into(),
        _ => (b as char).to_string(),
    }
}

fn glyph_name_to_text(name: &[u8]) -> Option<String> {
    let name = std::str::from_utf8(name).ok()?;
    let c = match name {
        "zero" => '0',
        "one" => '1',
        "two" => '2',
        "three" => '3',
        "four" => '4',
        "five" => '5',
        "six" => '6',
        "seven" => '7',
        "eight" => '8',
        "nine" => '9',
        "space" | "nbspace" => ' ',
        "period" => '.',
        "comma" => ',',
        "dollar" => '$',
        "hyphen" | "minus" => '-',
        "endash" => '–',
        "emdash" => '—',
        "slash" => '/',
        "colon" => ':',
        "semicolon" => ';',
        "parenleft" => '(',
        "parenright" => ')',
        "quotesingle" | "quoteright" | "quoteleft" => '\'',
        "ampersand" => '&',
        "numbersign" => '#',
        "percent" => '%',
        "asterisk" => '*',
        "plus" => '+',
        "eacute" => 'é',
        "egrave" => 'è',
        "ecircumflex" => 'ê',
        "agrave" => 'à',
        "acircumflex" => 'â',
        "ocircumflex" => 'ô',
        "ucircumflex" => 'û',
        "ugrave" => 'ù',
        "icircumflex" => 'î',
        "ccedilla" => 'ç',
        "Eacute" => 'É',
        "Egrave" => 'È',
        "Agrave" => 'À',
        _ => {
            let mut chars = name.chars();
            if let (Some(c), None) = (chars.next(), chars.next()) {
                c
            } else if let Some(hex) = name
                .strip_prefix("uni")
                .filter(|h| h.len() == 4 && h.is_ascii())
            {
                char::from_u32(u32::from_str_radix(hex, 16).ok()?)?
            } else {
                return None;
            }
        }
    };
    Some(c.to_string())
}

/// Reads the `bfchar` and `bfrange` tables of a ToUnicode CMap.
fn parse_to_unicode(data: &[u8]) -> HashMap<u32, String> {
    enum Tok {
        Hex(Vec<u8>),
        Open,
        Close,
        Word(String),
    }
    let mut toks = Vec::new();
    let mut i = 0;
    while i < data.len() {
        match data[i] {
            b'<' if data.get(i + 1) == Some(&b'<') => i += 2,
            b'<' => {
                let end = data[i..]
                    .iter()
                    .position(|b| *b == b'>')
                    .map_or(data.len(), |p| i + p);
                let mut digits: Vec<u8> = data[i + 1..end]
                    .iter()
                    .filter_map(|b| (*b as char).to_digit(16).map(|d| d as u8))
                    .collect();
                if digits.len() % 2 == 1 {
                    digits.push(0);
                }
                toks.push(Tok::Hex(
                    digits.chunks(2).map(|p| p[0] << 4 | p[1]).collect(),
                ));
                i = end + 1;
            }
            b'[' => {
                toks.push(Tok::Open);
                i += 1;
            }
            b']' => {
                toks.push(Tok::Close);
                i += 1;
            }
            b if b.is_ascii_alphabetic() => {
                let end = data[i..]
                    .iter()
                    .position(|b| !b.is_ascii_alphanumeric())
                    .map_or(data.len(), |p| i + p);
                toks.push(Tok::Word(
                    String::from_utf8_lossy(&data[i..end]).into_owned(),
                ));
                i = end;
            }
            _ => i += 1,
        }
    }
    let code = |b: &[u8]| b.iter().take(4).fold(0u32, |a, x| a << 8 | *x as u32);
    let units = |b: &[u8]| -> Vec<u16> {
        b.chunks(2)
            .map(|c| c.iter().fold(0, |a, x| a << 8 | *x as u16))
            .collect()
    };
    let mut map = HashMap::new();
    let mut mode = "";
    let mut t = 0;
    while t < toks.len() {
        match (&toks[t], mode) {
            (Tok::Word(w), _) => {
                mode = match w.as_str() {
                    "beginbfchar" => "char",
                    "beginbfrange" => "range",
                    _ => "",
                };
                t += 1;
            }
            (Tok::Hex(src), "char") => {
                let Some(Tok::Hex(dst)) = toks.get(t + 1) else {
                    break;
                };
                map.insert(code(src), String::from_utf16_lossy(&units(dst)));
                t += 2;
            }
            (Tok::Hex(lo), "range") => {
                let Some(Tok::Hex(hi)) = toks.get(t + 1) else {
                    break;
                };
                let (lo, hi) = (code(lo), code(hi).min(code(lo).saturating_add(65_535)));
                match toks.get(t + 2) {
                    Some(Tok::Hex(dst)) => {
                        let base = units(dst);
                        for c in lo..=hi {
                            let mut u = base.clone();
                            if let Some(last) = u.last_mut() {
                                *last = last.wrapping_add((c - lo) as u16);
                            }
                            map.insert(c, String::from_utf16_lossy(&u));
                        }
                        t += 3;
                    }
                    Some(Tok::Open) => {
                        t += 3;
                        let mut c = lo;
                        while let Some(Tok::Hex(dst)) = toks.get(t) {
                            map.insert(c, String::from_utf16_lossy(&units(dst)));
                            c = c.saturating_add(1);
                            t += 1;
                        }
                        if matches!(toks.get(t), Some(Tok::Close)) {
                            t += 1;
                        }
                    }
                    _ => break,
                }
            }
            _ => t += 1,
        }
    }
    map
}

#[derive(Clone)]
struct TextState {
    ctm: Matrix,
    font: Option<Vec<u8>>,
    size: f64,
    char_space: f64,
    word_space: f64,
    h_scale: f64,
    leading: f64,
    rise: f64,
}

struct PageReader<'a> {
    doc: &'a Document,
    glyphs: Vec<Glyph>,
}

impl PageReader<'_> {
    fn run(&mut self, content: &[u8], resources: &[&Dictionary], ctm: Matrix, depth: usize) {
        let mut fonts: BTreeMap<Vec<u8>, Font> = BTreeMap::new();
        for r in resources {
            let Some(Ok(table)) = lookup(self.doc, r, b"Font").map(|o| o.as_dict()) else {
                continue;
            };
            for (name, f) in table.iter() {
                if let (false, Ok(d)) = (fonts.contains_key(name), resolve(self.doc, f).as_dict()) {
                    fonts.insert(name.clone(), Font::load(self.doc, d));
                }
            }
        }
        let mut st = TextState {
            ctm,
            font: None,
            size: 0.0,
            char_space: 0.0,
            word_space: 0.0,
            h_scale: 1.0,
            leading: 0.0,
            rise: 0.0,
        };
        let mut stack: Vec<TextState> = Vec::new();
        let (mut tm, mut line) = (IDENTITY, IDENTITY);
        // A damaged tail keeps everything read before it.
        for op in Content::decode_iter(content) {
            let Ok(op) = op else { break };
            if self.glyphs.len() > MAX_GLYPHS {
                return;
            }
            let a = &op.operands;
            let num = |i: usize| a.get(i).and_then(number);
            match op.operator.as_str() {
                "q" if stack.len() < 256 => stack.push(st.clone()),
                "Q" => {
                    if let Some(s) = stack.pop() {
                        st = s;
                    }
                }
                "cm" => {
                    if let Some(m) = numbers::<6>(self.doc, a) {
                        st.ctm = mul(m, st.ctm);
                    }
                }
                "BT" => (tm, line) = (IDENTITY, IDENTITY),
                "Tf" => {
                    st.font = a.first().and_then(|o| o.as_name().ok()).map(|n| n.to_vec());
                    st.size = num(1).unwrap_or(0.0);
                }
                "Tc" => st.char_space = num(0).unwrap_or(0.0),
                "Tw" => st.word_space = num(0).unwrap_or(0.0),
                "Tz" => st.h_scale = num(0).unwrap_or(100.0) / 100.0,
                "TL" => st.leading = num(0).unwrap_or(0.0),
                "Ts" => st.rise = num(0).unwrap_or(0.0),
                "Tm" => {
                    if let Some(m) = numbers::<6>(self.doc, a) {
                        (tm, line) = (m, m);
                    }
                }
                "Td" | "TD" => {
                    let (x, y) = (num(0).unwrap_or(0.0), num(1).unwrap_or(0.0));
                    if op.operator == "TD" {
                        st.leading = -y;
                    }
                    line = mul([1.0, 0.0, 0.0, 1.0, x, y], line);
                    tm = line;
                }
                "T*" => {
                    line = mul([1.0, 0.0, 0.0, 1.0, 0.0, -st.leading], line);
                    tm = line;
                }
                "Tj" | "TJ" | "'" | "\"" => {
                    if op.operator == "\"" {
                        st.word_space = num(0).unwrap_or(0.0);
                        st.char_space = num(1).unwrap_or(0.0);
                    }
                    if op.operator == "'" || op.operator == "\"" {
                        line = mul([1.0, 0.0, 0.0, 1.0, 0.0, -st.leading], line);
                        tm = line;
                    }
                    let Some(font) = st.font.as_ref().and_then(|n| fonts.get(n)) else {
                        continue;
                    };
                    match a.last() {
                        Some(Object::Array(items)) => {
                            for o in items {
                                if let Object::String(s, _) = o {
                                    show(&mut self.glyphs, &st, font, &mut tm, s);
                                } else if let Some(n) = number(o) {
                                    let dx = -n / 1000.0 * st.size * st.h_scale;
                                    tm = mul([1.0, 0.0, 0.0, 1.0, dx, 0.0], tm);
                                }
                            }
                        }
                        Some(Object::String(s, _)) => show(&mut self.glyphs, &st, font, &mut tm, s),
                        _ => {}
                    }
                }
                "Do" if depth < MAX_FORM_DEPTH => {
                    let Some(name) = a.first().and_then(|o| o.as_name().ok()) else {
                        continue;
                    };
                    let form = resources.iter().find_map(|r| {
                        let xobjects = lookup(self.doc, r, b"XObject")?.as_dict().ok()?;
                        lookup(self.doc, xobjects, name)?.as_stream().ok()
                    });
                    if let Some(form) =
                        form.filter(|f| name_of(self.doc, &f.dict, b"Subtype") == Some(b"Form"))
                    {
                        self.run_form(form, resources, st.ctm, depth);
                    }
                }
                _ => {}
            }
        }
    }

    fn run_form(&mut self, form: &Stream, inherited: &[&Dictionary], ctm: Matrix, depth: usize) {
        let Some(data) = stream_data(form) else {
            return;
        };
        let matrix = lookup(self.doc, &form.dict, b"Matrix")
            .and_then(|o| o.as_array().ok())
            .and_then(|a| numbers::<6>(self.doc, a))
            .unwrap_or(IDENTITY);
        let own = lookup(self.doc, &form.dict, b"Resources").and_then(|o| o.as_dict().ok());
        let own: Vec<&Dictionary> = own.into_iter().collect();
        let resources = if own.is_empty() { inherited } else { &own };
        self.run(&data, resources, mul(matrix, ctm), depth + 1);
    }

    /// Fillable slips keep the typed amounts in form fields drawn on top of the page.
    fn run_form_field(&mut self, field: &Dictionary, page: Matrix) {
        const HIDDEN: i64 = 2;
        if name_of(self.doc, field, b"Subtype") != Some(b"Widget")
            || lookup(self.doc, field, b"F")
                .and_then(|o| o.as_i64().ok())
                .unwrap_or(0)
                & HIDDEN
                != 0
        {
            return;
        }
        let rect = |d: &Dictionary, key: &[u8]| -> Option<[f64; 4]> {
            let r = numbers::<4>(self.doc, lookup(self.doc, d, key)?.as_array().ok()?)?;
            Some([
                r[0].min(r[2]),
                r[1].min(r[3]),
                r[0].max(r[2]),
                r[1].max(r[3]),
            ])
        };
        let Some(target) = rect(field, b"Rect") else {
            return;
        };
        let appearance = lookup(self.doc, field, b"AP")
            .and_then(|o| o.as_dict().ok())
            .and_then(|ap| lookup(self.doc, ap, b"N"))
            .and_then(|o| o.as_stream().ok());
        let before = self.glyphs.len();
        if let Some(form) = appearance {
            let bbox = rect(&form.dict, b"BBox").unwrap_or([0.0, 0.0, 0.0, 0.0]);
            let shift = [1.0, 0.0, 0.0, 1.0, target[0] - bbox[0], target[1] - bbox[1]];
            self.run_form(form, &[], mul(shift, page), 0);
        }
        if self.glyphs.len() > before {
            return;
        }
        let value = lookup(self.doc, field, b"V").or_else(|| {
            let parent = lookup(self.doc, field, b"Parent")?.as_dict().ok()?;
            lookup(self.doc, parent, b"V")
        });
        if let Some(text) = value
            .filter(|v| matches!(v, Object::String(..)))
            .and_then(|v| lopdf::decode_text_string(v).ok())
        {
            let (ax, ay) = apply(page, target[0], target[1]);
            let (bx, by) = apply(page, target[2], target[3]);
            let (left, bottom) = (ax.min(bx), ay.min(by));
            let size = (ay - by).abs().clamp(4.0, 10.0);
            let step = size * 0.5;
            for (i, c) in text.chars().take(200).enumerate() {
                let (x0, y) = (left + i as f64 * step, bottom + size * 0.25);
                self.glyphs.push(Glyph {
                    x0,
                    x1: x0 + step,
                    y,
                    size,
                    text: c.to_string(),
                });
            }
        }
    }
}

fn show(glyphs: &mut Vec<Glyph>, st: &TextState, font: &Font, tm: &mut Matrix, bytes: &[u8]) {
    for (code, text, width) in font.decode(bytes) {
        let m = mul(*tm, st.ctm);
        let advance = width * st.size * st.h_scale;
        let (ax, ay) = apply(m, 0.0, st.rise);
        let (bx, by) = apply(m, advance, st.rise);
        let size = (m[2].hypot(m[3]) * st.size).abs();
        // Upright, left-to-right text only: sideways margin notes would scramble the rows.
        if !text.is_empty()
            && bx >= ax
            && (by - ay).abs() <= (bx - ax) * 0.2 + 0.01
            && ax.is_finite()
            && ay.is_finite()
        {
            glyphs.push(Glyph {
                x0: ax,
                x1: bx,
                y: ay,
                size,
                text,
            });
        }
        let word = if code == 32 && !font.two_byte {
            st.word_space
        } else {
            0.0
        };
        let dx = advance + (st.char_space + word) * st.h_scale;
        *tm = mul([1.0, 0.0, 0.0, 1.0, dx, 0.0], *tm);
    }
}

/// Lays positioned glyphs out as fixed-width text lines.
fn layout(mut glyphs: Vec<Glyph>) -> String {
    struct Run {
        x0: f64,
        x1: f64,
        text: String,
    }
    glyphs.retain(|g| g.size > 0.5 && g.size < 500.0);
    glyphs.sort_by(|a, b| b.y.total_cmp(&a.y));
    let mut rows: Vec<Vec<Glyph>> = Vec::new();
    for g in glyphs {
        match rows.last_mut() {
            Some(r) if (r[0].y - g.y).abs() <= 0.4 * r[0].size.min(g.size) => r.push(g),
            _ => rows.push(vec![g]),
        }
    }
    let mut lines: Vec<Vec<Run>> = Vec::new();
    for mut row in rows {
        row.sort_by(|a, b| a.x0.total_cmp(&b.x0));
        let mut runs: Vec<Run> = Vec::new();
        let mut prev: Option<(f64, String)> = None;
        for g in row {
            // Fake bold draws the same glyph twice, a hair apart.
            if prev
                .as_ref()
                .is_some_and(|(x, t)| (g.x0 - x).abs() < g.size * 0.08 && *t == g.text)
            {
                continue;
            }
            prev = Some((g.x0, g.text.clone()));
            if g.text.trim().is_empty() {
                continue;
            }
            match runs.last_mut() {
                Some(r) if g.x0 - r.x1 < g.size * 0.9 => {
                    if g.x0 - r.x1 > g.size * 0.15 {
                        r.text.push(' ');
                    }
                    r.text.push_str(&g.text);
                    r.x1 = r.x1.max(g.x1);
                }
                _ => runs.push(Run {
                    x0: g.x0,
                    x1: g.x1,
                    text: g.text,
                }),
            }
        }
        if !runs.is_empty() {
            lines.push(runs);
        }
    }
    let all = || lines.iter().flatten();
    let left = all().map(|r| r.x0).fold(f64::INFINITY, f64::min);
    let right = all().map(|r| r.x1).fold(f64::NEG_INFINITY, f64::max);
    if !left.is_finite() || right <= left {
        return String::new();
    }
    // The narrowest text sets the grid, so no run overflows into its neighbour's column.
    let cell = all()
        .filter(|r| r.x1 > r.x0)
        .map(|r| (r.x1 - r.x0) / r.text.chars().count() as f64)
        .fold(f64::INFINITY, f64::min)
        .max((right - left) / MAX_COLUMNS as f64);
    let mut out = String::new();
    for line in &lines {
        let mut col = 0;
        for (i, r) in line.iter().enumerate() {
            let target = ((r.x0 - left) / cell).round() as usize;
            let start = if i == 0 { target } else { target.max(col + 4) };
            out.extend(std::iter::repeat_n(' ', start - col));
            out.push_str(&r.text);
            col = start + r.text.chars().count();
        }
        out.push('\n');
    }
    out
}

/// Text of the first pages, laid out in columns. Empty text means the PDF holds only pictures.
pub fn extract_pdf_layout_text(bytes: &[u8]) -> Result<String, String> {
    let mut doc = Document::load_mem(bytes)
        .map_err(|_| "This PDF is damaged and could not be opened.".to_string())?;
    if doc.is_encrypted() && doc.decrypt("").is_err() {
        return Err(
            "This PDF is locked with a password. Save an unlocked copy, then upload that.".into(),
        );
    }
    let doc = doc;
    let mut out = String::new();
    for page_id in doc.get_pages().into_values().take(MAX_PAGES) {
        let mut reader = PageReader {
            doc: &doc,
            glyphs: Vec::new(),
        };
        let mut resources: Vec<&Dictionary> = Vec::new();
        if let Ok((own, ids)) = doc.get_page_resources(page_id) {
            resources.extend(own);
            resources.extend(ids.into_iter().filter_map(|id| doc.get_dictionary(id).ok()));
        }
        let page = page_rotation(&doc, page_id);
        if let Ok(content) = doc.get_page_content_with_limit(page_id, MAX_STREAM_BYTES) {
            reader.run(&content, &resources, page, 0);
        }
        for field in doc.get_page_annotations(page_id).unwrap_or_default() {
            reader.run_form_field(field, page);
        }
        out.push_str(&layout(reader.glyphs));
        out.push('\n');
    }
    Ok(out)
}

/// Turns pages stored sideways upright.
fn page_rotation(doc: &Document, page_id: lopdf::ObjectId) -> Matrix {
    let mut dict = doc.get_dictionary(page_id).ok();
    for _ in 0..16 {
        let Some(d) = dict else { break };
        if let Some(r) = lookup(doc, d, b"Rotate").and_then(number) {
            return match (r as i64).rem_euclid(360) {
                90 => [0.0, -1.0, 1.0, 0.0, 0.0, 0.0],
                180 => [-1.0, 0.0, 0.0, -1.0, 0.0, 0.0],
                270 => [0.0, 1.0, -1.0, 0.0, 0.0, 0.0],
                _ => IDENTITY,
            };
        }
        dict = lookup(doc, d, b"Parent").and_then(|o| o.as_dict().ok());
    }
    IDENTITY
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ocr::{DocKind, ingest_bytes};
    use lopdf::dictionary;
    use tc_core::{Currency, FxRate};

    fn at(x: i32, y: i32, text: &str) -> String {
        format!("BT /F1 8 Tf {x} {y} Td ({text}) Tj ET\n")
    }

    /// A made-up T4: compressed page, compressed object streams, and box 22 as a form field.
    fn sample_t4(rotate: i64) -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let pages = doc.new_object_id();
        let font = doc.add_object(dictionary! {
            "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica", "Encoding" => "WinAnsiEncoding",
        });
        let body = [
            at(40, 700, "T4 Statement of Remuneration Paid"),
            at(40, 650, "14 Employment income"),
            at(240, 650, "22 Income tax deducted"),
            at(110, 636, "71,250.40"),
            at(40, 610, "16 Employee's CPP contributions"),
            at(240, 610, "24 EI insurable earnings"),
            at(300, 596, "68,900.00"),
        ]
        .concat();
        let body = if rotate == 90 {
            format!("0 1 -1 0 792 0 cm\n{body}")
        } else {
            body
        };
        let mut page_stream = Stream::new(dictionary! {}, body.into_bytes());
        page_stream.compress().unwrap();
        let contents = doc.add_object(page_stream);
        let rect: Vec<Object> = if rotate == 90 {
            vec![146.into(), 290.into(), 158.into(), 380.into()]
        } else {
            vec![290.into(), 634.into(), 380.into(), 646.into()]
        };
        let field = doc.add_object(dictionary! {
            "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx", "Rect" => rect,
            "V" => Object::string_literal("13,480.95"),
        });
        let page = doc.add_object(dictionary! {
            "Type" => "Page", "Parent" => pages, "Contents" => contents, "Rotate" => rotate,
            "MediaBox" => vec![0.into(), 0.into(), 792.into(), 792.into()],
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font } },
            "Annots" => vec![field.into()],
        });
        doc.objects.insert(
            pages,
            Object::Dictionary(
                dictionary! { "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1 },
            ),
        );
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
        doc.trailer.set("Root", catalog);
        let mut out = Vec::new();
        doc.save_modern(&mut out).unwrap();
        out
    }

    #[test]
    fn reads_compressed_t4_with_form_field() {
        for rotate in [0, 90] {
            let bytes = sample_t4(rotate);
            if let (0, Ok(path)) = (rotate, std::env::var("TAXCRAFT_SAVE_SAMPLE_T4")) {
                std::fs::write(path, &bytes).unwrap();
            }
            assert!(
                !bytes.windows(10).any(|w| w == b"Employment"),
                "fixture must be compressed"
            );
            let doc = ingest_bytes("slip.pdf", &bytes, Currency::CAD, FxRate::default()).unwrap();
            assert_eq!(doc.kind, DocKind::CaT4);
            let got: Vec<_> = doc
                .fields
                .iter()
                .map(|f| (f.key.as_str(), f.amount_cents))
                .collect();
            assert_eq!(
                got,
                [("t4.employment", 71_250_40), ("t4.tax_withheld", 13_480_95)],
                "rotate {rotate}"
            );
        }
    }

    #[test]
    fn reads_to_unicode_ranges() {
        let cmap = b"1 begincodespacerange <0000> <ffff> endcodespacerange \
            2 beginbfchar <0003> <0020> <0010> <00660069> endbfchar \
            2 beginbfrange <0013> <001C> <0030> <0024> <0025> [<0041> <0042>] endbfrange";
        let map = parse_to_unicode(cmap);
        let get = |c: u32| map.get(&c).map(String::as_str);
        assert_eq!(
            (get(3), get(0x10), get(0x13), get(0x1C)),
            (Some(" "), Some("fi"), Some("0"), Some("9"))
        );
        assert_eq!(
            (get(0x24), get(0x25), get(0x26)),
            (Some("A"), Some("B"), None)
        );
    }

    /// A panic would freeze the browser tab, so damaged files must only ever return an error or text.
    #[test]
    fn damaged_pdfs_never_panic() {
        let good = sample_t4(0);
        for cut in (0..good.len()).step_by(7) {
            let _ = ingest_bytes("cut.pdf", &good[..cut], Currency::CAD, FxRate::default());
        }
        let mut seed = 0x2026_u32;
        for _ in 0..3_000 {
            let mut bad = good.clone();
            for _ in 0..4 {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let i = (seed >> 8) as usize % bad.len();
                bad[i] = (seed >> 3) as u8;
            }
            let _ = ingest_bytes("bad.pdf", &bad, Currency::CAD, FxRate::default());
        }
        assert!(ingest_bytes("not.pdf", b"hello", Currency::CAD, FxRate::default()).is_err());
    }
}
