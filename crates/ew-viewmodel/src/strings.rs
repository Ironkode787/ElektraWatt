// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The texts of the shell, by key, in the UI language.
//!
//! Every user-facing text of `ew-viewmodel` and `ew-ui` is a message of the en-GB Fluent files `texts/en-GB/*.ftl`,
//! one per area; no other literal reaches a screen, a menu, a banner or a transcript. The window shows the texts of
//! `ew-api` and `ew-commands` too ([`sources`]). The code names a key with [`key!`](crate::key), checked at compile time
//! against [`KEYS`] (the key list `build.rs` writes from those files) and the keys of the session's and the commands'
//! files, or, for a key built at run time, with [`Key::run_time`]. A text may take the arguments `{ $p0 }`, `{ $p1 }`,
//! … that [`format()`] fills in, always as strings; [`text`] shows them as `{0}`, `{1}`, ….
//!
//! The UI language is process-wide ([`set_locale`]): `en` (en-GB, the source and the fallback of every other message)
//! and the pseudo-locale `en-XA` of the tests, generated at load from en-GB and never shipped as a file.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{OnceLock, PoisonError, RwLock};

use ew_l10n::render::{Language, OnError, Value};

/// The key list and the list of text files that `build.rs` writes from the shell's text folder.
mod keys {
    include!(concat!(env!("OUT_DIR"), "/keys.rs"));
    include!(concat!(env!("OUT_DIR"), "/sources.rs"));
}

pub use keys::KEYS;

/// The Fluent sources of the window's texts in `language` (`en-GB`, `nl-NL`): the shell's own files, then those of
/// the session and the commands, whose texts it shows too (`ew_api::text_sources`).
pub fn sources(language: &str) -> impl Iterator<Item = &'static str> + '_ {
    keys::SOURCES
        .iter()
        .copied()
        .chain(ew_api::text_sources())
        .filter(move |(l, _)| *l == language)
        .map(|(_, source)| source)
}

/// A text key: a key of the window's texts ([`KEYS`] and the keys of the session's and the commands' files) that
/// [`text`], [`format()`] and [`format_count`] look up.
///
/// A key written in the code is [`key!`](crate::key)`("…")`, checked at compile time: a misspelt key fails the build.
/// A key built at run time (a family such as `action-<id>` or `tool-<name>`) goes through [`Key::run_time`], the one
/// door that skips the check; its miss shows `?`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Key<'a>(&'a str);

impl<'a> Key<'a> {
    /// A key built at run time, unchecked: a key without a text shows `?`.
    pub const fn run_time(key: &'a str) -> Self {
        Self(key)
    }

    /// The key as text.
    pub const fn as_str(self) -> &'a str {
        self.0
    }
}

/// A count text key: a key of [`KEYS`] whose text selects on its count `{ $p0 }` (`[one]` and `*[other]`), the only
/// key [`format_count`] takes. It is made by [`count_key!`](crate::count_key), which checks the key at compile time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CountKey(&'static str);

impl CountKey {
    /// The constructor behind [`count_key!`](crate::count_key); call the macro instead, which checks the key.
    #[doc(hidden)]
    pub const fn checked_by_macro(key: &'static str) -> Self {
        Self(key)
    }

    /// The key as text.
    pub const fn as_str(self) -> &'static str {
        self.0
    }
}

/// Whether `key` is a key of [`KEYS`], or of the session's and the commands' files that the window shows too
/// (`ew_api::has_text`): the compile-time check of [`key!`](crate::key). It is a binary search of the sorted list,
/// because the compiler runs it once for every key the code names.
pub const fn has_key(key: &str) -> bool {
    let wanted = key.as_bytes();
    let (mut low, mut high) = (0, KEYS.len());
    while low < high {
        let mid = low + (high - low) / 2;
        let candidate = KEYS[mid].as_bytes();
        let mut i = 0;
        while i < candidate.len() && i < wanted.len() && candidate[i] == wanted[i] {
            i += 1;
        }
        if i == candidate.len() && i == wanted.len() {
            return true;
        }
        // `candidate` sorts first when it is a prefix of `wanted` or its first differing byte is the smaller one.
        if i == candidate.len() || (i < wanted.len() && candidate[i] < wanted[i]) {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    ew_api::has_text(key)
}

/// The text key `$k`, a string literal, checked at compile time against [`KEYS`](crate::strings::KEYS) and the keys of
/// the session's and the commands' files ([`has_key`](crate::strings::has_key)).
///
/// ```
/// use ew_viewmodel::{key, strings};
/// assert_eq!(strings::text(key!("menu-file")), "File");
/// ```
///
/// A key without a text fails the build:
///
/// ```compile_fail
/// let _ = ew_viewmodel::key!("menu-flie");
/// ```
#[macro_export]
macro_rules! key {
    ($k:literal) => {
        const {
            assert!(
                $crate::strings::has_key($k),
                concat!("unknown text key: ", $k)
            );
            $crate::strings::Key::run_time($k)
        }
    };
}

/// The count text key `$k`, a string literal, for [`format_count`](crate::strings::format_count): checked at compile
/// time. Its text selects its words for one and for any other count on `{ $p0 }`.
///
/// ```
/// use ew_viewmodel::{count_key, strings};
/// assert_eq!(strings::format_count(count_key!("toast-recovered"), 2), "Recovered 2 changes. Save to keep them.");
/// ```
///
/// A key without a text fails the build:
///
/// ```compile_fail
/// let _ = ew_viewmodel::count_key!("menu-flie");
/// ```
///
/// and [`format_count`](crate::strings::format_count) takes no other key:
///
/// ```compile_fail
/// use ew_viewmodel::{key, strings};
/// let _ = strings::format_count(key!("toast-recovered"), 2);
/// ```
#[macro_export]
macro_rules! count_key {
    ($k:literal) => {
        const {
            assert!(
                $crate::strings::has_key($k),
                concat!("unknown text key: ", $k)
            );
            $crate::strings::CountKey::checked_by_macro($k)
        }
    };
}

/// The tag of the pseudo-locale of the tests.
pub const PSEUDO: &str = "en-XA";

/// The arguments a text may take: `{ $p0 }` to `{ $p9 }`.
const ARGS: [&str; 10] = ["p0", "p1", "p2", "p3", "p4", "p5", "p6", "p7", "p8", "p9"];

/// A loaded UI language: its tag, its language of `ew_l10n::render` (none for the pseudo-locale, whose texts are
/// generated) and every message formatted once, the arguments shown as `{0}`, `{1}`, … (bounded: keys × loaded
/// languages).
struct Locale {
    tag: String,
    language: Option<Language>,
    texts: BTreeMap<Box<str>, &'static str>,
    /// The texts that mark where a word may break with a soft hyphen ([`SOFT_HYPHEN`]), as written; `texts` holds them
    /// without it.
    breaks: BTreeMap<Box<str>, &'static str>,
}

/// The soft hyphen (U+00AD): in a text, where a long word may break across two lines, which only the left rail's
/// names do ([`text_with_breaks`]); every other text is served without it.
pub const SOFT_HYPHEN: char = '\u{ad}';

/// The window's `DECIMAL`: a number in the open project's mark ([`set_project_mark`]), with no project open in the
/// mark of the language `tag`.
fn window_decimal(tag: &str, text: &str) -> String {
    match *PROJECT_MARK.read().unwrap_or_else(PoisonError::into_inner) {
        Some(true) => ew_l10n::render::decimal_with_comma(text),
        Some(false) => text.to_owned(),
        None => ew_l10n::render::decimal(tag, text),
    }
}

impl Locale {
    /// The language `tag` from the Fluent sources `sources` of the shipped language `shipped` (`nl-NL` for `nl`: a
    /// name written in several languages reads in it), formatted for the keys of `en_gb` (its own keys when it is
    /// en-GB). A resource that does not parse is a defect the tests catch (`every_shipped_resource_parses`); the
    /// entries that parse are still served, and a duplicate entry keeps the first (the tests reject duplicates). A
    /// pattern that resolves with an error keeps the text Fluent writes.
    fn from_sources<'s>(
        tag: &str,
        shipped: &str,
        sources: impl IntoIterator<Item = &'s str>,
        en_gb: Option<&Language>,
    ) -> Locale {
        // `IN_SENTENCE($p0)` puts a label mid-sentence ([`in_sentence`]), for a language whose
        // sentence lowers a name ("Voorbeeld: apparaat plaatsen") where en-GB keeps it; `DECIMAL($p0)` writes a
        // measured value with the mark the window writes it in ([`window_decimal`]).
        let language = Language::new(
            shipped,
            sources,
            &[
                ("IN_SENTENCE", |_, label| in_sentence(label)),
                ("DECIMAL", window_decimal),
            ],
            false,
        );
        let shown: Vec<String> = (0..ARGS.len()).map(|i| format!("{{{i}}}")).collect();
        let args = arguments(&shown);
        let mut texts = BTreeMap::new();
        let mut breaks = BTreeMap::new();
        // The keys of en-GB only: no code names another.
        for key in en_gb.unwrap_or(&language).keys() {
            let Some(text) = language.format(key, None, &args, OnError::Keep) else {
                continue;
            };
            if text.contains(SOFT_HYPHEN) {
                let plain = text.replace(SOFT_HYPHEN, "");
                breaks.insert(Box::from(key), &*Box::leak(text.into_boxed_str()));
                texts.insert(Box::from(key), &*Box::leak(plain.into_boxed_str()));
            } else {
                texts.insert(Box::from(key), &*Box::leak(text.into_boxed_str()));
            }
        }
        Locale {
            tag: tag.to_owned(),
            language: Some(language),
            texts,
            breaks,
        }
    }

    /// The pseudo-locale en-XA from `base`: every text's letters accented, padded by 35 % of its length (rounded
    /// up) and bracketed with `⟦ ⟧`; the arguments `{0}`, `{1}`, … stay as they are (`ew_l10n::render::pseudo`).
    fn pseudo(base: &Locale) -> Locale {
        let texts = base
            .texts
            .iter()
            .map(|(k, t)| {
                let t: &'static str = Box::leak(ew_l10n::render::pseudo(t).into_boxed_str());
                (k.clone(), t)
            })
            .collect();
        Locale {
            tag: PSEUDO.to_owned(),
            language: None,
            texts,
            breaks: BTreeMap::new(),
        }
    }

    /// The text of `key` with `args`, or `None` for a key this language has no message for.
    fn format(&self, key: &str, args: &[&str]) -> Option<String> {
        self.format_with(key, args, 0)
    }

    /// [`Locale::format`] with the first `numbers` arguments numbers, so that a selector on one chooses the words of its
    /// plural category or of its exact value; the pseudo-locale shows its template.
    fn format_with(&self, key: &str, args: &[&str], numbers: usize) -> Option<String> {
        let template = *self.texts.get(key)?;
        let Some(language) = &self.language else {
            // The pseudo-locale: its texts are templates with `{0}`, `{1}`, ….
            let mut out = template.to_owned();
            for (i, arg) in args.iter().enumerate() {
                out = out.replace(&format!("{{{i}}}"), arg);
            }
            return Some(out);
        };
        let given: Vec<String> = (0..ARGS.len())
            .map(|i| {
                args.get(i)
                    .map_or_else(|| format!("{{{i}}}"), |a| (*a).to_owned())
            })
            .collect();
        let mut values = arguments(&given);
        for (i, (_, value)) in values.iter_mut().enumerate().take(numbers) {
            *value = Value::Number(&given[i]);
        }
        language
            .format(key, None, &values, OnError::Keep)
            .map(|t| t.replace(SOFT_HYPHEN, ""))
    }
}

/// The arguments `{ $p0 }` … `{ $p9 }` with the values `values`, in order.
fn arguments(values: &[String]) -> Vec<(&'static str, Value<'_>)> {
    ARGS.iter()
        .zip(values)
        .map(|(name, value)| (*name, Value::Text(value)))
        .collect()
}

/// en-GB, loaded once.
fn en_gb() -> &'static Locale {
    static EN: OnceLock<Locale> = OnceLock::new();
    EN.get_or_init(|| Locale::from_sources("en-GB", "en-GB", sources("en-GB"), None))
}

