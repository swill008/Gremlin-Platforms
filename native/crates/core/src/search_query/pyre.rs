// SPDX-License-Identifier: GPL-3.0-only

//! Python's `re` pattern syntax, read the way `sre_parse` reads it and written out as a
//! `fancy_regex` pattern with Python's meaning.
//!
//! - [`parse`] gives the same errors as `re.compile` (text and position, including the
//!   "(line N, column M)" Python adds when the pattern has a newline), the width check of
//!   look-behinds ("look-behind requires fixed-width pattern", which has no position), and
//!   the tree.
//! - [`emit`] writes the tree for `fancy_regex`: `\w` `\W` `\b` `\B` `\d` `\s` as Python
//!   defines them (`str.isalnum` or `_`, `str.isdecimal`, `str.isspace`), `^` and `$` as
//!   Python reads them, and `IGNORECASE` as `sre` does it (a letter matches its class from
//!   `testdata/python_icase.txt`, made from Python's own `_sre` by `make_search_query.py`;
//!   with the `a` flag only ASCII letters fold). Nothing is left to `fancy_regex`'s case
//!   rules.
//!
//! Not covered: the names in `\N{name}` (no Unicode name table here; it answers
//! "undefined character name"), and verbose mode only skips what Python skips.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::sync::OnceLock;

use crate::py_repr::str_repr;
use crate::pytext;

const ICASE: &str = include_str!("testdata/python_icase.txt");
const WORD: &str = include_str!("testdata/python_word.txt");
/// Python 3.13's `unicodedata` names, gzip, one `<hex> <name>` line per character name
/// (aliases among them) and `R <prefix> <first> <last>` for names made of a prefix and the
/// code point (`CJK UNIFIED IDEOGRAPH-4E00`).
const NAMES: &[u8] = include_bytes!("testdata/python_names.gz");
const DIGIT: &str = include_str!("testdata/python_digit.txt");

/// `_sre.MAXREPEAT` and the cap of `getwidth`.
const MAXREPEAT: u64 = 4_294_967_295;
const MAXWIDTH: u64 = 1 << 32;

// Python's flag bits (only these matter here).
const F_I: u8 = 1;
const F_L: u8 = 2;
const F_M: u8 = 4;
const F_S: u8 = 8;
const F_X: u8 = 16;
const F_A: u8 = 32;
const F_U: u8 = 64;
const TYPE_FLAGS: u8 = F_L | F_A | F_U;

// ---------------------------------------------------------------- tables

struct Tables {
    /// Class number per character that has one.
    class_of: HashMap<char, usize>,
    classes: Vec<Vec<char>>,
    /// Members of a class that are uncased (a literal of them is exact).
    uncased: HashSet<char>,
    /// Every classed character, sorted, for ranges.
    sorted: Vec<char>,
    word: Vec<(u32, u32)>,
    digit: Vec<(u32, u32)>,
}

fn hex(text: &str) -> u32 {
    u32::from_str_radix(text, 16).unwrap_or(0)
}

fn ranges(source: &str) -> Vec<(u32, u32)> {
    source
        .lines()
        .filter_map(|l| l.split_once(' '))
        .map(|(a, b)| (hex(a), hex(b)))
        .collect()
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let mut class_of = HashMap::new();
        let mut classes = Vec::new();
        let mut uncased = HashSet::new();
        for line in ICASE.lines() {
            let Some((kind, rest)) = line.split_once(' ') else {
                continue;
            };
            let chars: Vec<char> = rest
                .split(' ')
                .filter(|h| !h.is_empty())
                .filter_map(|h| char::from_u32(hex(h)))
                .collect();
            if kind == "C" {
                for &c in &chars {
                    class_of.insert(c, classes.len());
                }
                classes.push(chars);
            } else {
                uncased.extend(chars);
            }
        }
        let mut sorted: Vec<char> = class_of.keys().copied().collect();
        sorted.sort_unstable();
        Tables {
            class_of,
            classes,
            uncased,
            sorted,
            word: ranges(WORD),
            digit: ranges(DIGIT),
        }
    })
}

struct Names {
    by_name: HashMap<String, char>,
    /// (prefix, first, last) of the names that end in the code point.
    spans: Vec<(String, u32, u32)>,
}

fn names() -> &'static Names {
    static N: OnceLock<Names> = OnceLock::new();
    N.get_or_init(|| {
        use std::io::Read as _;
        let mut text = String::new();
        let _ = flate2::read::GzDecoder::new(NAMES).read_to_string(&mut text);
        let mut by_name = HashMap::new();
        let mut spans = Vec::new();
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("R ") {
                let mut parts = rest.rsplitn(3, ' ');
                let (last, first, prefix) = (parts.next(), parts.next(), parts.next());
                if let (Some(last), Some(first), Some(prefix)) = (last, first, prefix) {
                    spans.push((prefix.to_owned(), hex(first), hex(last)));
                }
            } else if let Some((cp, name)) = line.split_once(' ') {
                if let Some(c) = char::from_u32(hex(cp)) {
                    by_name.insert(name.to_owned(), c);
                }
            }
        }
        Names { by_name, spans }
    })
}

/// `unicodedata.lookup(name)` as one character (a named sequence is "not found", as in
/// `sre_parse`). Names are matched in upper case.
fn lookup_name(name: &str) -> Option<char> {
    let upper = name.to_ascii_uppercase();
    let table = names();
    if let Some(&c) = table.by_name.get(&upper) {
        return Some(c);
    }
    let (prefix, digits) = upper.rsplit_once('-')?;
    if !(4..=5).contains(&digits.len()) || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let cp = hex(digits);
    let shortest = if cp < 0x10000 { 4 } else { 5 };
    if digits.len() != shortest {
        return None;
    }
    table
        .spans
        .iter()
        .any(|(p, first, last)| p == prefix && (*first..=*last).contains(&cp))
        .then(|| char::from_u32(cp))
        .flatten()
}

