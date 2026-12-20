// SPDX-License-Identifier: GPL-3.0-only

//! The control API's settings-defaults and Help calls (control API batch 2, `claude/plans/
//! 2026-12-19-control-api` CONTRACT-2 agent D2, answers 11a and 12a; spec page 13):
//! `options.changed`, `help.get` and `help.search`.
//!
//! `options.changed` lists the settings whose value differs from the default the option
//! registered with (11a: [`gremlin_core::config::Entry::default`]). Values are shown as
//! `options.list` shows them (a choice in its shown words, a path as text, Start with Windows
//! from Windows' own list). The control switch is never listed (only the user changes it, and
//! `settings.get` reads it); settings Options does not show (`expose` off) only with
//! `include_hidden`.
//!
//! The Help book is QML code (`qml/help/*.js`), so it is read once through the shim's QML
//! engine (12a, `window_tools_ffi::help_book_json`: chapters, topics with their HTML bodies,
//! and each topic's visible text from `help_search.js`) and cached for the rest of the run;
//! the book does not change while the program runs. `help.get` answers one topic, `help.search`
//! the Help window's rule over the typed words: every word is somewhere in the title or the
//! text, case ignored. Every call runs on the main thread (the first Help call loads the book
//! through Qt).

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use gremlin_core::config::{Config, Entry, Key, Value as Setting};
use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi, Handler};
use gremlin_core::owners::ConfigOwner;
use gremlin_ui::options_window as options;
use serde_json::{json, Map, Value};

use super::ctl_calls;

/// "Allow control from other programs": only the user changes it (13 S10), so it is never
/// reported as changed.
const SWITCH_KEY: (&str, &str, &str) = ("global", "control", "allow-other-programs");
/// `help.search` rows when `limit` is not given.
const SEARCH_LIMIT: usize = 20;
/// How much text a `help.search` snippet shows (characters).
const SNIPPET: usize = 160;

// --- the ports ---------------------------------------------------------------------------------

/// Where Options shows a setting.
pub(crate) struct Place {
    pub title: String,
    pub section: String,
    pub group: String,
}

/// Start with Windows' key: its value is Windows' own sign-in list, not the stored one.
const START_WITH_WINDOWS: (&str, &str, &str) = ("global", "general", "start-with-windows");

/// What Options says of a setting (the Options window's backend, or a fake).
pub(crate) trait OptionsLook: Send + Sync {
    /// Where Options lists the setting, `None` when it does not.
    fn place(&self, key: &Key) -> Option<Place>;
    /// A stored value as `options.list` shows it; `live` is the setting's own value (a live
    /// reader such as Start with Windows applies), else a registered default.
    fn shown(&self, key: &Key, props: &Map<String, Value>, stored: Setting, live: bool) -> Value;
}

/// The Help book as JSON text from the QML engine ([`help_book_json`] of the shim, or a fake):
/// the QML folder to read, the book's JSON, or `{"error": text}`.
pub(crate) type BookLoader = Arc<dyn Fn(&str) -> String + Send + Sync>;

/// What the calls read from the program.
pub(crate) struct Parts {
    pub config: Arc<Config>,
    /// Gives the Options window's view; none (before the window is up) answers `not_ready`.
    pub look: Arc<dyn Fn() -> Option<Arc<dyn OptionsLook>> + Send + Sync>,
    pub qml_dir: PathBuf,
    pub load_book: BookLoader,
    book: Mutex<Option<Arc<Book>>>,
}

impl Parts {
    pub(crate) fn new(
        config: Arc<Config>,
        look: Arc<dyn Fn() -> Option<Arc<dyn OptionsLook>> + Send + Sync>,
        qml_dir: PathBuf,
        load_book: BookLoader,
    ) -> Self {
        Self {
            config,
            look,
            qml_dir,
            load_book,
            book: Mutex::new(None),
        }
    }

    /// The program's: the installed Options backend, the shim's Help dump.
    pub(crate) fn program(config: Arc<Config>, qml_dir: PathBuf, test_mode: bool) -> Self {
        let owner = Arc::clone(&config);
        Self::new(
            config,
            Arc::new(move || {
                options::backend().map(|backend| {
                    Arc::new(RealLook {
                        parts: ctl_calls::Parts::new(
                            Arc::clone(&owner) as Arc<dyn ConfigOwner>,
                            None,
                            None,
                            0,
                            test_mode,
                        ),
                        backend,
                    }) as Arc<dyn OptionsLook>
                })
            }),
            qml_dir,
            Arc::new(|dir: &str| gremlin_ui_shim::window_tools_ffi::help_book_json(dir)),
        )
    }
}