/// nl-NL, loaded once on its first use; its tag is the settings value `nl`.
fn nl_nl() -> &'static Locale {
    static NL: OnceLock<Locale> = OnceLock::new();
    NL.get_or_init(|| Locale::from_sources("nl", "nl-NL", sources("nl-NL"), en_gb().language.as_ref()))
}

/// The languages loaded besides en-GB: the pseudo-locale once selected, and the test languages of a debug build.
static LOADED: RwLock<Vec<&'static Locale>> = RwLock::new(Vec::new());

/// The UI language now; `None` is en-GB.
static CURRENT: RwLock<Option<&'static Locale>> = RwLock::new(None);

/// Whether the open project writes a decimal comma, which the measures of a sentence take ([`render_with`] and
/// [`window_decimal`], doc 16 §12); `None` while no project is open, when they take the window's.
static PROJECT_MARK: RwLock<Option<bool>> = RwLock::new(None);

/// Counted up by every [`set_locale`] that selects a language: a cache of translated text keeps it beside what else
/// it was built for, so a language change rebuilds it.
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// The language generation: it changes whenever [`set_locale`] selects a language.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

/// The UI language now.
fn current() -> &'static Locale {
    CURRENT
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .unwrap_or_else(en_gb)
}

/// The loaded language `tag`, if any.
fn loaded(tag: &str) -> Option<&'static Locale> {
    LOADED
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .copied()
        .find(|l| l.tag == tag)
}

/// Makes `tag` the UI language of the process: `en` (en-GB), `nl` (nl-NL), `en-XA` (the pseudo-locale, generated on
/// its first selection) or a language a test registered. Returns whether `tag` is one; another tag changes nothing.
pub fn set_locale(tag: &str) -> bool {
    let locale = match tag {
        "en" | "en-GB" => None,
        "nl" | "nl-NL" => Some(nl_nl()),
        PSEUDO => Some(loaded(PSEUDO).unwrap_or_else(|| {
            let pseudo: &'static Locale = Box::leak(Box::new(Locale::pseudo(en_gb())));
            LOADED
                .write()
                .unwrap_or_else(PoisonError::into_inner)
                .push(pseudo);
            pseudo
        })),
        other => match loaded(other) {
            Some(l) => Some(l),
            None => return false,
        },
    };
    *CURRENT.write().unwrap_or_else(PoisonError::into_inner) = locale;
    GENERATION.fetch_add(1, Ordering::Relaxed);
    true
}

/// The tag of the UI language now: `en`, `nl`, `en-XA` or a test language's tag.
pub fn locale() -> &'static str {
    match *CURRENT.read().unwrap_or_else(PoisonError::into_inner) {
        Some(l) => &l.tag,
        None => "en",
    }
}

/// A line a state keeps for a person to read while it is on show (a dialog's refusal, the note after an action, an
/// import's summary): **the one form of such a line**, so that none reads in a language the window left. A text by key
/// is worded each time it is shown; the words of a failed action ([`crate::shell::Outcome::Failed`], worded when it
/// was made) are shown only in the language they were made in, and a switch of the language drops them, as it drops a
/// toast.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Kept {
    /// A text by key, worded when shown.
    Text(ew_api::Text),
    /// Words made in the language `locale` ([`locale`]).
    Said {
        /// The words.
        words: String,
        /// The tag of the language they were made in.
        locale: &'static str,
    },
}

impl Kept {
    /// The words of a failed action, made in the window's language now.
    pub fn said(words: impl Into<String>) -> Kept {
        Kept::Said {
            words: words.into(),
            locale: locale(),
        }
    }

    /// The line in the window's language now; `None` for words made in another language.
    pub fn words(&self) -> Option<String> {
        match self {
            Kept::Text(t) => Some(crate::shell::text_words(t)),
            Kept::Said { words, locale: made } => (*made == locale()).then(|| words.clone()),
        }
    }

    /// The line of the outcome of an action: its refusal's text, its failure's words; `None` for an action that ran.
    pub fn of(out: &crate::shell::Outcome) -> Option<Kept> {
        match out {
            crate::shell::Outcome::Refused { reason } => Some(Kept::Text(reason.clone())),
            crate::shell::Outcome::Failed { message } => Some(Kept::said(message.clone())),
            crate::shell::Outcome::Done => None,
        }
    }
}

impl From<ew_api::Text> for Kept {
    fn from(text: ew_api::Text) -> Kept {
        Kept::Text(text)
    }
}

/// Words made now ([`Kept::said`]).
impl From<String> for Kept {
    fn from(words: String) -> Kept {
        Kept::said(words)
    }
}

/// The languages View ▸ Language offers, as (settings value, the language's own name): the shipped ones
/// ([`crate::settings::LANGUAGES`]), then the test languages of a debug build under another tag. The pseudo-locale is never
/// offered.
pub fn languages() -> Vec<(&'static str, &'static str)> {
    let name = |l: &'static Locale| l.texts.get("language-name").copied().unwrap_or("?");
    let shipped = crate::settings::LANGUAGES;
    let mut out: Vec<(&'static str, &'static str)> = shipped
        .iter()
        .map(|tag| (*tag, name(if *tag == "nl" { nl_nl() } else { en_gb() })))
        .collect();
    out.extend(
        LOADED
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|l| l.tag != PSEUDO && !shipped.contains(&l.tag.as_str()))
            .map(|l| (l.tag.as_str(), name(l))),
    );
    out
}

/// The decimal number `number` (`268.4`, written with a point) with the UI language's decimal separator (W51
/// finding L: `268,4` in Dutch).
pub fn decimal(number: &str) -> String {
    number.replace('.', text(key!("number-decimal-point")))
}

/// Whether the UI language writes a decimal comma ([`decimal`]'s separator): a length goes through
/// [`LengthOf::comma`], never here.
fn writes_decimal_comma() -> bool {
    text(key!("number-decimal-point")) == ","
}

/// Whose a length is, and so which decimal mark it takes (doc 16 §12): the one rule of every length the window
/// shows. A length of the project takes the project's mark, a length of a symbol or a part (no project owns it) the
/// window's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LengthOf {
    /// A length of the open project (a page, its grid, a cabinet, a tube, a text style): the project's mark, `true`
    /// for a comma ([`ew_api::Session::decimal_comma`], a panel's `decimal_comma`).
    Project(bool),
    /// A length of a symbol or a part, which no project owns: the window's mark ([`writes_decimal_comma`]).
    Library,
}

impl LengthOf {
    /// A length of the project `session`; with no project open, the window's mark.
    pub fn project(session: Option<&ew_api::Session>) -> LengthOf {
        session.map_or(LengthOf::Library, |s| LengthOf::Project(s.decimal_comma()))
    }

    /// A length of the open project where a sentence has no session at hand ([`set_project_mark`]); with no project
    /// open, the window's mark.
    pub fn open_project() -> LengthOf {
        let comma = *PROJECT_MARK.read().unwrap_or_else(PoisonError::into_inner);
        comma.map_or(LengthOf::Library, LengthOf::Project)
    }

    /// Whether the length writes a decimal comma.
    pub fn comma(self) -> bool {
        match self {
            LengthOf::Project(comma) => comma,
            LengthOf::Library => writes_decimal_comma(),
        }
    }
}

/// A length `nm` in millimetres, the shortest decimal, in `of`'s mark (`7.5`, `7,5`): [`ew_api::output::mm_words`].
pub fn mm(nm: i128, of: LengthOf) -> String {
    ew_api::output::mm_words(nm, of.comma())
}

/// A number of millimetres written with a point (`2.5`, `4.30`) in `of`'s mark: a length the window rounds itself.
pub fn mm_number(number: &str, of: LengthOf) -> String {
    if of.comma() {
        number.replace('.', ",")
    } else {
        number.to_owned()
    }
}

/// A text with measured values in it (`5G1.5`, `17.5 mm`, written with a point) with each decimal point between two
/// digits written as the UI language writes it (`5G1,5` in Dutch): a part's data and width in the part dialog, a
/// length of a part ([`LengthOf::Library`]).
pub fn measured(text: &str) -> String {
    if LengthOf::Library.comma() {
        ew_l10n::render::decimal_with_comma(text)
    } else {
        text.to_owned()
    }
}

/// The language tag of the UI language now, `nl-NL` for Dutch, else `en-GB`: the language of the check rules'
/// messages (`ew-checks` falls back to en-GB per message) and of a field's value typed in the window.
pub fn rule_language() -> &'static str {
    match locale() {
        "nl" => "nl-NL",
        _ => "en-GB",
    }
}

/// Test hook (a debug build's): loads the Fluent source `source` as the UI language `tag`, which
/// View ▸ Language then offers and [`set_locale`] selects; a message it lacks falls back to en-GB. A tag loaded
/// before is replaced for later selections.
#[cfg(debug_assertions)]
pub fn register_locale_for_tests(tag: &str, source: &str) {
    let locale: &'static Locale = Box::leak(Box::new(Locale::from_sources(
        tag,
        tag,
        [source],
        en_gb().language.as_ref(),
    )));
    let mut all = LOADED.write().unwrap_or_else(PoisonError::into_inner);
    all.retain(|l| l.tag != tag);
    all.push(locale);
}

/// The parse errors of the en-GB Fluent sources (empty when they parse): for the tests.
#[doc(hidden)]
pub fn en_gb_errors() -> Vec<String> {
    sources("en-GB").flat_map(ew_l10n::render::parse_errors).collect()
}

/// The text of `key` in the source language, en-GB, whatever the UI language is (the guide's headings are English).
pub fn source_text(key: &str) -> Option<&'static str> {
    en_gb().texts.get(key).copied()
}