fn char_text(c: char) -> String {
    if c.is_ascii_alphanumeric() {
        c.to_string()
    } else {
        format!("\\x{{{:x}}}", c as u32)
    }
}

fn range_text(a: u32, b: u32) -> String {
    let one = |v: u32| char_text(char::from_u32(v).unwrap_or('\u{fffd}'));
    if a == b {
        one(a)
    } else {
        format!("{}-{}", one(a), one(b))
    }
}

fn ranges_text(r: &[(u32, u32)]) -> String {
    r.iter().map(|&(a, b)| range_text(a, b)).collect()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum CatKind {
    Digit,
    Space,
    Word,
}

/// The body of a class (no brackets) for `\d`, `\s` or `\w`.
fn cat_body(kind: CatKind, ascii: bool, ascii_text: bool) -> String {
    // The text only has ASCII characters: what the class says of other characters does
    // not matter, so the short form is the same match.
    if ascii_text && !ascii {
        return match kind {
            CatKind::Digit => "0-9",
            CatKind::Space => "\\x{9}-\\x{d}\\x{1c}-\\x{20}",
            CatKind::Word => "a-zA-Z0-9_",
        }
        .to_owned();
    }
    match (kind, ascii) {
        (CatKind::Digit, true) => "0-9".to_owned(),
        (CatKind::Space, true) => "\\x{20}\\x{9}-\\x{d}".to_owned(),
        (CatKind::Word, true) => "a-zA-Z0-9_".to_owned(),
        (CatKind::Digit, false) => ranges_text(&tables().digit),
        (CatKind::Space, false) => "\\x{9}-\\x{d}\\x{1c}-\\x{20}\\x{85}\\x{a0}\\x{1680}\\x{2000}-\\x{200a}\\x{2028}\\x{2029}\\x{202f}\\x{205f}\\x{3000}".to_owned(),
        (CatKind::Word, false) => ranges_text(&tables().word),
    }
}

// ------------------------------------------------------------------ tree

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum AtKind {
    Start,
    End,
    StrStart,
    StrEnd,
    Boundary,
    NonBoundary,
}

#[derive(Clone, Debug)]
enum Item {
    Lit(char),
    Range(char, char),
    Cat(CatKind, bool),
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    Greedy,
    Lazy,
    Possessive,
}

#[derive(Clone, Debug)]
enum Kind {
    Capture(Option<String>),
    NonCap,
    Atomic,
    Look { behind: bool, negative: bool },
}

type Seq = Vec<Node>;

#[derive(Clone, Debug)]
enum Node {
    Lit(char, u8),
    Any(u8),
    Set(bool, Vec<Item>, u8),
    Cat(CatKind, bool, u8),
    At(AtKind, u8),
    Group(Kind, Vec<Seq>),
    Repeat {
        min: u64,
        max: u64,
        mode: Mode,
        item: Box<Node>,
    },
    BackRef(usize, u8),
    Cond(usize, Seq, Option<Seq>),
}

/// A parsed pattern.
pub struct Tree {
    root: Vec<Seq>,
}

// ---------------------------------------------------------------- parser

/// One token of Python's tokenizer: a character, or a backslash and the next one.
#[derive(Clone, Copy)]
struct Tok(char, Option<char>);

impl Tok {
    fn len(self) -> usize {
        1 + usize::from(self.1.is_some())
    }
    fn is(self, c: char) -> bool {
        self.1.is_none() && self.0 == c
    }
    fn text(self) -> String {
        let mut t = self.0.to_string();
        t.extend(self.1);
        t
    }
}

#[derive(Clone, Copy, Default)]
struct Delta {
    add: u8,
    del: u8,
}

enum Esc {
    Lit(char),
    Cat(CatKind, bool),
    At(AtKind),
    Back(usize),
}

struct Parser {
    s: Vec<char>,
    i: usize,
    groups: usize,
    widths: Vec<Option<(u64, u64)>>,
    names: Vec<(String, usize)>,
    lookbehind: Option<usize>,
    global: u8,
    refpos: Vec<(usize, usize)>,
}

type R<T> = Result<T, String>;

fn chr(v: u32) -> Option<char> {
    char::from_u32(v)
}

fn is_ident(name: &str) -> bool {
    let mut cs = name.chars();
    cs.next()
        .is_some_and(|c| c == '_' || (pytext::is_alnum(c) && !c.is_ascii_digit()))
        && cs.all(|c| c == '_' || pytext::is_alnum(c))
}

impl Parser {
    fn fmt(&self, msg: &str, pos: usize) -> String {
        let mut m = format!("{msg} at position {pos}");
        if self.s.contains(&'\n') {
            let pos = pos.min(self.s.len());
            let line = self.s[..pos].iter().filter(|&&c| c == '\n').count() + 1;
            let col = match self.s[..pos].iter().rposition(|&c| c == '\n') {
                Some(at) => pos - at,
                None => pos + 1,
            };
            let _ = write!(m, " (line {line}, column {col})");
        }
        m
    }

    fn err<T>(&self, msg: &str, offset: usize) -> R<T> {
        Err(self.fmt(msg, self.i.saturating_sub(offset)))
    }

    /// The tokenizer raises when a lone trailing backslash becomes the next token.
    fn check_end(&self) -> R<()> {
        if self.i + 1 == self.s.len() && self.s[self.i] == '\\' {
            return Err(self.fmt("bad escape (end of pattern)", self.s.len() - 1));
        }
        Ok(())
    }

    fn peek(&self) -> Option<Tok> {
        let c = *self.s.get(self.i)?;
        if c == '\\' {
            Some(Tok(c, self.s.get(self.i + 1).copied()))
        } else {
            Some(Tok(c, None))
        }
    }

    fn get(&mut self) -> R<Option<Tok>> {
        let t = self.peek();
        if let Some(t) = t {
            self.i += t.len();
            self.check_end()?;
        }
        Ok(t)
    }

    fn matches(&mut self, c: char) -> R<bool> {
        if self.peek().is_some_and(|t| t.is(c)) {
            self.get()?;
            return Ok(true);
        }
        Ok(false)
    }

    fn while_in(&mut self, n: usize, ok: impl Fn(char) -> bool) -> R<String> {
        let mut out = String::new();
        for _ in 0..n {
            match self.peek() {
                Some(t) if t.1.is_none() && ok(t.0) => {
                    out.push(t.0);
                    self.get()?;
                }
                _ => break,
            }
        }
        Ok(out)
    }

    fn until(&mut self, term: char, name: &str) -> R<String> {
        let mut result = String::new();
        loop {
            let c = self.get()?;
            let Some(c) = c else {
                if result.is_empty() {
                    return self.err(&format!("missing {name}"), 0);
                }
                return self.err(
                    &format!("missing {term}, unterminated name"),
                    result.chars().count(),
                );
            };
            if c.is(term) {
                if result.is_empty() {
                    return self.err(&format!("missing {name}"), 1);
                }
                return Ok(result);
            }
            result.push_str(&c.text());
        }
    }

    fn open_group(&mut self, name: Option<&str>) -> Result<usize, String> {
        let gid = self.groups;
        self.widths.push(None);
        self.groups += 1;
        if let Some(name) = name {
            if let Some((_, old)) = self.names.iter().find(|(n, _)| n == name) {
                return Err(format!(
                    "redefinition of group name {} as group {gid}; was group {old}",
                    str_repr(name)
                ));
            }
            self.names.push((name.to_owned(), gid));
        }
        Ok(gid)
    }

    fn check_group(&self, gid: usize) -> bool {
        gid < self.groups && self.widths[gid].is_some()
    }

    fn check_lookbehind_group(&self, gid: usize) -> R<()> {
        if let Some(lb) = self.lookbehind {
            if !self.check_group(gid) {
                return self.err("cannot refer to an open group", 0);
            }
            if gid >= lb {
                return self.err(
                    "cannot refer to group defined in the same lookbehind subpattern",
                    0,
                );
            }
        }
        Ok(())
    }

    fn eff(&self, d: Delta) -> u8 {
        (self.global | d.add) & !d.del
    }

    fn parse_sub(&mut self, verbose: bool, nested: usize, d: Delta) -> R<Vec<Seq>> {
        let mut alts: Vec<Seq> = Vec::new();
        loop {
            let first = nested == 0 && alts.is_empty();
            alts.push(self.parse_seq(verbose, first, d)?);
            if !self.matches('|')? {
                break;
            }
        }
        // The nesting level of the groups below is counted from here.
        Ok(alts)
    }

    fn escape(&mut self, tok: Tok, in_class: bool) -> R<Esc> {
        let e = tok.1.unwrap_or('\\');
        let text = tok.text();
        let simple = match e {
            'a' => Some('\u{7}'),
            'f' => Some('\u{c}'),
            'n' => Some('\n'),
            'r' => Some('\r'),
            't' => Some('\t'),
            'v' => Some('\u{b}'),
            '\\' => Some('\\'),
            _ => None,
        };
        let cat = match e {
            'd' => Some((CatKind::Digit, false)),
            'D' => Some((CatKind::Digit, true)),
            's' => Some((CatKind::Space, false)),
            'S' => Some((CatKind::Space, true)),
            'w' => Some((CatKind::Word, false)),
            'W' => Some((CatKind::Word, true)),
            _ => None,
        };
        if in_class {
            if e == 'b' {
                return Ok(Esc::Lit('\u{8}'));
            }
            if let Some(c) = simple {
                return Ok(Esc::Lit(c));
            }
            if let Some((k, n)) = cat {
                return Ok(Esc::Cat(k, n));
            }
        } else {
            let at = match e {
                'A' => Some(AtKind::StrStart),
                'b' => Some(AtKind::Boundary),
                'B' => Some(AtKind::NonBoundary),
                'Z' => Some(AtKind::StrEnd),
                _ => None,
            };
            if let Some(a) = at {
                return Ok(Esc::At(a));
            }
            if let Some((k, n)) = cat {
                return Ok(Esc::Cat(k, n));
            }
            if let Some(c) = simple {
                return Ok(Esc::Lit(c));
            }
        }
        let mut escape = text;
        let bad = |p: &Self, escape: &str| -> R<Esc> {
            p.err(&format!("bad escape {escape}"), escape.chars().count())
        };
        match e {
            'x' | 'u' | 'U' => {
                let want = match e {
                    'x' => 2,
                    'u' => 4,
                    _ => 8,
                };
                escape.push_str(&self.while_in(want, |c| c.is_ascii_hexdigit())?);
                if escape.chars().count() != want + 2 {
                    return self.err(
                        &format!("incomplete escape {escape}"),
                        escape.chars().count(),
                    );
                }
                let v = hex(&escape[2..]);
                if e == 'U' && v > 0x10ffff {
                    return bad(self, &escape);
                }
                Ok(Esc::Lit(chr(v).unwrap_or('\u{fffe}')))
            }
            'N' => {
                if !self.matches('{')? {
                    return self.err("missing {", 0);
                }
                let name = self.until('}', "character name")?;
                if let Some(c) = lookup_name(&name) {
                    return Ok(Esc::Lit(c));
                }
                self.err(
                    &format!("undefined character name {}", str_repr(&name)),
                    name.chars().count() + 4,
                )
            }
            '0'..='7' if in_class || e == '0' => {
                escape.push_str(&self.while_in(2, |c| ('0'..='7').contains(&c))?);
                let v = u32::from_str_radix(&escape[1..], 8).unwrap_or(0);
                if v > 0o377 {
                    return self.err(
                        &format!("octal escape value {escape} outside of range 0-0o377"),
                        escape.chars().count(),
                    );
                }
                Ok(Esc::Lit(chr(v).unwrap_or('\0')))
            }
            '0'..='9' if in_class => bad(self, &escape),
            '0'..='9' => {
                if self
                    .peek()
                    .is_some_and(|t| t.1.is_none() && t.0.is_ascii_digit())
                {
                    let t = self.get()?.unwrap_or(Tok('0', None));
                    escape.push(t.0);
                    let cs: Vec<char> = escape.chars().collect();
                    let oct = |c: char| ('0'..='7').contains(&c);
                    if oct(cs[1])
                        && oct(cs[2])
                        && self.peek().is_some_and(|t| t.1.is_none() && oct(t.0))
                    {
                        let t = self.get()?.unwrap_or(Tok('0', None));
                        escape.push(t.0);
                        let v = u32::from_str_radix(&escape[1..], 8).unwrap_or(0);
                        if v > 0o377 {
                            return self.err(
                                &format!("octal escape value {escape} outside of range 0-0o377"),
                                escape.chars().count(),
                            );
                        }
                        return Ok(Esc::Lit(chr(v).unwrap_or('\0')));
                    }
                }
                let group: usize = escape[1..].parse().unwrap_or(usize::MAX);
                if group < self.groups {
                    if !self.check_group(group) {
                        return self.err("cannot refer to an open group", escape.chars().count());
                    }
                    self.check_lookbehind_group(group)?;
                    return Ok(Esc::Back(group));
                }
                self.err(
                    &format!("invalid group reference {group}"),
                    escape.chars().count() - 1,
                )
            }
            c if c.is_ascii_alphabetic() => bad(self, &escape),
            c => Ok(Esc::Lit(c)),
        }
    }

    fn set(&mut self, here: usize) -> R<Node> {
        let mut items: Vec<Item> = Vec::new();
        let negate = self.matches('^')?;
        let unterminated = |p: &Self| p.err("unterminated character set", p.i - here);
        loop {
            let Some(this) = self.get()? else {
                return unterminated(self);
            };
            if this.is(']') && !items.is_empty() {
                break;
            }
            let code1 = if this.1.is_some() {
                self.escape(this, true)?
            } else {
                Esc::Lit(this.0)
            };
            let item1 = |e: Esc| match e {
                Esc::Lit(c) => Item::Lit(c),
                Esc::Cat(k, n) => Item::Cat(k, n),
                _ => Item::Lit('\0'),
            };
            if self.matches('-')? {
                let Some(that) = self.get()? else {
                    return unterminated(self);
                };
                if that.is(']') {
                    items.push(item1(code1));
                    items.push(Item::Lit('-'));
                    break;
                }
                let code2 = if that.1.is_some() {
                    self.escape(that, true)?
                } else {
                    Esc::Lit(that.0)
                };
                let (Esc::Lit(lo), Esc::Lit(hi)) = (&code1, &code2) else {
                    return self.err(
                        &format!("bad character range {}-{}", this.text(), that.text()),
                        this.len() + 1 + that.len(),
                    );
                };
                if hi < lo {
                    return self.err(
                        &format!("bad character range {}-{}", this.text(), that.text()),
                        this.len() + 1 + that.len(),
                    );
                }
                items.push(Item::Range(*lo, *hi));
            } else {
                items.push(item1(code1));
            }
        }
        Ok(Node::Set(negate, items, 0))
    }

    fn flags(&mut self, first: char) -> R<Option<(u8, u8)>> {
        let flag = |c: char| match c {
            'i' => Some(F_I),
            'L' => Some(F_L),
            'm' => Some(F_M),
            's' => Some(F_S),
            'x' => Some(F_X),
            'a' => Some(F_A),
            'u' => Some(F_U),
            _ => None,
        };
        let mut c = Some(first);
        let (mut add, mut del) = (0u8, 0u8);
        if first != '-' {
            loop {
                let ch = c.unwrap_or(' ');
                let f = flag(ch).unwrap_or(0);
                if ch == 'L' {
                    return self.err(
                        "bad inline flags: cannot use 'L' flag with a str pattern",
                        0,
                    );
                }
                add |= f;
                if f & TYPE_FLAGS != 0 && add & TYPE_FLAGS != f {
                    return self.err(
                        "bad inline flags: flags 'a', 'u' and 'L' are incompatible",
                        0,
                    );
                }
                c = self.get()?.map(|t| t.0);
                let Some(ch) = c else {
                    return self.err("missing -, : or )", 0);
                };
                if matches!(ch, ')' | '-' | ':') {
                    break;
                }
                if flag(ch).is_none() {
                    let msg = if ch.is_alphabetic() {
                        "unknown flag"
                    } else {
                        "missing -, : or )"
                    };
                    return self.err(msg, 1);
                }
            }
        }
        if c == Some(')') {
            self.global |= add;
            return Ok(None);
        }
        if c == Some('-') {
            c = self.get()?.map(|t| t.0);
            let Some(ch) = c else {
                return self.err("missing flag", 0);
            };
            if flag(ch).is_none() {
                let msg = if ch.is_alphabetic() {
                    "unknown flag"
                } else {
                    "missing flag"
                };
                return self.err(msg, 1);
            }
            loop {
                let ch = c.unwrap_or(' ');
                let f = flag(ch).unwrap_or(0);
                if f & TYPE_FLAGS != 0 {
                    return self.err(
                        "bad inline flags: cannot turn off flags 'a', 'u' and 'L'",
                        0,
                    );
                }
                del |= f;
                c = self.get()?.map(|t| t.0);
                let Some(ch) = c else {
                    return self.err("missing :", 0);
                };
                if ch == ':' {
                    break;
                }
                if flag(ch).is_none() {
                    let msg = if ch.is_alphabetic() {
                        "unknown flag"
                    } else {
                        "missing :"
                    };
                    return self.err(msg, 1);
                }
            }
        }
        if add & del != 0 {
            return self.err("bad inline flags: flag turned on and off", 1);
        }
        Ok(Some((add, del)))
    }

    #[allow(clippy::too_many_lines, reason = "mirrors sre_parse._parse")]
    fn parse_seq(&mut self, verbose_in: bool, first: bool, d: Delta) -> R<Seq> {
        let mut verbose = verbose_in;
        let mut seq: Seq = Vec::new();
        while let Some(this) = self.peek() {
            if this.is('|') || this.is(')') {
                break;
            }
            self.get()?;
            if verbose {
                if matches!(this.0, ' ' | '\t' | '\n' | '\r' | '\u{b}' | '\u{c}')
                    && this.1.is_none()
                {
                    continue;
                }
                if this.is('#') {
                    loop {
                        match self.get()? {
                            None => break,
                            Some(t) if t.is('\n') => break,
                            Some(_) => {}
                        }
                    }
                    continue;
                }
            }
            let f = self.eff(d);
            if this.1.is_some() {
                match self.escape(this, false)? {
                    Esc::Lit(c) => seq.push(Node::Lit(c, f)),
                    Esc::Cat(k, n) => seq.push(Node::Cat(k, n, f)),
                    Esc::At(a) => seq.push(Node::At(a, f)),
                    Esc::Back(g) => seq.push(Node::BackRef(g, f)),
                }
                continue;
            }
            let c = this.0;
            if !".\\[{()*+?^$|".contains(c) {
                seq.push(Node::Lit(c, f));
                continue;
            }
            match c {
                '[' => {
                    let here = self.i - 1;
                    let mut node = self.set(here)?;
                    if let Node::Set(_, _, ff) = &mut node {
                        *ff = f;
                    }
                    seq.push(node);
                }
                '*' | '+' | '?' | '{' => {
                    let here = self.i;
                    let (min, max) = match c {
                        '?' => (0, 1),
                        '*' => (0, MAXREPEAT),
                        '+' => (1, MAXREPEAT),
                        _ => {
                            if self.peek().is_some_and(|t| t.is('}')) {
                                seq.push(Node::Lit('{', f));
                                continue;
                            }
                            let digits =
                                |p: &mut Self| p.while_in(usize::MAX, |c| c.is_ascii_digit());
                            let lo = digits(self)?;
                            let hi = if self.matches(',')? {
                                digits(self)?
                            } else {
                                lo.clone()
                            };
                            if !self.matches('}')? {
                                seq.push(Node::Lit('{', f));
                                self.i = here;
                                self.check_end()?;
                                continue;
                            }
                            let big = || "the repetition number is too large".to_owned();
                            let min = if lo.is_empty() {
                                0
                            } else {
                                lo.parse::<u64>()
                                    .ok()
                                    .filter(|v| *v < MAXREPEAT)
                                    .ok_or_else(big)?
                            };
                            let max = if hi.is_empty() {
                                MAXREPEAT
                            } else {
                                let m = hi
                                    .parse::<u64>()
                                    .ok()
                                    .filter(|v| *v < MAXREPEAT)
                                    .ok_or_else(big)?;
                                if m < min {
                                    return self
                                        .err("min repeat greater than max repeat", self.i - here);
                                }
                                m
                            };
                            (min, max)
                        }
                    };
                    let item_err = match seq.last() {
                        None | Some(Node::At(..)) => Some("nothing to repeat"),
                        Some(Node::Repeat { .. }) => Some("multiple repeat"),
                        _ => None,
                    };
                    if let Some(msg) = item_err {
                        return self.err(msg, self.i - here + 1);
                    }
                    let item = Box::new(seq.pop().unwrap_or(Node::Any(0)));
                    let mode = if self.matches('?')? {
                        Mode::Lazy
                    } else if self.matches('+')? {
                        Mode::Possessive
                    } else {
                        Mode::Greedy
                    };
                    seq.push(Node::Repeat {
                        min,
                        max,
                        mode,
                        item,
                    });
                }
                '.' => seq.push(Node::Any(f)),
                '(' => {
                    let start = self.i - 1;
                    if let Some(node) = self.group(start, &mut verbose, first, &seq, d)? {
                        seq.push(node);
                    }
                }
                '^' => seq.push(Node::At(AtKind::Start, f)),
                '$' => seq.push(Node::At(AtKind::End, f)),
                _ => seq.push(Node::Lit(c, f)),
            }
        }
        Ok(seq)
    }

    #[allow(clippy::too_many_lines, reason = "mirrors sre_parse._parse")]
    fn group(
        &mut self,
        start: usize,
        verbose: &mut bool,
        first: bool,
        seq: &Seq,
        d: Delta,
    ) -> R<Option<Node>> {
        let mut capture = true;
        let mut atomic = false;
        let mut name: Option<String> = None;
        let (mut add, mut del) = (0u8, 0u8);
        if self.matches('?')? {
            let Some(ch) = self.get()? else {
                return self.err("unexpected end of pattern", 0);
            };
            let c = ch.0;
            if ch.1.is_some() {
                return self.err(&format!("unknown extension ?{}", ch.text()), ch.len() + 1);
            }
            match c {
                'P' => {
                    if self.matches('<')? {
                        let n = self.until('>', "group name")?;
                        if !is_ident(&n) {
                            return self.err(
                                &format!("bad character in group name {}", str_repr(&n)),
                                n.chars().count() + 1,
                            );
                        }
                        name = Some(n);
                    } else if self.matches('=')? {
                        let n = self.until(')', "group name")?;
                        let len = n.chars().count() + 1;
                        if !is_ident(&n) {
                            return self.err(
                                &format!("bad character in group name {}", str_repr(&n)),
                                len,
                            );
                        }
                        let Some(&(_, gid)) = self.names.iter().find(|(k, _)| *k == n) else {
                            return self.err(&format!("unknown group name {}", str_repr(&n)), len);
                        };
                        if !self.check_group(gid) {
                            return self.err("cannot refer to an open group", len);
                        }
                        self.check_lookbehind_group(gid)?;
                        return Ok(Some(Node::BackRef(gid, self.eff(d))));
                    } else {
                        let Some(x) = self.get()? else {
                            return self.err("unexpected end of pattern", 0);
                        };
                        return self.err(&format!("unknown extension ?P{}", x.text()), x.len() + 2);
                    }
                }
                ':' => capture = false,
                '>' => {
                    capture = false;
                    atomic = true;
                }
                '#' => {
                    loop {
                        if self.peek().is_none() {
                            return self.err("missing ), unterminated comment", self.i - start);
                        }
                        if self.get()?.is_some_and(|t| t.is(')')) {
                            break;
                        }
                    }
                    return Ok(None);
                }
                '=' | '!' | '<' => {
                    let mut kind = c;
                    let mut behind = false;
                    let mut saved = None;
                    if c == '<' {
                        let Some(x) = self.get()? else {
                            return self.err("unexpected end of pattern", 0);
                        };
                        if !(x.is('=') || x.is('!')) {
                            return self
                                .err(&format!("unknown extension ?<{}", x.text()), x.len() + 2);
                        }
                        kind = x.0;
                        behind = true;
                        saved = self.lookbehind;
                        if saved.is_none() {
                            self.lookbehind = Some(self.groups);
                        }
                    }
                    let p = self.parse_sub(*verbose, 1, d)?;
                    if behind && saved.is_none() {
                        self.lookbehind = None;
                    }
                    if !self.matches(')')? {
                        return self.err("missing ), unterminated subpattern", self.i - start);
                    }
                    return Ok(Some(Node::Group(
                        Kind::Look {
                            behind,
                            negative: kind == '!',
                        },
                        p,
                    )));
                }
                '(' => {
                    let cond = self.until(')', "group name")?;
                    let len = cond.chars().count() + 1;
                    let gid = if is_ident(&cond) {
                        match self.names.iter().find(|(k, _)| *k == cond) {
                            Some(&(_, g)) => g,
                            None => {
                                return self
                                    .err(&format!("unknown group name {}", str_repr(&cond)), len);
                            }
                        }
                    } else {
                        let ascii = cond.chars().all(|c| c.is_ascii_digit());
                        let Some(n) = ascii.then(|| cond.parse::<usize>().ok()).flatten() else {
                            return self.err(
                                &format!("bad character in group name {}", str_repr(&cond)),
                                len,
                            );
                        };
                        if n == 0 {
                            return self.err("bad group number", len);
                        }
                        if n >= 1 << 31 {
                            return self.err(&format!("invalid group reference {n}"), len);
                        }
                        if !self.refpos.iter().any(|(g, _)| *g == n) {
                            self.refpos.push((n, self.i - len));
                        }
                        n
                    };
                    self.check_lookbehind_group(gid)?;
                    let yes = self.parse_seq(*verbose, false, d)?;
                    let no = if self.matches('|')? {
                        let no = self.parse_seq(*verbose, false, d)?;
                        if self.peek().is_some_and(|t| t.is('|')) {
                            return self.err("conditional backref with more than two branches", 0);
                        }
                        Some(no)
                    } else {
                        None
                    };
                    if !self.matches(')')? {
                        return self.err("missing ), unterminated subpattern", self.i - start);
                    }
                    return Ok(Some(Node::Cond(gid, yes, no)));
                }
                x if "iLmsxau-".contains(x) => match self.flags(x)? {
                    None => {
                        if !first || !seq.is_empty() {
                            return self.err(
                                "global flags not at the start of the expression",
                                self.i - start,
                            );
                        }
                        *verbose = self.global & F_X != 0;
                        return Ok(None);
                    }
                    Some((a, dl)) => {
                        capture = false;
                        add = a;
                        del = dl;
                    }
                },
                x => return self.err(&format!("unknown extension ?{x}"), 2),
            }
        }
        let gid = if capture {
            match self.open_group(name.as_deref()) {
                Ok(g) => Some(g),
                Err(msg) => {
                    let len = name.as_ref().map_or(0, |n| n.chars().count()) + 1;
                    return Err(self.fmt(&msg, self.i.saturating_sub(len)));
                }
            }
        } else {
            None
        };
        let sub_verbose = (*verbose || add & F_X != 0) && del & F_X == 0;
        let nd = Delta {
            add: (d.add | add) & !del,
            del: (d.del & !add) | del,
        };
        let p = self.parse_sub(sub_verbose, 1, nd)?;
        if !self.matches(')')? {
            return self.err("missing ), unterminated subpattern", self.i - start);
        }
        let kind = match gid {
            Some(g) => {
                self.widths[g] = Some(width_alts(&p, &self.widths));
                Kind::Capture(name)
            }
            None if atomic => Kind::Atomic,
            None => Kind::NonCap,
        };
        Ok(Some(Node::Group(kind, p)))
    }
}

// ----------------------------------------------------------------- width

fn cap(v: u64) -> u64 {
    v.min(MAXWIDTH)
}

fn width_alts(alts: &[Seq], groups: &[Option<(u64, u64)>]) -> (u64, u64) {
    let (mut lo, mut hi) = (MAXREPEAT - 1, 0);
    for a in alts {
        let (l, h) = width_seq(a, groups);
        lo = lo.min(l);
        hi = hi.max(h);
    }
    if alts.len() == 1 {
        return width_seq(&alts[0], groups);
    }
    (lo, hi)
}

fn width_seq(seq: &[Node], groups: &[Option<(u64, u64)>]) -> (u64, u64) {
    let (mut lo, mut hi) = (0u64, 0u64);
    for n in seq {
        let (l, h) = match n {
            Node::Lit(..) | Node::Any(_) | Node::Set(..) | Node::Cat(..) => (1, 1),
            Node::At(..) | Node::Group(Kind::Look { .. }, _) => (0, 0),
            Node::Group(_, alts) => width_alts(alts, groups),
            Node::Repeat { min, max, item, .. } => {
                let (l, h) = width_seq(std::slice::from_ref(item), groups);
                (l.saturating_mul(*min), h.saturating_mul(*max))
            }
            Node::BackRef(g, _) => groups.get(*g).copied().flatten().unwrap_or((0, 0)),
            Node::Cond(_, yes, no) => {
                let (mut l, mut h) = width_seq(yes, groups);
                match no {
                    Some(no) => {
                        let (nl, nh) = width_seq(no, groups);
                        l = l.min(nl);
                        h = h.max(nh);
                    }
                    None => l = 0,
                }
                (l, h)
            }
        };
        lo = lo.saturating_add(l);
        hi = hi.saturating_add(h);
    }
    (cap(lo), cap(hi))
}

/// `sre_compile`'s look-behind check, in compile order.
fn check_behind(seq: &[Node], groups: &[Option<(u64, u64)>]) -> Result<(), String> {
    for n in seq {
        match n {
            Node::Group(kind, alts) => {
                if let Kind::Look { behind: true, .. } = kind {
                    let (lo, hi) = width_alts(alts, groups);
                    if lo != hi {
                        return Err("look-behind requires fixed-width pattern".to_owned());
                    }
                }
                for a in alts {
                    check_behind(a, groups)?;
                }
            }
            Node::Repeat { item, .. } => check_behind(std::slice::from_ref(item), groups)?,
            Node::Cond(_, yes, no) => {
                check_behind(yes, groups)?;
                if let Some(no) = no {
                    check_behind(no, groups)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Python's `re.compile` of the pattern: its error text, or the tree. `ignore_case` is the
/// `re.IGNORECASE` argument.
pub fn parse(pattern: &str, ignore_case: bool) -> Result<Tree, String> {
    let mut p = Parser {
        s: pattern.chars().collect(),
        i: 0,
        groups: 1,
        widths: vec![None],
        names: Vec::new(),
        lookbehind: None,
        global: if ignore_case { F_I } else { 0 },
        refpos: Vec::new(),
    };
    p.check_end()?;
    let root = p.parse_sub(false, 0, Delta::default())?;
    if p.peek().is_some() {
        return p.err("unbalanced parenthesis", 0);
    }
    for &(g, pos) in &p.refpos {
        if g >= p.groups {
            return Err(p.fmt(&format!("invalid group reference {g}"), pos));
        }
    }
    for a in &root {
        check_behind(a, &p.widths)?;
    }
    Ok(Tree { root })
}

// -------------------------------------------------------------- emission

struct Emit {
    shift: usize,
    ascii_text: bool,
}

/// The pattern for `fancy_regex`. `shift` is added to every group number a back-reference
/// or condition uses (for a pattern written inside another that has its own capture group
/// first).
pub fn emit(tree: &Tree, shift: usize, ascii_text: bool) -> String {
    let e = Emit { shift, ascii_text };
    e.alts(&tree.root)
}

/// The node can only match the empty string (assertions): the engine does not repeat those.
fn zero_width(n: &Node) -> bool {
    match n {
        Node::At(..) | Node::Group(Kind::Look { .. }, _) => true,
        Node::Group(_, alts) => alts.iter().all(|a| a.iter().all(zero_width)),
        Node::Repeat { item, .. } => zero_width(item),
        _ => false,
    }
}

fn word_class(ascii: bool, ascii_text: bool) -> String {
    format!("[{}]", cat_body(CatKind::Word, ascii, ascii_text))
}

impl Emit {
    fn alts(&self, alts: &[Seq]) -> String {
        alts.iter()
            .map(|a| self.seq(a))
            .collect::<Vec<_>>()
            .join("|")
    }

    fn seq(&self, seq: &[Node]) -> String {
        seq.iter().map(|n| self.node(n)).collect()
    }

    fn lit(c: char, f: u8) -> String {
        if f & F_I == 0 {
            return char_text(c);
        }
        if f & F_A != 0 {
            if c.is_ascii_alphabetic() {
                return format!("[{}{}]", c.to_ascii_lowercase(), c.to_ascii_uppercase());
            }
            return char_text(c);
        }
        let t = tables();
        match t.class_of.get(&c) {
            Some(&k) if !t.uncased.contains(&c) => {
                format!(
                    "[{}]",
                    t.classes[k]
                        .iter()
                        .map(|&m| char_text(m))
                        .collect::<String>()
                )
            }
            _ => char_text(c),
        }
    }

    fn set(&self, neg: bool, items: &[Item], f: u8) -> String {
        let ascii = f & F_A != 0;
        let icase = f & F_I != 0;
        let mut out = String::from(if neg { "[^" } else { "[" });
        let mut extra: BTreeSet<char> = BTreeSet::new();
        for item in items {
            match item {
                Item::Lit(c) => {
                    out.push_str(&char_text(*c));
                    if icase {
                        Self::fold_into(&mut extra, *c, *c, ascii);
                    }
                }
                Item::Range(a, b) => {
                    out.push_str(&range_text(*a as u32, *b as u32));
                    if icase {
                        Self::fold_into(&mut extra, *a, *b, ascii);
                    }
                }
                Item::Cat(k, n) => {
                    if *n {
                        let _ = write!(out, "[^{}]", cat_body(*k, ascii, self.ascii_text));
                    } else {
                        out.push_str(&cat_body(*k, ascii, self.ascii_text));
                    }
                }
            }
        }
        for c in extra {
            out.push_str(&char_text(c));
        }
        out.push(']');
        out
    }

    /// The characters that match some character of `a..=b` ignoring case.
    fn fold_into(extra: &mut BTreeSet<char>, a: char, b: char, ascii: bool) {
        if ascii {
            for c in a..=b.min('z') {
                if c.is_ascii_alphabetic() {
                    extra.insert(c.to_ascii_lowercase());
                    extra.insert(c.to_ascii_uppercase());
                }
            }
            return;
        }
        let t = tables();
        let from = t.sorted.partition_point(|&c| c < a);
        for &c in &t.sorted[from..] {
            if c > b {
                break;
            }
            extra.extend(t.classes[t.class_of[&c]].iter().copied());
        }
    }

    fn at(&self, kind: AtKind, f: u8) -> String {
        let w = word_class(f & F_A != 0, self.ascii_text);
        match kind {
            AtKind::Start => {
                if f & F_M != 0 {
                    "(?m:^)".to_owned()
                } else {
                    "\\A".to_owned()
                }
            }
            AtKind::End => {
                if f & F_M != 0 {
                    "(?m:$)".to_owned()
                } else {
                    "(?=\\n?\\z)".to_owned()
                }
            }
            AtKind::StrStart => "\\A".to_owned(),
            AtKind::StrEnd => "\\z".to_owned(),
            AtKind::Boundary => format!("(?:(?<={w})(?!{w})|(?<!{w})(?={w}))"),
            // Python 3.13: \B never matches an empty string.
            AtKind::NonBoundary => {
                format!("(?:(?<=(?s:.))|(?=(?s:.)))(?:(?<={w})(?={w})|(?<!{w})(?!{w}))")
            }
        }
    }

    fn node(&self, n: &Node) -> String {
        match n {
            Node::Lit(c, f) => Self::lit(*c, *f),
            Node::Any(f) => {
                if f & F_S != 0 {
                    "(?s:.)".to_owned()
                } else {
                    "[^\\n]".to_owned()
                }
            }
            Node::Set(neg, items, f) => self.set(*neg, items, *f),
            Node::Cat(k, neg, f) => {
                let body = cat_body(*k, f & F_A != 0, self.ascii_text);
                format!("[{}{body}]", if *neg { "^" } else { "" })
            }
            Node::At(k, f) => self.at(*k, *f),
            Node::Group(kind, alts) => {
                let inner = self.alts(alts);
                match kind {
                    Kind::Capture(Some(name)) => format!("(?P<{name}>{inner})"),
                    Kind::Capture(None) => format!("({inner})"),
                    Kind::NonCap => format!("(?:{inner})"),
                    Kind::Atomic => format!("(?>{inner})"),
                    Kind::Look { behind, negative } => {
                        let open = match (behind, negative) {
                            (false, false) => "(?=",
                            (false, true) => "(?!",
                            (true, false) => "(?<=",
                            (true, true) => "(?<!",
                        };
                        format!("{open}{inner})")
                    }
                }
            }
            Node::Repeat {
                min,
                max,
                mode,
                item,
            } => {
                let q = match (*min, *max) {
                    (0, MAXREPEAT) => "*".to_owned(),
                    (1, MAXREPEAT) => "+".to_owned(),
                    (0, 1) => "?".to_owned(),
                    (m, MAXREPEAT) => format!("{{{m},}}"),
                    (m, x) if m == x => format!("{{{m}}}"),
                    (m, x) => format!("{{{m},{x}}}"),
                };
                if zero_width(item) {
                    // Nothing to repeat for the engine: zero times is nothing, once or
                    // more is the item itself.
                    return if *min == 0 {
                        "(?:)".to_owned()
                    } else {
                        self.node(item)
                    };
                }
                let body = format!("(?:{}){q}", self.node(item));
                match mode {
                    Mode::Greedy => body,
                    Mode::Lazy => format!("{body}?"),
                    Mode::Possessive => format!("(?>{body})"),
                }
            }
            Node::BackRef(g, f) => {
                let r = format!("\\{}", g + self.shift);
                if f & F_I != 0 {
                    format!("(?i:{r})")
                } else {
                    format!("(?:{r})")
                }
            }
            Node::Cond(g, yes, no) => {
                let mut out = format!("(?({}){}", g + self.shift, self.seq(yes));
                if let Some(no) = no {
                    out.push('|');
                    out.push_str(&self.seq(no));
                }
                out.push(')');
                out
            }
        }
    }
}