/// The Options window's backend over the settings (the `options.list` rules).
struct RealLook {
    parts: ctl_calls::Parts,
    backend: Arc<dyn options::OptionsBackend>,
}

impl OptionsLook for RealLook {
    fn place(&self, key: &Key) -> Option<Place> {
        ctl_calls::option_keys(&self.parts, &*self.backend)
            .into_iter()
            .find(|(k, _)| k == key)
            .map(|(k, (section, group))| Place {
                title: self.backend.full_title(&k),
                section,
                group,
            })
    }

    fn shown(&self, key: &Key, props: &Map<String, Value>, stored: Setting, live: bool) -> Value {
        if live && (key.0.as_str(), key.1.as_str(), key.2.as_str()) == START_WITH_WINDOWS {
            return ctl_calls::live_value(&*self.backend, key);
        }
        ctl_calls::shown_value(live.then_some(&*self.backend), key, props, stored)
    }
}

// --- registration ------------------------------------------------------------------------------

/// Registers the calls (the program's start calls this next to batch 1's, before the pipe
/// opens).
pub(crate) fn register(api: &ControlApi, parts: Parts) {
    let parts = Arc::new(parts);
    let add = |name: &str,
               spec: CallSpec,
               work: fn(&Parts, &Map<String, Value>) -> Result<Value, CallError>| {
        let parts = Arc::clone(&parts);
        let handler: Handler = Arc::new(move |args| work(&parts, args));
        api.register(name, spec, handler);
    };
    add(
        "options.changed",
        CallSpec::new(
            "The settings whose value differs from the default {section?, include_hidden?}: key, value, default, exposed.",
        )
        .main_thread()
        .reads()
        .arg(
            "section",
            Arg::new(ArgType::Str)
                .help("Only this Options section (its title) or settings section."),
        )
        .arg(
            "include_hidden",
            Arg::new(ArgType::Bool).help("Also the settings Options does not show."),
        ),
        options_changed,
    );
    add(
        "help.get",
        CallSpec::new("One Help topic {topic, html?}: its text, or its HTML with html: true.")
            .main_thread()
            .reads()
            .arg(
                "topic",
                Arg::new(ArgType::Str)
                    .required()
                    .help("A topic id (help.search lists them) or its exact title."),
            )
            .arg(
                "html",
                Arg::new(ArgType::Bool).help("Answer the HTML body, not the plain text."),
            ),
        help_get,
    );
    add(
        "help.search",
        CallSpec::new(
            "Searches the Help book {text, chapter?, limit?}: topics holding every typed word.",
        )
        .main_thread()
        .reads()
        .arg(
            "text",
            Arg::new(ArgType::Str)
                .required()
                .help("The words to find, as typed in the Help window's search."),
        )
        .arg(
            "chapter",
            Arg::new(ArgType::Str).help("Only this chapter (its id or title)."),
        )
        .arg(
            "limit",
            Arg::new(ArgType::Int)
                .min(1.0)
                .max(200.0)
                .help("How many topics (20 if not given)."),
        ),
        help_search,
    );
}

fn bad_args(text: impl Into<String>) -> CallError {
    CallError::new(text, Code::BadArgs)
}

fn str_arg<'a>(args: &'a Map<String, Value>, name: &str) -> &'a str {
    args.get(name).and_then(Value::as_str).unwrap_or_default()
}

fn flag(args: &Map<String, Value>, name: &str) -> bool {
    args.get(name).and_then(Value::as_bool).unwrap_or(false)
}

// --- options.changed ---------------------------------------------------------------------------

fn key_text(key: &Key) -> String {
    format!("{}/{}/{}", key.0, key.1, key.2)
}