/// The rest of every source-language key that starts with `prefix`, in key order (`function-category-` gives the
/// function categories that have words).
pub fn source_keys(prefix: &str) -> Vec<&'static str> {
    en_gb()
        .texts
        .range::<str, _>((std::ops::Bound::Included(prefix), std::ops::Bound::Unbounded))
        .map(|(k, _)| &**k)
        .take_while(|k| k.starts_with(prefix))
        .map(|k| &k[prefix.len()..])
        .collect()
}

/// The text of `key` in the UI language (en-GB where it has none), or `None` for a key that has none.
pub fn lookup(key: &str) -> Option<&'static str> {
    current()
        .texts
        .get(key)
        .or_else(|| en_gb().texts.get(key))
        .copied()
}

/// The languages the program ships, by their tags (`en-GB` first), each loaded: the one place that says which they are.
fn shipped() -> [(&'static str, &'static Locale); 2] {
    [("en-GB", en_gb()), ("nl-NL", nl_nl())]
}

/// The tags of the languages the program ships, `en-GB` first.
pub fn shipped_tags() -> [&'static str; 2] {
    shipped().map(|(tag, _)| tag)
}

/// The text of `key` in each shipped language that has it, by its tag (`en-GB` first): a text the program writes into
/// the project for its pages to print in the project's language (a list's title, doc 09 §3.8).
pub fn shipped_texts(key: &str) -> Vec<(&'static str, &'static str)> {
    shipped()
        .into_iter()
        .filter_map(|(tag, l)| Some((tag, *l.texts.get(key)?)))
        .collect()
}

/// `text` rendered in each shipped language that has words for it (`en-GB` first): a column heading pasted from a
/// copy made in another language.
pub fn shipped_renders(text: &ew_api::Text) -> Vec<String> {
    [en_gb(), nl_nl()]
        .into_iter()
        .filter_map(|l| l.language.as_ref()?.text_with(text, OnError::Miss, &|_| None))
        .collect()
}

/// `text` rendered in every shipped language that has words for it, with the language's tag.
fn shipped_rendered(text: &ew_api::Text) -> Vec<(&'static str, String)> {
    shipped()
        .into_iter()
        .filter_map(|(tag, locale)| {
            let rendered = locale
                .language
                .as_ref()?
                .text_with(text, OnError::Miss, &|_| None)?;
            Some((tag, rendered))
        })
        .collect()
}

/// Renders `text` in every shipped language (`en-GB`, `nl-NL`) as an `MlText` JSON object: the one way a text the program
/// stores in the project in several languages is made where the command is still written as JSON (a scheme's name);
/// `cargo xtask rules` refuses a language tag written out in the shell's source.
pub fn shipped_render_map(text: &ew_api::Text) -> serde_json::Value {
    serde_json::Value::Object(
        shipped_rendered(text)
            .into_iter()
            .map(|(tag, rendered)| (tag.to_owned(), serde_json::Value::String(rendered)))
            .collect(),
    )
}

/// `text` in every shipped language as the text type ([`shipped_render_map`] as a value, for a command written as a
/// struct).
pub fn shipped_mltext(text: &ew_api::Text) -> ew_api::symbols::MlText {
    shipped_mltext_of(shipped_rendered(text))
}

/// A text in the languages the program ships, from the (tag, text) pairs of the shipped files. A tag that is no
/// language tag leaves its language out; none is, a test parses every shipped tag.
pub fn shipped_mltext_of(pairs: impl IntoIterator<Item = (&'static str, String)>) -> ew_api::symbols::MlText {
    ew_api::symbols::MlText::from_langs(
        pairs
            .into_iter()
            .filter_map(|(tag, text)| Some((tag.parse::<ew_api::symbols::LangTag>().ok()?, text))),
    )
}

/// What an error of the session that words itself in a language it is given (`ew_api::import::Said`, a finding's
/// `Say`) says, kept as a text that a state holds and the window words when it draws it: the error worded in every
/// shipped language at once, read in the window's language, so a kept refusal follows a language switch.
pub fn said_text(words: impl Fn(&str) -> String) -> ew_api::Text {
    ew_api::Text::bare(ew_api::TextArg::Ml(shipped_mltext_of(
        shipped_tags().map(|tag| (tag, words(tag))),
    )))
}

/// The line kinds of a fluid line (T25), in schema order: the Line kind row shows each as its
/// `choice-<kind>` text.
pub const LINE_KINDS: &[&str] = &["working", "pilot", "exhaust", "drain", "flexible"];

/// The kind of a fluid line a word of [`LINE_KINDS`] names, with the word; `None` for any other word.
pub fn line_kind_named(word: &str) -> Option<(&'static str, ew_api::symbols::schema::LineKind)> {
    use ew_api::symbols::schema::LineKind;
    Some(match word {
        "working" => ("working", LineKind::Working),
        "pilot" => ("pilot", LineKind::Pilot),
        "exhaust" => ("exhaust", LineKind::Exhaust),
        "drain" => ("drain", LineKind::Drain),
        "flexible" => ("flexible", LineKind::Flexible),
        _ => return None,
    })
}

/// The words the humanised labels replace (`csa` → "cross-section").
const LABEL_WORDS: &[(&str, &str)] = &[
    ("csa", "cross-section"),
    ("seq", "sequence"),
    ("qty", "quantity"),
    ("id", "ID"),
    ("plc", "PLC"),
    ("ip", "IP"),
    ("cp", "connection point"),
];

/// The label of the field `path` of `kind` (list indices allowed) in the UI language, the one source of the property
/// grid's row labels, the collision dialog's field headings and the tools' texts that name a field: the
/// field's own `field-<kind>-<path>` text (`.` and `_` as `-`, a list item as `-item`; a row whose humanised name would
/// not read well, "Wire number", "Colour override"), else its last member's `field-word-<member>` text ("Number",
/// "Nummer"), else that member humanised (underscores to spaces, the word list applied, the first letter capitalised:
/// a key of an open set that no row shows). A list item carries its position (`Connection point 2`).
pub fn field_label(kind: &str, path: &str) -> String {
    if let Some(label) = field_words(kind, path) {
        return label;
    }
    let (generic, item) = label_path(path);
    let item = item.map(|n| format!(" {}", n + 1)).unwrap_or_default();
    let last = last_member(&generic);
    let words: Vec<String> = last
        .split('_')
        .filter(|w| !w.is_empty())
        .map(|w| {
            LABEL_WORDS
                .iter()
                .find(|(k, _)| *k == w)
                .map_or_else(|| w.to_owned(), |(_, v)| (*v).to_owned())
        })
        .collect();
    let text = words.join(" ");
    let mut out = String::with_capacity(text.len());
    let mut first = true;
    for c in text.chars() {
        if first {
            out.extend(c.to_uppercase());
            first = false;
        } else {
            out.push(c);
        }
    }
    out.push_str(&item);
    out
}

/// The text the field `path` of `kind` is named by ([`field_label`]'s first two tries), `None` for a field that has
/// none.
pub fn field_words(kind: &str, path: &str) -> Option<String> {
    let (generic, item) = label_path(path);
    // A list item carries its position (`Connection point 2`), so the items of a list differ.
    let item = item.map(|n| format!(" {}", n + 1)).unwrap_or_default();
    label_key(kind, &generic, !item.is_empty())
        .and_then(|k| lookup(&k))
        .map(|label| format!("{label}{item}"))
}

/// The label of a field of the catalogue ([`ew_api::output::RowLabel`]'s field form): the text its kind and path name. A
/// field without one (the check over every kind refuses it, so it is a bug) shows as every key without a text does, `?`
/// ([`text`]), never a name made of its path.
pub fn field_name(kind: &str, path: &str) -> String {
    field_words(kind, path).unwrap_or_else(|| {
        let (generic, item) = label_path(path);
        let own = label_keys(kind, &generic, item.is_some()).swap_remove(0);
        text(Key::run_time(&own)).to_owned()
    })
}

/// The generic form of a field path (list indices as `[]`) and the index of the list item it ends on, if it does.
fn label_path(path: &str) -> (String, Option<usize>) {
    let mut generic = String::with_capacity(path.len());
    let mut chars = path.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '[' && chars.peek().is_some_and(char::is_ascii_digit) {
            for d in chars.by_ref() {
                if d == ']' {
                    break;
                }
            }
            generic.push_str("[]");
        } else {
            generic.push(c);
        }
    }
    let item = path
        .strip_suffix(']')
        .and_then(|p| p.rsplit_once('['))
        .and_then(|(_, n)| n.parse::<usize>().ok());
    (generic, item)
}

/// The key of the text that names the field of generic path `generic` of `kind` ([`field_label`]'s order): its own,
/// a list item's singular, its member's word; `None` for none.
fn label_key(kind: &str, generic: &str, item: bool) -> Option<String> {
    label_keys(kind, generic, item)
        .into_iter()
        .find(|k| lookup(k).is_some())
}

/// The keys that may name the field of generic path `generic` of `kind`, in the order they are tried.
fn label_keys(kind: &str, generic: &str, item: bool) -> Vec<String> {
    let own = format!(
        "field-{}-{}",
        kind.replace('_', "-"),
        generic.replace("[]", "-item").replace(['.', '_'], "-")
    );
    let member = last_member(generic).replace('_', "-");
    let word = format!("field-word-{member}");
    // A list's item by its singular ("Connection point 2"), never by the list's plural: the plural is the list's own
    // label. A choice's or a column's word names a value or a column, not a field: it is never a field's label.
    if item {
        vec![own, format!("{word}-item")]
    } else {
        vec![own, word]
    }
}

/// The label of the field `path` of `kind` in each shipped language that has a text for it (`en-GB` first): a field
/// named in one language only reads as the other's in the window.
pub fn field_label_texts(kind: &str, path: &str) -> Vec<&'static str> {
    let (generic, item) = label_path(path);
    let keys = label_keys(kind, &generic, item.is_some());
    shipped()
        .into_iter()
        .filter_map(|(_, l)| keys.iter().find_map(|k| l.texts.get(k.as_str()).copied()))
        .collect()
}

/// The key of the text [`field_label`] names the field `path` of `kind` by; `None` where it makes the label from the
/// path (an open set's key, a part's technical value of a key of one's own), or names it by other words (a strip's
/// accessory).
pub fn field_label_key(kind: &str, path: &str) -> Option<String> {
    let (generic, item) = label_path(path);
    label_key(kind, &generic, item.is_some())
}

/// The last member of a generic field path (`parts[].qty` gives `qty`, `levels[]` gives `levels`).
fn last_member(generic: &str) -> &str {
    generic
        .trim_end_matches("[]")
        .rsplit(['.', '['])
        .find(|s| !s.is_empty() && *s != "]")
        .unwrap_or(generic)
        .trim_end_matches(']')
}

/// The keys of the explanation of the field `path` of `kind` (list indices allowed), in the order they are tried: the
/// field's own `field-help-<kind>-<path>` (formed as [`field_label`]'s own key), then its last member's
/// `field-help-word-<member>`, which every field of that name shares. What an importer keeps of its source shares one
/// per source, `field-help-member-<source>`.
fn field_help_keys(kind: &str, path: &str) -> [String; 2] {
    // What an importer keeps of its source (`[qet.label]`, `terminal.[eplan.part]`), on any record: one explanation per
    // source; its label names the member.
    let member = path
        .strip_suffix(']')
        .and_then(|p| p.rsplit_once('['))
        .map(|(_, m)| m);
    if let Some(source) = member.and_then(|m| {
        ["qet", "eplan"]
            .into_iter()
            .find(|s| m.strip_prefix(s).is_some_and(|rest| rest.starts_with('.')))
    }) {
        let key = format!("field-help-member-{source}");
        return [key.clone(), key];
    }
    // A field of the project's own is one row of every name (`own.<key>`), and the row that makes one is `own.new`;
    // a strip's accessory rows share one explanation, which names no kind (their labels do).
    let generic = match path.strip_prefix(crate::properties::OWN) {
        Some("new") => "own.new".to_owned(),
        Some(_) => "own".to_owned(),
        None if path.starts_with("derived.accessory.") => "derived.accessory".to_owned(),
        // A device's technical values share one explanation; their labels name them.
        None if path.starts_with("derived.tech.") => "derived.tech".to_owned(),
        // The stations of a signal's way share one explanation; their labels name them.
        None if path.starts_with("derived.signal.") => "derived.signal".to_owned(),
        None => generic_field_path(path),
    };
    let last = last_member(&generic);
    [
        format!(
            "field-help-{}-{}",
            kind.replace('_', "-"),
            generic.replace("[]", "-item").replace(['.', '_'], "-")
        ),
        format!("field-help-word-{}", last.replace('_', "-")),
    ]
}

/// The explanation of the field `path` of `kind` in the UI language: what the value is, what changing it
/// does and, for a derived value, where it comes from; the tooltip of the property row's label. `None` for a field
/// without one.
pub fn field_help(kind: &str, path: &str) -> Option<&'static str> {
    field_help_keys(kind, path).iter().find_map(|k| lookup(k))
}

/// The key of the text [`field_help`] explains the field `path` of `kind` with (every key has its source-language
/// text): the anchor of the row on the properties reference (`crate::help::property_topic`).
pub fn field_help_key(kind: &str, path: &str) -> Option<String> {
    field_help_keys(kind, path)
        .into_iter()
        .find(|k| source_text(k).is_some())
}

/// The explanation of the field `path` of `kind` in every shipped language, en-GB first, each as [`field_help`] picks
/// it in that language.
pub fn field_helps(kind: &str, path: &str) -> Vec<&'static str> {
    let keys = field_help_keys(kind, path);
    [en_gb(), nl_nl()]
        .into_iter()
        .filter_map(|l| keys.iter().find_map(|k| l.texts.get(k.as_str()).copied()))
        .collect()
}

/// What a symbol is for, in words ("Pneumatic"), as the place picker's ratings column says it; empty for a discipline
/// of a newer format.
pub fn discipline_words(d: &ew_api::symbols::schema::Discipline) -> String {
    use ew_api::symbols::schema::Discipline;
    let key = match d {
        Discipline::Electrical => key!("choice-electrical"),
        Discipline::Pneumatic => key!("choice-pneumatic"),
        Discipline::Vacuum => key!("choice-vacuum"),
        Discipline::Hydraulic => key!("choice-hydraulic"),
        Discipline::Bus => key!("choice-bus"),
        Discipline::Unknown(_) => return String::new(),
    };
    text(key).to_owned()
}

/// A choice value of a form dialog in words (doc 16a §8): the text of `choice-<value>`
/// (`_` as `-`) in the UI language, else [`choice_words`]. The parameter keeps the raw word; only the window shows
/// this.
pub fn choice_text(value: &str) -> String {
    // QET's grid is named by its pitch, a number of the project.
    if value == "qet_10px" {
        return crate::status::qet_grid_words();
    }
    match lookup(&format!("choice-{}", value.replace('_', "-"))) {
        Some(text) if !value.is_empty() => text.to_owned(),
        _ => choice_words(value),
    }
}

/// A check scheme's name, or a check level's, in the UI language's words: the wizard's `choice-check_scheme-<name>`
/// text, else the name itself (a level this build does not know).
pub fn scheme_words(name: &str) -> &str {
    lookup(&format!("choice-check_scheme-{name}")).unwrap_or(name)
}

/// A choice value of the field `path` of `kind` in words: the field's own `choice-<kind>-<path>-<value>`
/// text (`.` and `_` as `-`, a list item as `-item`), where one word means two things in two fields (a terminal
/// level's `main` is no main function), else [`choice_text`].
pub fn field_choice_text(kind: &str, path: &str, value: &str) -> String {
    match lookup(&field_choice_keys(kind, path, value)[0]) {
        Some(text) if !value.is_empty() => text.to_owned(),
        _ => choice_text(value),
    }
}

/// [`choice_text`] as an argument of a text, worded where the text is.
pub fn choice_arg(value: &str) -> ew_api::TextArg {
    match static_key(&format!("choice-{}", value.replace('_', "-"))).filter(|_| !value.is_empty()) {
        Some(key) => keyed(key, Vec::new()).into(),
        None => ew_api::TextArg::Plain(choice_words(value)),
    }
}

/// [`field_choice_text`] as an argument of a text, worded where the text is.
pub fn field_choice_arg(kind: &str, path: &str, value: &str) -> ew_api::TextArg {
    let found = field_choice_keys(kind, path, value)
        .into_iter()
        .find(|k| lookup(k).is_some())
        .and_then(|k| static_key(&k))
        .filter(|_| !value.is_empty());
    match found {
        Some(key) => keyed(key, Vec::new()).into(),
        None => ew_api::TextArg::Plain(choice_words(value)),
    }
}

/// The keys of the words of the choice `value` of the field `path` of `kind`, in the order they are tried: the field's
/// own `choice-<kind>-<path>-<value>` (`.` and `_` as `-`, a list item as `-item`), then the value's `choice-<value>`.
fn field_choice_keys(kind: &str, path: &str, value: &str) -> [String; 2] {
    [
        format!(
            "choice-{}-{}-{}",
            kind.replace('_', "-"),
            generic_field_path(path)
                .replace("[]", "-item")
                .replace(['.', '_'], "-"),
            value.replace('_', "-")
        ),
        format!("choice-{}", value.replace('_', "-")),
    ]
}

/// The words a typed or pasted choice `value` of the field `path` of `kind` is read by: in every shipped language those
/// [`field_choice_text`] picks (a table cell copied in one language and pasted in the other), and what an earlier
/// version wrote for them.
pub fn field_choice_texts(kind: &str, path: &str, value: &str) -> Vec<String> {
    let keys = field_choice_keys(kind, path, value);
    [en_gb(), nl_nl()]
        .into_iter()
        .filter_map(|l| Some((l, keys.iter().find(|k| l.texts.contains_key(k.as_str()))?)))
        .flat_map(|(l, k)| and_was(l, k))
        .collect()
}

/// What the word `key` says in each shipped language, and what an earlier version wrote for it: the names a file or a
/// script from then may still carry.
pub fn names_ever(key: &str) -> Vec<String> {
    [en_gb(), nl_nl()]
        .into_iter()
        .flat_map(|l| and_was(l, key))
        .collect()
}

/// The text of `key` in `locale` and, where a released version wrote another, that one too (the message's `.was`).
fn and_was<'a>(locale: &'a Locale, key: &'a str) -> impl Iterator<Item = String> + 'a {
    [None, Some("was")].into_iter().filter_map(move |attribute| {
        let language = locale.language.as_ref()?;
        language.format(key, attribute, &[], OnError::Miss)
    })
}

/// A field path with every list index as `[]` (`levels[0].role` is `levels[].role`).
fn generic_field_path(path: &str) -> String {
    let mut generic = String::with_capacity(path.len());
    let mut chars = path.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '[' && chars.peek().is_some_and(char::is_ascii_digit) {
            for d in chars.by_ref() {
                if d == ']' {
                    break;
                }
            }
            generic.push_str("[]");
        } else {
            generic.push(c);
        }
    }
    generic
}

/// A value's snake_case word in sentence case, with the hyphenated compounds of the standard's usage (`multi_line` is
/// "Multi-line", `page_based` "Page-based"): the words of a value of an open set (a symbol's name), which has no key.
pub fn choice_words(value: &str) -> String {
    let words = match value {
        "multi_line" => "multi-line".to_owned(),
        "single_line" => "single-line".to_owned(),
        "user_defined" => "user-defined".to_owned(),
        "page_based" => "page-based".to_owned(),
        // The drawing's tools by their names in the bar.
        "cp" => "connection point".to_owned(),
        "slot" => "text slot".to_owned(),
        "link" => "link point".to_owned(),
        // A pin's potential roles (its Properties row `role`), as printed.
        "l1" | "l2" | "l3" | "l" | "n" | "pe" | "pen" | "fe" | "m" => value.to_uppercase(),
        "l_plus" => "L+".to_owned(),
        "l_minus" => "L-".to_owned(),
        other => other.replace('_', " "),
    };
    let mut chars = words.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The one name of a page item's kind (`free_text`, `graphic`) in the UI language, as the status bar announces it and
/// the Properties header titles it (`Text`, `Graphic`).
pub fn page_item_name(variant: &str) -> &'static str {
    text(match variant {
        "graphic" => key!("announce-item-graphic"),
        "free_text" => key!("announce-item-free_text"),
        "wire_marker" => key!("announce-item-wire_marker"),
        "cable_mark" => key!("announce-item-cable_mark"),
        "image" => key!("announce-item-image"),
        "surface_view" => key!("announce-item-surface_view"),
        _ => key!("announce-item-unknown"),
    })
}

/// A record kind as a heading in the UI language (`Potential definition`, `Potentiaaldefinitie`): its name of the
/// derivation's table (`ew_derive::text::record_name`) with a capital.
pub fn kind_heading(kind: &str) -> String {
    let name = ew_api::checks::messages::record_kind_name(kind, false, rule_language());
    sentence_start(&name).into_owned()
}

/// A record kind in the plural as a heading in the UI language (`Devices`, `Apparaten`): its plural of the
/// derivation's table (`ew_derive::text::record_words_named`) with a capital.
pub fn kinds_heading(kind: &str) -> String {
    let name = ew_api::checks::messages::record_kind_name(kind, true, rule_language());
    sentence_start(&name).into_owned()
}

/// The key of the title of the command `name`: `command-<name>` with every `.` as `-` (a Fluent identifier has no dot).
fn command_key(name: &str) -> String {
    format!("command-{}", name.replace('.', "-"))
}

/// The human title of the command `name` ("Place device" for `device.place`), the text of its key `command-<name>`;
/// the name itself for a command without one.
pub fn command_title(name: &str) -> &str {
    lookup(&command_key(name)).unwrap_or(name)
}