/// The changed settings from the stored entries: `(rows, how many settings were compared)`.
fn changed_rows(
    entries: Vec<(Key, Entry)>,
    look: &dyn OptionsLook,
    section: &str,
    include_hidden: bool,
) -> (Vec<Value>, usize) {
    let wanted = section.trim().to_lowercase();
    let mut rows = Vec::new();
    let mut total = 0;
    for (key, entry) in entries {
        let Some(default) = entry.default.clone() else {
            continue;
        };
        if (key.0.as_str(), key.1.as_str(), key.2.as_str()) == SWITCH_KEY
            || (!entry.expose && !include_hidden)
        {
            continue;
        }
        let place = look.place(&key);
        let (title, shown_section, group) = match &place {
            Some(p) => (p.title.clone(), p.section.clone(), p.group.clone()),
            None => (key_text(&key), key.0.clone(), key.1.clone()),
        };
        if !wanted.is_empty()
            && shown_section.to_lowercase() != wanted
            && key.0.to_lowercase() != wanted
        {
            continue;
        }
        total += 1;
        if entry.value == default {
            continue;
        }
        let props = &entry.properties;
        rows.push(json!({
            "key": key_text(&key),
            "title": title,
            "section": shown_section,
            "group": group,
            "type": entry.data_type.name(),
            "value": look.shown(&key, props, entry.value.clone(), true),
            "default": look.shown(&key, props, default, false),
            "exposed": entry.expose,
        }));
    }
    (rows, total)
}

fn options_changed(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let look = (p.look)().ok_or_else(|| {
        CallError::new(
            "The program's window isn't ready yet. Wait a moment, then try again.",
            Code::NotReady,
        )
    })?;
    let (rows, total) = changed_rows(
        p.config.snapshot(),
        &*look,
        str_arg(args, "section"),
        flag(args, "include_hidden"),
    );
    Ok(json!({"changed": rows, "count": rows.len(), "total": total}))
}

// --- the Help book -----------------------------------------------------------------------------

/// One Help topic.
struct Topic {
    id: String,
    title: String,
    section: String,
    chapter: String,
    chapter_id: String,
    html: String,
    /// The visible text of the body (tags removed, entities decoded).
    plain: String,
    related: Vec<String>,
}

/// The Help book: the topics in reading order.
struct Book {
    topics: Vec<Topic>,
}

impl Book {
    /// The book from the dump's JSON; the reason when it is not one.
    fn parse(text: &str) -> Result<Self, String> {
        let json: Value = serde_json::from_str(text).map_err(|e| format!("not JSON: {e}"))?;
        if let Some(error) = json.get("error").and_then(Value::as_str) {
            return Err(error.to_owned());
        }
        let topics = json["topics"].as_array().ok_or("no topics")?;
        let plain = json["plain"].as_array().ok_or("no text")?;
        if topics.len() != plain.len() {
            return Err("the topics and their text do not match".to_owned());
        }
        let field = |t: &Value, name: &str| t[name].as_str().unwrap_or_default().to_owned();
        let topics = topics
            .iter()
            .zip(plain)
            .map(|(t, plain)| Topic {
                id: field(t, "id"),
                title: field(t, "title"),
                section: field(t, "section"),
                chapter: field(t, "chapter"),
                chapter_id: field(t, "chapterId"),
                html: field(t, "body"),
                plain: plain.as_str().unwrap_or_default().to_owned(),
                related: t["related"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|r| r.as_str().map(str::to_owned))
                            .collect()
                    })
                    .unwrap_or_default(),
            })
            .collect();
        Ok(Self { topics })
    }

    fn find(&self, text: &str) -> Option<&Topic> {
        let text = text.trim();
        self.topics
            .iter()
            .find(|t| t.id == text)
            .or_else(|| {
                self.topics
                    .iter()
                    .find(|t| t.title.eq_ignore_ascii_case(text))
            })
            .or_else(|| {
                let lower = text.to_lowercase();
                self.topics.iter().find(|t| t.title.to_lowercase() == lower)
            })
    }
}

/// The book, loaded once (a failed load is tried again by the next call).
fn book(p: &Parts) -> Result<Arc<Book>, CallError> {
    let mut held = p.book.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(book) = held.as_ref() {
        return Ok(Arc::clone(book));
    }
    let dump = (p.load_book)(&p.qml_dir.to_string_lossy());
    let book = Book::parse(&dump).map_err(|why| {
        CallError::new(format!("The Help book did not load: {why}"), Code::Failed)
    })?;
    let book = Arc::new(book);
    *held = Some(Arc::clone(&book));
    Ok(book)
}

fn help_get(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let book = book(p)?;
    let wanted = str_arg(args, "topic");
    if wanted.trim().is_empty() {
        return Err(bad_args("Name a Help topic (help.search finds its id)."));
    }
    let topic = book.find(wanted).ok_or_else(|| {
        CallError::new(
            format!("There's no Help topic '{wanted}'. Run help.search to find one."),
            Code::NotFound,
        )
    })?;
    let related: Vec<Value> = topic
        .related
        .iter()
        .filter_map(|id| book.topics.iter().find(|t| &t.id == id))
        .map(|t| json!({"id": t.id, "title": t.title}))
        .collect();
    let html = flag(args, "html");
    Ok(json!({
        "id": topic.id,
        "title": topic.title,
        "chapter": topic.chapter,
        "chapter_id": topic.chapter_id,
        "section": topic.section,
        "format": if html { "html" } else { "text" },
        "body": if html { &topic.html } else { &topic.plain },
        "related": related,
    }))
}