/// The title of the command `name` ([`command_title`]) as an argument of a text, worded where the text is: its words by
/// key (`command-<name>`), the name itself for a command without one.
pub fn command_title_arg(name: &str) -> ew_api::TextArg {
    match static_key(&command_key(name)) {
        Some(key) => keyed(key, Vec::new()).into(),
        None => ew_api::TextArg::Plain(name.to_owned()),
    }
}

/// The text of `key`; `?` for a key without a text (a missing text is a bug a test catches).
pub fn text(key: Key<'_>) -> &'static str {
    lookup(key.as_str()).unwrap_or("?")
}

/// [`text`] with the soft hyphens it is written with ([`SOFT_HYPHEN`]): where its long words may break across two
/// lines (the left rail's names).
pub fn text_with_breaks(key: Key<'_>) -> &'static str {
    let key = key.as_str();
    let current = current();
    current
        .breaks
        .get(key)
        .or_else(|| current.texts.get(key))
        .or_else(|| en_gb().breaks.get(key))
        .copied()
        .unwrap_or_else(|| text(Key::run_time(key)))
}

/// The text of `key` in the UI language with its arguments `{ $p0 }`, `{ $p1 }`, … from `args`, each passed as a
/// string (an argument `args` lacks shows as `{0}`, `{1}`, … as [`text`] shows it); `?` for a key without a text.
pub fn format(key: Key<'_>, args: &[&str]) -> String {
    current()
        .format(key.as_str(), args)
        .or_else(|| en_gb().format(key.as_str(), args))
        .unwrap_or_else(|| "?".to_owned())
}

/// The text of the key `key` (a key of the window's texts, [`key!`](crate::key) checked it) with the arguments `args`:
/// a reason of the shell with its arguments, which [`render`] shows in the UI language. Its English is the key's
/// en-GB text.
pub fn keyed(key: Key<'static>, args: Vec<ew_api::TextArg>) -> ew_api::Text {
    ew_api::Text::checked_by_macro(key.as_str(), source_text(key.as_str()).unwrap_or("?"), None, args)
}

/// The text of a counted key `key` (`count_key!`) with the count `n` as its number `{ $p0 }`, whose selector gives the
/// words for one and for any other count, and `args` as `{ $p1 }`, `{ $p2 }`, … (as [`format_counted`] has them).
pub fn counted(key: CountKey, n: usize, args: Vec<ew_api::TextArg>) -> ew_api::Text {
    counts(key, &[n], args)
}

/// [`counted`] with several counts, `{ $p0 }` onward, each a number a selector chooses by, then `args`: the text of
/// [`format_counts`].
pub fn counts(key: CountKey, counts: &[usize], args: Vec<ew_api::TextArg>) -> ew_api::Text {
    let numbers = counts
        .iter()
        .map(|n| ew_api::TextArg::Number(i64::try_from(*n).unwrap_or(i64::MAX)));
    let all = numbers.chain(args).collect();
    ew_api::Text::checked_by_macro(key.as_str(), source_text(key.as_str()).unwrap_or("?"), None, all)
}

/// `key`, a key of the window's texts known only at run time, as a key that lives as long as the program; `None` for a
/// key without a text.
pub fn static_key(key: &str) -> Option<Key<'static>> {
    en_gb().texts.get_key_value(key).map(|(k, _)| Key::run_time(k))
}

/// The label of the field `path` of `kind` as a text by key ([`field_name`]), worded where it is drawn: the field's own
/// text (a list item with its position), `?` for a field without one.
pub fn field_name_text(kind: &str, path: &str) -> ew_api::Text {
    let (generic, item) = label_path(path);
    let found = label_keys(kind, &generic, item.is_some())
        .into_iter()
        .find(|k| lookup(k).is_some())
        .and_then(|k| static_key(&k));
    match (found, item) {
        (Some(key), Some(n)) => ew_api::Text::bare(joined(
            vec![keyed(key, Vec::new()).into(), format!(" {}", n + 1).into()],
            "",
        )),
        (Some(key), None) => keyed(key, Vec::new()),
        (None, _) => ew_api::Text::bare("?"),
    }
}

/// [`field_label`] as a text, worded where it is drawn: the field's own words by key, else its member humanised (a key
/// of an open set, which no language changes).
pub fn field_label_text(kind: &str, path: &str) -> ew_api::Text {
    match field_label_key(kind, path) {
        Some(_) => field_name_text(kind, path),
        None => ew_api::Text::bare(field_label(kind, path)),
    }
}

/// A key as its text without arguments ([`keyed`]).
impl From<Key<'static>> for ew_api::Text {
    fn from(key: Key<'static>) -> ew_api::Text {
        keyed(key, Vec::new())
    }
}

/// A text is the key `key` when it is that key without arguments.
impl PartialEq<Key<'_>> for ew_api::Text {
    fn eq(&self, key: &Key<'_>) -> bool {
        self.key() == key.as_str() && self.args().is_empty() && self.named().is_empty()
    }
}

/// Sets [`PROJECT_MARK`]: the shell's, as it opens, closes and changes a project.
pub(crate) fn set_project_mark(comma: Option<bool>) {
    *PROJECT_MARK.write().unwrap_or_else(PoisonError::into_inner) = comma;
}

/// `text` in the UI language ([`render_with`] with no words of the caller's own).
pub fn render(text: &ew_api::Text) -> String {
    render_with(text, &|_| None)
}

/// `text`, a text of the session, the commands or the shell, in the UI language through `ew_l10n`'s renderer (en-GB
/// where the language has no words for its key; the pseudo-locale accents the en-GB words), with the words `own`
/// gives for an argument that is a text in place of its pattern; `?` for a key without a text. A text of a crate whose
/// files the window does not load, and an argument that is one, is rendered by the catalogue of its home
/// (`ew_l10n::Text::home`). A measured value and a `DECIMAL` of a pattern take the open project's mark
/// ([`set_project_mark`]), with no project open the language's.
pub fn render_with(text: &ew_api::Text, own: &dyn Fn(&ew_api::Text) -> Option<String>) -> String {
    let marked = PROJECT_MARK
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .map(|comma| {
            text.with_measured(&|s| match comma {
                true => ew_l10n::render::decimal_with_comma(s),
                false => s.to_owned(),
            })
        });
    let text = marked.as_ref().unwrap_or(text);
    let in_language = |l: &Locale| in_locale(l, text, own);
    let now = current();
    match &now.language {
        Some(_) => in_language(now).or_else(|| in_language(en_gb())),
        None => in_language(en_gb()).map(|s| ew_l10n::render::pseudo(&s)),
    }
    .unwrap_or_else(|| "?".to_owned())
}

/// `text` in the loaded language `l` ([`render_with`]): a text whose key the window's files do not hold, and an
/// argument that is one, by its home's catalogue in `l`'s language.
fn in_locale(
    l: &Locale,
    text: &ew_api::Text,
    own: &dyn Fn(&ew_api::Text) -> Option<String>,
) -> Option<String> {
    let elsewhere = |t: &ew_api::Text| {
        let home = t
            .home()
            .filter(|_| !t.is_bare() && !en_gb().texts.contains_key(t.key()))?;
        Some(home.text_for(t, l.tag.parse().ok().as_ref()))
    };
    elsewhere(text).or_else(|| {
        l.language
            .as_ref()?
            .text_with(text, OnError::Keep, &|t| own(t).or_else(|| elsewhere(t)))
    })
}

/// A sentence `text` without its closing full stop, so that another part can follow it inside the same sentence
/// (every toast text ends with its full stop, doc 16a §8 item 5).
pub fn without_stop(text: &str) -> &str {
    text.strip_suffix('.').unwrap_or(text)
}

/// A column or field label inside a sentence (sentence case): its first letter lower-cased ("Address" reads
/// "address", "Function text" "function text"), unless the label starts with an abbreviation, two capitals in a row
/// ("DT", "PLC address"), which stays as it is.
pub fn in_sentence(label: &str) -> String {
    let mut chars = label.chars();
    match (chars.next(), chars.next()) {
        (Some(first), second) if first.is_uppercase() && !second.is_some_and(char::is_uppercase) => {
            first.to_lowercase().chain(label.chars().skip(1)).collect()
        }
        _ => label.to_owned(),
    }
}

/// A part of a message the window shows on its own line (a toast's line under its title, a
/// Properties refusal), starting with a capital: the text of a command or a check stays lowercase after its title or
/// its prefix (doc 16a §8.1), and the window capitalises where the part stands alone. A rule code first ("EW-CORE-052:
/// ") is left as it is and the words after it start with the capital; a designation, a code, a digit or a name first
/// ("-K1 exists", "W464: …", "4 errors", "sample.ew is saved", "\"spare\" …": no lowercase letter first, a first word
/// that holds a digit, or one that is a file name, a path or a command id) is left as it is.
pub fn sentence_start(part: &str) -> Cow<'_, str> {
    /// A rule code with its colon, `EW-[A-Z]+-[0-9]+:` (item 2): a designation ("-K1:") is none.
    fn is_code(word: &str) -> bool {
        word.strip_prefix("EW-")
            .and_then(|w| w.strip_suffix(':'))
            .and_then(|w| w.split_once('-'))
            .is_some_and(|(area, number)| {
                !area.is_empty()
                    && area.chars().all(|ch| ch.is_ascii_uppercase())
                    && !number.is_empty()
                    && number.chars().all(|ch| ch.is_ascii_digit())
            })
    }
    // The leading codes, however many, stay as they are.
    let mut start = 0;
    while let Some((code, _)) = part[start..].split_once(' ')
        && is_code(code)
    {
        start += code.len() + 1;
    }
    let (codes, rest) = part.split_at(start);
    let first_word = rest.split(char::is_whitespace).next().unwrap_or_default();
    // A file name, a path or a command id ("sample.ew", "parts.import"): a dot inside it, a slash or an underscore.
    let name = first_word
        .trim_end_matches([',', ';', ':', '.', '!', '?'])
        .contains(['.', '/', '\\', '_']);
    match rest.chars().next() {
        Some(first) if first.is_lowercase() && !name && !first_word.chars().any(|c| c.is_ascii_digit()) => {
            Cow::Owned(
                codes
                    .chars()
                    .chain(first.to_uppercase())
                    .chain(rest.chars().skip(1))
                    .collect(),
            )
        }
        _ => Cow::Borrowed(part),
    }
}

/// `text`, a refusal shown on a line of its own, in the UI language starting as a sentence ([`sentence_start`]), unless
/// its words open with one of its values (a maker's name, a part number), which stays as it was written.
pub fn sentence_of(text: &ew_api::Text) -> String {
    let words = render(text);
    let opens_with_value = !text.is_bare()
        && text.args().iter().any(|a| match a {
            ew_api::TextArg::Plain(value) => !value.is_empty() && words.starts_with(value.as_str()),
            _ => false,
        });
    if opens_with_value {
        words
    } else {
        sentence_start(&words).into_owned()
    }
}

/// A phrase of a command (a notice) as a sentence of its own: [`sentence_start`], and a full stop where it ends without
/// one.
pub fn sentence(phrase: &str) -> String {
    let s = sentence_start(phrase);
    if s.ends_with(['.', '!', '?']) {
        s.into_owned()
    } else {
        format!("{s}.")
    }
}

/// A count-dependent string: the text of `key` with the count as its number `{ $p0 }`, whose selector gives the words
/// for one and for any other count in the UI language. The key is a [`CountKey`], made by
/// [`count_key!`](crate::count_key), which checks it at compile time.
pub fn format_count(key: CountKey, count: usize) -> String {
    format_counted(key, count, &[])
}

/// [`format_count`] with the further arguments `args` as `{ $p1 }`, `{ $p2 }`, …: a text whose words for one differ
/// from those for any other count ("Inserted 1 terminal before 5.", "Inserted 3 terminals before 5.").
pub fn format_counted(key: CountKey, count: usize, args: &[&str]) -> String {
    format_counts(key, &[count], args)
}

/// [`format_counted`] with several counts, `{ $p0 }` onward, each a number a selector chooses by, then `args`: a text
/// with a clause for a second count ("3 wires get a way through the ducts; 1 is made on site", none for none).
pub fn format_counts(key: CountKey, counts: &[usize], args: &[&str]) -> String {
    let counts: Vec<String> = counts.iter().map(ToString::to_string).collect();
    let all: Vec<&str> = counts
        .iter()
        .map(String::as_str)
        .chain(args.iter().copied())
        .collect();
    current()
        .format_with(key.as_str(), &all, counts.len())
        .or_else(|| en_gb().format_with(key.as_str(), &all, counts.len()))
        .unwrap_or_else(|| "?".to_owned())
}

/// A size in bytes in the UI language ("32 MiB", "1,5 GiB"): the one form of a size ([`ew_api::TextArg::Size`]),
/// worded now.
pub fn size(bytes: u64) -> String {
    render(&ew_api::Text::bare(ew_api::TextArg::Size(bytes)))
}

/// `a, b and c` in the UI language: the folios of a toast, the wires of Route's, the pages of an export; empty
/// for none. It is [`and_list_arg`] worded now.
pub fn and_list(items: &[String]) -> String {
    render(&ew_api::Text::bare(and_list_arg(items)))
}

/// `a, b and c` as an argument of a text, worded where the text is ([`and_list`] for a text that is made at once).
pub fn and_list_arg(items: &[String]) -> ew_api::TextArg {
    ew_api::TextArg::List(ew_l10n::List::new(
        items.iter().map(ew_api::TextArg::from).collect(),
        keyed(key!("list-joined-comma"), Vec::new()),
        keyed(key!("list-joined-and"), Vec::new()),
    ))
}

/// `items` joined by `separator`, the same in every language (`; `), as an argument of a text.
pub fn joined(items: Vec<ew_api::TextArg>, separator: &str) -> ew_api::TextArg {
    let between = ew_api::Text::bare(separator);
    ew_api::TextArg::List(ew_l10n::List::new(items, between.clone(), between))
}