// --- help.search -------------------------------------------------------------------------------

/// The typed words: lower case, split on white space (`help_search.js` `words`).
fn words(text: &str) -> Vec<Vec<char>> {
    text.trim()
        .to_lowercase()
        .split_whitespace()
        .map(|w| w.chars().collect())
        .collect()
}

/// Lower case keeping one character per character, so positions match (`_lower`).
fn lower(text: &str) -> Vec<char> {
    text.chars()
        .map(|c| {
            let mut l = c.to_lowercase();
            match (l.next(), l.next()) {
                (Some(one), None) => one,
                _ => c,
            }
        })
        .collect()
}

/// Where each word is in the text, in order, never overlapping (`matchesIn`: at a start the
/// longer one wins).
fn matches_in(text: &[char], words: &[Vec<char>]) -> Vec<(usize, usize)> {
    let mut found: Vec<(usize, usize)> = Vec::new();
    for word in words {
        if word.is_empty() || word.len() > text.len() {
            continue;
        }
        let mut from = 0;
        while from + word.len() <= text.len() {
            if text[from..from + word.len()] == word[..] {
                found.push((from, from + word.len()));
                from += word.len();
            } else {
                from += 1;
            }
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    let mut kept = Vec::new();
    let mut reach = 0;
    for (start, end) in found {
        if kept.is_empty() || start >= reach {
            kept.push((start, end));
            reach = end;
        }
    }
    kept
}

/// The topic's number of matches when every word occurs in the title or the text, else 0
/// (`countIn`), and the first match in the text for the snippet.
fn count_in(topic: &Topic, words: &[Vec<char>]) -> (usize, Option<usize>) {
    let title = lower(&topic.title);
    let body = lower(&topic.plain);
    let both: Vec<char> = title
        .iter()
        .chain([' '].iter())
        .chain(body.iter())
        .copied()
        .collect();
    let has = |word: &[char]| both.windows(word.len()).any(|w| w == &word[..]);
    if words.is_empty() || !words.iter().all(|w| !w.is_empty() && has(w)) {
        return (0, None);
    }
    let in_body = matches_in(&body, words);
    let count = matches_in(&title, words).len() + in_body.len();
    (count, in_body.first().map(|m| m.0))
}

/// About [`SNIPPET`] characters of the text around `at`, cut at word edges, with … where cut.
fn snippet(plain: &str, at: Option<usize>) -> String {
    let chars: Vec<char> = plain.chars().collect();
    let start = at.map_or(0, |a| a.saturating_sub(SNIPPET / 4));
    let mut start = start.min(chars.len());
    // Begin at a word edge.
    if start > 0 {
        while start < chars.len() && !chars[start - 1].is_whitespace() {
            start += 1;
        }
    }
    let end = (start + SNIPPET).min(chars.len());
    let text: String = chars[start..end].iter().collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    format!(
        "{}{text}{}",
        if start > 0 { "… " } else { "" },
        if end < chars.len() { " …" } else { "" }
    )
}

fn help_search(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let typed = words(str_arg(args, "text"));
    if typed.is_empty() {
        return Err(bad_args("Give the words to search for in text."));
    }
    let book = book(p)?;
    let chapter = str_arg(args, "chapter").trim().to_lowercase();
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .map_or(SEARCH_LIMIT, |n| usize::try_from(n).unwrap_or(usize::MAX));
    let mut hits = Vec::new();
    for topic in &book.topics {
        if !chapter.is_empty()
            && topic.chapter_id.to_lowercase() != chapter
            && topic.chapter.to_lowercase() != chapter
        {
            continue;
        }
        let (count, at) = count_in(topic, &typed);
        if count > 0 {
            hits.push(json!({
                "id": topic.id,
                "title": topic.title,
                "chapter": topic.chapter,
                "section": topic.section,
                "count": count,
                "snippet": snippet(&topic.plain, at),
            }));
        }
    }
    let total = hits.len();
    hits.truncate(limit);
    Ok(json!({"topics": hits, "count": hits.len(), "total": total}))
}

#[cfg(test)]
mod tests;