/// The time from epoch milliseconds `last_ms` to `now_ms` in words: `just now` under a minute (also for a
/// `last_ms` after `now_ms`, a clock skew, never a negative), then whole minutes, hours or days, rounded down.
pub fn elapsed_text(last_ms: u64, now_ms: u64) -> String {
    const MINUTE: u64 = 60_000;
    const HOUR: u64 = 60 * MINUTE;
    const DAY: u64 = 24 * HOUR;
    let span = now_ms.saturating_sub(last_ms);
    let count = |unit: u64| usize::try_from(span / unit).unwrap_or(usize::MAX);
    if span < MINUTE {
        text(key!("elapsed-just-now")).to_owned()
    } else if span < HOUR {
        format_count(count_key!("elapsed-minutes"), count(MINUTE))
    } else if span < DAY {
        format_count(count_key!("elapsed-hours"), count(HOUR))
    } else {
        format_count(count_key!("elapsed-days"), count(DAY))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// A kept line by key reads in the language on show; the words of a failed action read only in the language they
    /// were made in, so a switch drops them and a switch back shows them again.
    #[test]
    fn a_kept_line_follows_the_language_or_is_dropped() {
        assert!(set_locale("en"));
        let text = Kept::from(keyed(key!("print-pages-error"), Vec::new()));
        let said = Kept::said(text.words().expect("a text has words"));
        let english = said.words();
        assert!(set_locale("nl"));
        assert_ne!(text.words(), english, "the text is worded again");
        assert_eq!(
            text.words().as_deref(),
            Some(super::text(key!("print-pages-error")))
        );
        assert_eq!(said.words(), None, "the English words are dropped");
        assert!(set_locale("en"));
        assert_eq!(said.words(), english);
    }

    /// Every word of the list names its kind, as the schema spells it.
    #[test]
    fn every_line_kind_word_names_the_kind_the_schema_spells_so() {
        for word in LINE_KINDS {
            let (named, kind) = line_kind_named(word).expect("the word names a kind");
            assert_eq!(named, *word);
            assert_eq!(
                serde_json::to_value(&kind).expect("a kind has a JSON form"),
                *word
            );
        }
    }

    /// An "and" list in words: commas between, the language's "and" before the last item, the items as they are, with
    /// no mark of the renderer around them.
    #[test]
    fn an_and_list_reads_with_commas_and_the_languages_and() {
        let items = |n: usize| {
            ["101", "-K1", "page 3"][..n]
                .iter()
                .map(|s| (*s).to_owned())
                .collect::<Vec<_>>()
        };
        for (language, three) in [("en", "101, -K1 and page 3"), ("nl", "101, -K1 en page 3")] {
            assert!(set_locale(language));
            assert_eq!(and_list(&items(3)), three);
            assert_eq!(and_list(&items(1)), "101");
            assert_eq!(and_list(&items(0)), "");
        }
        assert!(set_locale("en"));
    }

    const NOW: u64 = 1_793_000_000_000;

    /// Every key of the window's en-GB texts, its own and those of the session and the commands.
    fn window_keys() -> impl Iterator<Item = &'static str> {
        en_gb().language.iter().flat_map(Language::keys)
    }

    /// Every key with its en-GB text.
    fn texts() -> impl Iterator<Item = (&'static str, &'static str)> {
        window_keys().map(|k| (k, en_gb().texts[k]))
    }

    /// A part shown on its own line starts with a capital; a designation, a code or a digit first
    /// is left as it is, and a rule code first leaves the words after it to start with the capital.
    #[test]
    fn a_part_on_its_own_line_starts_with_a_capital() {
        for (part, shown) in [
            (
                "the interruption point W464 is already here",
                "The interruption point W464 is already here",
            ),
            (
                "interruption point W464: a star source is a source point",
                "Interruption point W464: a star source is a source point",
            ),
            ("draw on a schematic page", "Draw on a schematic page"),
            ("on -101F1: refused", "On -101F1: refused"),
            (
                "EW-CORE-052: a second source of 0V",
                "EW-CORE-052: A second source of 0V",
            ),
            ("W464: a star source", "W464: a star source"),
            // A designation with a colon is no rule code, and a chain of codes is skipped.
            ("-K1: the coil of the relay", "-K1: the coil of the relay"),
            (
                "EW-CORE-052: EW-POT-011: a second source",
                "EW-CORE-052: EW-POT-011: A second source",
            ),
            ("-K1 exists", "-K1 exists"),
            ("k1 exists", "k1 exists"),
            // A file name, a path, a command id or a quoted value first is a name, as it was written.
            ("sample.ew is saved", "sample.ew is saved"),
            ("plans/sample is saved", "plans/sample is saved"),
            ("parts.import refused", "parts.import refused"),
            ("my_parts.csv: no rows", "my_parts.csv: no rows"),
            ("\"spare\" is not a tag", "\"spare\" is not a tag"),
            ("done.", "Done."),
            ("4 errors, 25 warnings", "4 errors, 25 warnings"),
            ("Already a capital", "Already a capital"),
            ("", ""),
        ] {
            assert_eq!(sentence_start(part), shown, "{part}");
        }
    }

    /// The catalogue of a crate whose files the window does not load, owning the key `test-elsewhere-word`.
    fn elsewhere() -> &'static ew_l10n::render::Catalogue {
        static HOME: OnceLock<ew_l10n::render::Catalogue> = OnceLock::new();
        HOME.get_or_init(|| {
            ew_l10n::render::Catalogue::new(
                &[&[
                    ("en-GB", "test-elsewhere-word = Wire markers\n"),
                    ("nl-NL", "test-elsewhere-word = Draadmerkers\n"),
                ]],
                &[],
                false,
            )
        })
    }

    /// A text of a crate whose files the window does not load, and an argument that is one, reads in the window's
    /// language by its home's catalogue, not as "?" or its English.
    #[test]
    fn a_text_the_window_does_not_hold_is_rendered_by_its_home() {
        let word = ew_api::Text::checked_by_macro(
            "test-elsewhere-word",
            "Wire markers",
            Some(elsewhere),
            Vec::new(),
        );
        assert_eq!(
            in_locale(nl_nl(), &word, &|_| None).as_deref(),
            Some("Draadmerkers")
        );
        assert_eq!(
            in_locale(en_gb(), &word, &|_| None).as_deref(),
            Some("Wire markers")
        );
        let inside = ew_api::Text::bare(word);
        assert_eq!(
            in_locale(nl_nl(), &inside, &|_| None).as_deref(),
            Some("Draadmerkers")
        );
    }

    /// Whether `name` stands in `text` as a key's name: not inside a word, a chord (`+`), a tag (`-X1`) or a key.
    fn names_key(text: &str, name: &str) -> bool {
        let part = |c: char| c.is_alphanumeric() || matches!(c, '+' | '-' | '_' | '{' | '}');
        text.match_indices(name).any(|(i, _)| {
            let before = text[..i].chars().next_back();
            let after = text[i + name.len()..].chars().next();
            !before.is_some_and(part) && !after.is_some_and(part)
        })
    }

    /// Doc 16a §8 item 7: a key has one name in every text, the form on its keycap. No text names
    /// the Escape key in full, and the long forms `short_display` shortens ("Arrow Up") stand in none.
    #[test]
    fn no_text_names_a_key_by_its_long_form() {
        for (key, text) in texts() {
            assert!(!names_key(text, "Escape"), "{key}: {text}");
            assert!(!text.contains("Arrow "), "{key}: {text}");
        }
        // The short form is the one every action's key takes.
        assert_eq!(crate::keymap::short_display("Escape"), "Esc");
        assert_eq!(crate::keymap::short_display("Alt+Delete"), "Alt+Del");
    }

    /// The scan's word test: a name inside a word, a chord or a tag is no key's name.
    #[test]
    fn the_scan_finds_a_key_name_only_as_a_word() {
        assert!(names_key("Click or Enter to place", "Enter"));
        assert!(names_key("Esc done", "Esc"));
        assert!(names_key("(R)", "R"));
        assert!(!names_key("Escape", "Esc"));
        assert!(!names_key("Shift+Enter", "Enter"));
        assert!(!names_key("-X1031:21", "X"));
        assert!(!names_key("Click or {0} to place", "0"));
    }

    /// The preview card and chip name the command by its title, not its ID.
    #[test]
    fn the_preview_texts_name_the_command_by_its_title() {
        assert_eq!(command_title("device.place"), "Place device");
        assert_eq!(
            format(key!("preview-chip"), &[command_title("device.place")]),
            "Preview: Place device"
        );
        assert_eq!(
            format(key!("preview-chip-failed"), &[command_title("device.place"), "x"]),
            "“Place device” has no preview: x"
        );
        assert_eq!(
            format(key!("card-title-properties"), &[command_title("fields.set")]),
            "Preview of Set property"
        );
        // A command without a title keeps its ID.
        assert_eq!(command_title("plugin.custom"), "plugin.custom");
    }

    /// Every built-in command has its title key, and every `command-` key of the texts names a built-in
    /// command.
    #[test]
    fn the_command_title_keys_are_the_builtin_commands() {
        let keys: Vec<String> = ew_api::CommandRegistry::builtin()
            .names()
            .map(command_key)
            .collect();
        let missing: Vec<String> = keys
            .iter()
            .filter(|k| lookup(k).is_none())
            .map(|k| format!("the key {k} has no text"))
            .collect();
        assert_eq!(missing, Vec::<String>::new());
        let table: Vec<&str> = window_keys().filter(|k| k.starts_with("command-")).collect();
        assert!(table.contains(&"command-device-place"), "{table:?}");
        let stray: Vec<String> = table
            .iter()
            .filter(|k| !keys.iter().any(|n| n == *k))
            .map(|k| format!("the key {k} names no built-in command"))
            .collect();
        assert_eq!(stray, Vec::<String>::new());
    }

    /// The en-GB file parses without an error.
    #[test]
    fn the_english_file_parses() {
        assert_eq!(en_gb_errors(), Vec::<String>::new());
    }

    /// The nl-NL file parses, has a message for every key and a Dutch name.
    #[test]
    fn the_dutch_file_parses_with_every_key() {
        let errors: Vec<String> = sources("nl-NL").flat_map(ew_l10n::render::parse_errors).collect();
        assert!(errors.is_empty(), "{errors:?}");
        let missing: Vec<&str> = window_keys()
            .filter(|k| !nl_nl().texts.contains_key(*k))
            .collect();
        assert_eq!(missing, Vec::<&str>::new());
        assert_eq!(nl_nl().texts["language-name"], "Nederlands");
    }

    /// A key built at run time looks up the same text as the literal key, and a miss shows `?`.
    #[test]
    fn a_run_time_key_reads_the_same_table() {
        let name = String::from("menu-file");
        assert_eq!(text(Key::run_time(&name)), text(key!("menu-file")));
        assert_eq!(key!("menu-file").as_str(), "menu-file");
        assert!(has_key("menu-file"));
        assert!(!has_key("menu-fil"));
        assert!(!has_key("menu-file-"));
        assert!(!has_key("menu-fild"));
        assert!(!has_key(""));
        assert_eq!(text(Key::run_time("no-such-key")), "?");
        assert_eq!(lookup("no-such-key"), None);
    }

    /// The refusal of a page type without symbols names the page's kind in the commands' words and the remedy, as
    /// the paste refusal does: a drawn table of contents by name (the sample's is a generated report page, so the
    /// window test cannot reach this kind).
    #[test]
    fn the_page_type_refusal_names_the_remedy() {
        let kind = ew_api::page_kind_words(&ew_api::PageType::TableOfContents);
        assert_eq!(
            render(&keyed(key!("reason-page-type-no-symbols"), vec![kind.clone()])),
            "Symbols and wires cannot be drawn on a table of contents. Draw on a schematic page."
        );
        assert_eq!(
            render(&keyed(key!("reason-paste-page"), vec![kind])),
            "Nothing can be pasted on a table of contents"
        );
    }

    /// A record of a kind without words of its own is "an item" ("een element"), not the jargon "record".
    #[test]
    fn the_kind_fallback_names_an_item() {
        assert_eq!(en_gb().texts["record-other"], "an item");
        assert_eq!(nl_nl().texts["record-other"], "een element");
    }

    /// Every field of every record kind's catalogue with its value type: (kind, path, type), the kinds the catalogue
    /// covers.
    fn catalogue_fields() -> Vec<(String, String, ew_api::output::FieldType)> {
        let mut out = Vec::new();
        for kind in ew_api::output::catalogue_kinds().map(|k| k.name().to_owned()) {
            for s in ew_api::output::field_catalogue(&kind)
                .iter()
                .flat_map(|c| c.iter())
            {
                out.push((kind.clone(), s.path.clone(), s.ty.clone()));
            }
        }
        out
    }

    /// A choice word 0.5.0 showed, where it is not the stored word itself, still reads as it: a script or a copied cell
    /// from then types it.
    #[test]
    fn a_choice_word_of_0_5_0_still_reads_as_its_value() {
        for (kind, path, typed, stored) in [
            ("bond", "kind", "Pelv 0v pe", "pelv_0v_pe"),
            ("bond", "kind", "Fe pe", "fe_pe"),
            ("page_item", "kind.graphic.dash", "Dash dot", "dash_dot"),
            ("representation", "anchor.slot", "Field of your own", "user_prop"),
            ("representation", "anchor", "Point of its own GRID", "named GRID"),
        ] {
            let ty = ew_api::output::field_catalogue(kind)
                .and_then(|c| c.iter().find(|s| s.path == path).map(|s| s.ty.clone()))
                .expect(path);
            assert_eq!(
                crate::properties::enum_word_of(kind, path, &ty, typed),
                stored,
                "{kind} {path}"
            );
        }
    }

    /// The label of a field the property grid, the collision dialog or a tool shows is its own `field-<kind>-<path>`
    /// text, else its last member's `field-word-<member>`, in en-GB and in nl-NL's own words (that every field has one
    /// is `no_field_of_any_kind_reaches_a_person_as_a_raw_key_or_value`); a key of an open set is humanised.
    #[test]
    fn a_field_label_reads_in_each_language() {
        assert_eq!(field_label("device", "function_text"), "Function text");
        assert_eq!(field_label("connection", "overrides.colour"), "Colour override");
        assert_eq!(field_label("function", "cps[1]"), "Connection point 2");
        assert_eq!(field_label("function", "cps"), "Connection points");
        // A field of the catalogue without a text shows as a key without a text does, never a name made of its path.
        assert_eq!(field_name("device", "no_such_member"), "?");
        assert_eq!(field_name("device", "function_text"), "Function text");
        // The humanised English labels written by hand.
        let members = [
            "pe",
            "pe_bond",
            "cpu",
            "sha256",
            "bom_basis",
            "idx",
            "ac_dc",
            "den",
            "parties",
            "termination",
        ];
        assert_eq!(
            members.map(|m| field_label("", m)),
            [
                "PE",
                "PE bond",
                "CPU",
                "SHA-256",
                "BOM basis",
                "Index",
                "AC/DC",
                "Grid step divisor",
                "Parties",
                "Termination"
            ]
        );
        assert!(set_locale("nl"));
        // The Dutch compounds and words.
        let members = [
            "wire_part",
            "symbol_cp",
            "xref_format",
            "bom_basis",
            "tag_case",
            "user_defined",
            "ours",
            "theirs",
            "git_tag",
            "den",
            "num",
            "potential",
        ];
        assert_eq!(
            members.map(|m| field_label("", m)),
            [
                "Draadartikel",
                "Symboolaansluitpunt",
                "Kruisverwijzingsnotatie",
                "Stuklijstbasis",
                "Kenmerk in hoofdletters",
                "Door de gebruiker gedefinieerd",
                "Onze versie",
                "Hun versie",
                "Git-tag",
                "Rasterdeler",
                "Rasterfactor",
                "Potentiaal"
            ]
        );
        assert_eq!(
            field_label("connection", "overrides.wire_part"),
            "Draadartikel overschreven"
        );
        assert_eq!(field_label("device", "function_text"), "Functietekst");
        assert_eq!(
            field_label("connection", "overrides.colour"),
            "Aderkleur overschreven"
        );
        assert_eq!(field_label("page", "section"), "Sectie");
        assert_eq!(field_label("function", "cps[1]"), "Aansluitpunt 2");
        // A part's technical data is an open set: a key it does not name keeps its humanised words.
        assert_eq!(field_label("part", "tech_data.rated_current"), "Rated current");
        assert!(set_locale("en"));
    }

    /// What reaches a person from the property grid of every record kind (the kinds of the schemas, so no kind and no
    /// field is listed here) is named in words of both languages: no field has the type JSON, no label is made from
    /// the field's path, every list has the singular that heads its items, and every reason a row is read-only is a
    /// keyed text.
    #[test]
    fn no_field_of_any_kind_reaches_a_person_as_a_raw_key_or_value() {
        use ew_api::output::{EditRoute, FieldReadOnly, FieldType};
        // A type holds JSON where any type inside it does: the walker gave up on a shape.
        fn json(ty: &FieldType) -> bool {
            match ty {
                FieldType::Json => true,
                FieldType::Optional(inner) | FieldType::List(inner) | FieldType::Map(inner) => json(inner),
                FieldType::Tuple(types) | FieldType::Either(types) => types.iter().any(json),
                FieldType::Group(nodes) => nodes.iter().any(|n| json(&n.ty)),
                FieldType::Variant(forms) => forms.iter().filter_map(|f| f.payload.as_ref()).any(json),
                _ => false,
            }
        }
        let mut named = BTreeSet::new();
        for kind in ew_api::output::catalogue_kinds().map(|k| k.name()) {
            for s in ew_api::output::field_catalogue(kind)
                .iter()
                .flat_map(|c| c.iter())
            {
                let field = format!("{kind} {}", s.path);
                if json(&s.ty) {
                    named.insert(format!("{field}: a JSON value"));
                }
                if field_label_texts(kind, &s.path).len() != 2 {
                    named.insert(format!("{field}: no label text in both languages"));
                }
                // A list's item is headed by the list's singular with its number, never by its plural.
                if let Some(list) = s.path.strip_suffix("[]")
                    && field_label_texts(kind, &format!("{list}[0]")).len() != 2
                {
                    named.insert(format!(
                        "{field}: no singular, in both languages, to head an item"
                    ));
                }
                let reason = match &s.route {
                    EditRoute::ReadOnly(FieldReadOnly::Narrowed { why }) => Some(why),
                    EditRoute::ReadOnly(FieldReadOnly::HumanOnly { step, .. }) => Some(step),
                    EditRoute::ReadOnly(FieldReadOnly::Command { action, .. }) => action.as_ref(),
                    _ => None,
                };
                if reason.is_some_and(|r| r.is_bare() || shipped_renders(r).len() != 2) {
                    named.insert(format!("{field}: a reason that is no keyed text"));
                }
            }
        }
        assert_eq!(named, BTreeSet::new());
    }

    /// One English word, two things: a fluid port's closure `plug` is a blanking plug ("Blindstop"), a clamp type's
    /// `plug` a plug-in clamp ("Stekker"); each by the path the field catalogue gives its field.
    #[test]
    fn a_closures_plug_and_a_clamps_plug_read_as_two_things() {
        let fields = catalogue_fields();
        let path = |kind: &str, end: &str| {
            fields
                .iter()
                .find(|(k, p, _)| k == kind && p.ends_with(end))
                .map(|(_, p, _)| p.clone())
                .unwrap_or_else(|| panic!("a {kind} field ending in {end}"))
        };
        let closure = path("function", "closure.kind");
        assert!(set_locale("nl"));
        let nl = field_choice_text("function", &closure, "plug");
        let clamp = choice_text("plug");
        assert!(set_locale("en"));
        assert_eq!(field_choice_text("function", &closure, "plug"), "Blanking plug");
        assert_eq!((nl.as_str(), clamp.as_str()), ("Blindstop", "Stekker"));
    }

    /// Every word of the format's enumerated fields and tagged values has its own `choice-<kind>-<path>-<value>` or its
    /// `choice-<value>` in en-GB and nl-NL, so that the Properties pane's choices and values read in the UI language;
    /// the words of a report kind are the report kind's names.
    #[test]
    fn every_enumerated_field_word_has_a_choice_text_in_both_languages() {
        /// The words of one field's own type: the payloads and the members of a group are fields of their own.
        fn words(t: &ew_api::output::FieldType, out: &mut BTreeSet<String>) {
            use ew_api::output::FieldType as F;
            match t {
                F::Enum { options } => out.extend(options.iter().cloned()),
                F::Optional(i) | F::List(i) | F::Map(i) => words(i, out),
                F::Tuple(items) | F::Either(items) => items.iter().for_each(|i| words(i, out)),
                F::Variant(forms) => out.extend(forms.iter().map(|f| f.name.clone())),
                _ => {}
            }
        }
        let mut all = BTreeSet::new();
        for (kind, path, ty) in catalogue_fields() {
            let mut own = BTreeSet::new();
            words(&ty, &mut own);
            all.extend(own.into_iter().map(|w| (kind.clone(), path.clone(), w)));
        }
        assert!(all.iter().any(|(_, _, w)| w == "l_plus"), "{all:?}");
        let report_kind = |w: &str| {
            ["en-GB", "nl-NL"]
                .iter()
                .all(|l| ew_api::report_kind_name(w, l).is_some())
        };
        let worded = |kind: &str, path: &str, w: &str| {
            let keys = field_choice_keys(kind, path, w);
            [en_gb(), nl_nl()]
                .iter()
                .all(|l| keys.iter().any(|k| l.texts.contains_key(k.as_str())))
        };
        let missing: BTreeSet<String> = all
            .iter()
            .filter(|(kind, path, w)| !worded(kind, path, w) && !report_kind(w))
            .map(|(kind, path, w)| format!("{kind} {path}: {w}"))
            .collect();
        assert_eq!(missing, BTreeSet::new());
        assert_eq!(
            ["l_plus", "tn_c_s", "multi_line"].map(choice_text),
            ["L+", "TN-C-S", "Multi-line"]
        );
        assert!(set_locale("nl"));
        assert_eq!(
            ["l_plus", "spare", "multi_line", "strip_segment", "end_clamp"].map(choice_text),
            [
                "L+",
                "Reserve",
                "Meerlijnschema",
                "Klemmenstrooksegment",
                "Eindsteun"
            ]
        );
        // One word, two meanings, each field its own words; the merge's sides take the values' words.
        let fields = [
            ("function", "role", "main"),
            ("device", "terminal.levels[0].role", "main"),
            ("device", "terminal.levels[1].role", "aux"),
            ("conflict", "side", "theirs"),
            ("conflict", "side", "ours"),
        ];
        assert_eq!(
            fields.map(|(k, p, v)| field_choice_text(k, p, v)),
            [
                "Hoofdfunctie",
                "Hoofdetage",
                "Hulpetage",
                "Hun versie",
                "Onze versie"
            ]
        );
        assert_eq!(choice_text("theirs"), "Hun versie");
        assert!(set_locale("en"));
        assert_eq!(
            fields.map(|(k, p, v)| field_choice_text(k, p, v)),
            ["Main", "Main level", "Auxiliary level", "Theirs", "Ours"]
        );
        // One English word for the accessory (16a §8 item 4).
        assert_eq!(
            [
                choice_text("end_clamp"),
                render(&ew_api::output::accessory_kind_word("end_clamp"))
            ],
            ["End bracket", "End bracket"]
        );
    }

    /// The form dialogs show doc 16a §8's words, never the raw parameter value.
    #[test]
    fn choice_text_gives_the_display_words() {
        assert_eq!(choice_text("multi_line"), "Multi-line");
        assert_eq!(choice_text("table_of_contents"), "Table of contents");
        assert_eq!(choice_text("location"), "Location");
        assert_eq!(choice_text("user_defined"), "User-defined");
        assert_eq!(choice_text("page_based"), "Page-based");
        assert_eq!(choice_text("project"), "Project");
        assert_eq!(choice_text(""), "");
        for value in crate::shell::PAGE_TYPES
            .iter()
            .chain(crate::shell::STRUCTURE_KINDS)
        {
            let text = choice_text(value);
            assert!(!text.contains('_'), "{value}: {text}");
            assert!(text.starts_with(|c: char| c.is_uppercase()), "{value}: {text}");
        }
    }

    /// `elapsed_text`: (name, last change, expected text) against `NOW`.
    #[test]
    fn elapsed_text_table() {
        let cases = [
            ("now", NOW, "just now"),
            ("just under a minute", NOW - 59_999, "just now"),
            ("one minute", NOW - 60_000, "1 minute ago"),
            ("minutes round down", NOW - 12 * 60_000 - 5, "12 minutes ago"),
            ("just under an hour", NOW - 3_599_999, "59 minutes ago"),
            ("one hour", NOW - 3_600_000, "1 hour ago"),
            ("hours round down", NOW - 5 * 3_600_000 - 1, "5 hours ago"),
            ("one day", NOW - 86_400_000, "1 day ago"),
            ("forty days", NOW - 40 * 86_400_000, "40 days ago"),
            ("since the epoch", 0, "20752 days ago"),
            // A last change in the future (clock skew) is never negative.
            ("a millisecond ahead", NOW + 1, "just now"),
            ("a day ahead", NOW + 86_400_000, "just now"),
        ];
        for (name, last, want) in cases {
            assert_eq!(elapsed_text(last, NOW), want, "case {name}");
        }
    }

    #[test]
    fn format_count_is_singular_for_one_and_plural_otherwise() {
        assert_eq!(
            format_count(count_key!("toast-recovered"), 1),
            "Recovered 1 change. Save to keep it."
        );
        assert_eq!(
            format_count(count_key!("toast-recovered"), 3),
            "Recovered 3 changes. Save to keep them."
        );
        assert_eq!(
            format_count(count_key!("toast-recovered"), 0),
            "Recovered 0 changes. Save to keep them."
        );
        assert_eq!(
            format_count(count_key!("marker-recovered"), 1),
            "Recovered 1 change from the journal"
        );
        assert_eq!(
            format_count(count_key!("marker-recovered"), 2),
            "Recovered 2 changes from the journal"
        );
    }

    #[test]
    fn placeholders_are_filled() {
        assert_eq!(format(key!("status-page"), &["103", "3", "36"]), "103 (3 of 36)");
        assert_eq!(
            format(key!("window-title"), &["J-E-2416.ew"]),
            "J-E-2416.ew - ElektraWatt"
        );
    }

    /// A text the program writes into the project in every shipped language takes its arguments in each: none is left
    /// as `{0}` (a panel layout page was titled "Cabinet layout {0}").
    #[test]
    fn a_shipped_text_renders_every_argument_in_both_languages() {
        let left = |s: &str| (0..ARGS.len()).any(|i| s.contains(&format!("{{{i}}}")));
        let values: Vec<ew_api::TextArg> = (0..ARGS.len()).map(|i| format!("v{i}").into()).collect();
        for (key, _) in texts().filter(|(_, t)| left(t)) {
            let map = shipped_render_map(&keyed(Key::run_time(key), values.clone()));
            for (tag, rendered) in map.as_object().expect("a map") {
                let rendered = rendered.as_str().expect("a text");
                assert!(!left(rendered), "{key} in {tag}: {rendered}");
            }
        }
    }

    /// Every shipped language's tag is a language tag, so that [`shipped_mltext_of`] leaves none out.
    #[test]
    fn every_shipped_tag_is_a_language_tag() {
        for (tag, _) in shipped() {
            assert!(tag.parse::<ew_api::symbols::LangTag>().is_ok(), "{tag}");
        }
        let text = shipped_mltext(&keyed(key!("layout-legend-title"), Vec::new()));
        assert_eq!(text.languages().count(), shipped().len());
    }

    /// A title the program stores for its pages to print keeps the placeholder the printing fills in, in each language:
    /// a legend's `{layout}` is the folio of its layout page.
    #[test]
    fn a_stored_title_keeps_its_printing_placeholder() {
        let title = shipped_render_map(&keyed(key!("layout-legend-title"), Vec::new()));
        assert_eq!(title["en-GB"], "Legend of layout {layout}");
        assert_eq!(title["nl-NL"], "Legenda bij layout {layout}");
    }

    #[test]
    fn field_labels_are_exact_or_humanised() {
        assert_eq!(field_label("device", "function_text"), "Function text");
        assert_eq!(field_label("device", "parts[0].part"), "Part");
        assert_eq!(field_label("device", "parts[1].qty"), "Quantity");
        assert_eq!(
            field_label("connection", "overrides.csa"),
            "Cross-section override"
        );
        assert_eq!(field_label("connection", "derived.csa"), "Cross-section");
        assert_eq!(field_label("device", "tag.counter"), "Tag counter");
        assert_eq!(field_label("project", "settings.checks"), "Checks");
        assert_eq!(field_label("device", "plc_module"), "PLC module");
        assert_eq!(
            field_label("device", "derived.structure.location"),
            "Effective location"
        );
        assert_eq!(field_label("device", "parts[1]"), "Part use 2");
        assert_eq!(field_label("device", "derived.cp[0]"), "Connection point 1");
        // words, not the field names cut short.
        assert_eq!(
            ["pos", "orient", "ptype"].map(|m| field_label("representation", m)),
            ["Position", "Orientation", "Potential type"]
        );
    }
}
