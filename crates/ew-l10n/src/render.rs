// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The one renderer over Fluent (architecture §18 point 4): a language's Fluent sources as one [`Language`], and a
//! message or one of its attributes formatted with its arguments. The window (`ew-viewmodel`'s `strings`) and the rule
//! messages (`ew-checks`' `messages`) build their languages here and keep their own fallback (a language, then en-GB,
//! then what each caller writes for a text that has none). Where the two rendered differently the difference is a
//! parameter of this module: the functions a pattern may call and whether Fluent's `NUMBER` is one of them
//! ([`Language::new`]), and whether a pattern that resolves with an error is still taken ([`OnError`]). Neither inserts
//! Unicode isolation marks around an argument: the arguments are tags and names in a project's own text, and the
//! marks would change the bytes a text prints. The pseudo-locale of the window's tests ([`pseudo`]) and the decimal
//! comma of a pattern's `DECIMAL` ([`decimal`]) are here too.

use std::borrow::Cow;

use ew_mltext::{LangTag, MlText};
use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use fluent_syntax::ast::Entry;

use crate::{Text, TextArg};

/// A function a pattern may call, by its name: `NAME($x)` gives `f(tag, x)` for a string `x`, with `tag` the tag of the
/// language that formats it; another value passes unchanged, and no argument gives none.
pub type Function = (&'static str, fn(&str, &str) -> String);

/// An argument of a pattern.
#[derive(Clone, Copy, Debug)]
pub enum Value<'a> {
    /// A string.
    Text(&'a str),
    /// A number written as text, for `NUMBER($x, type: "ordinal")`; a text that is no number stays a string.
    Number(&'a str),
}

/// What [`Language::format`] does with a pattern that resolves with an error (an argument it lacks, a function it does
/// not know).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OnError {
    /// The text Fluent writes, a missing argument as `{$name}`: the window.
    Keep,
    /// No text, so that the caller falls back: the rule messages.
    Miss,
}

/// One language's texts: its Fluent sources as one bundle.
pub struct Language {
    bundle: FluentBundle<FluentResource>,
    keys: Vec<String>,
    tag: String,
}

impl Language {
    /// The language `tag` (a BCP 47 tag; one that does not parse is the root language, which only plural rules
    /// read) from `sources`, in order: a source that does not parse still gives its entries that parse ([`parse_errors`]
    /// names what does not), and a key twice keeps the first. A pattern may call `functions`, and Fluent's `NUMBER` too
    /// when `builtins`.
    pub fn new<'s>(
        tag: &str,
        sources: impl IntoIterator<Item = &'s str>,
        functions: &[Function],
        builtins: bool,
    ) -> Language {
        let id: unic_langid::LanguageIdentifier = tag.parse().unwrap_or_default();
        let mut bundle = FluentBundle::new_concurrent(vec![id]);
        bundle.set_use_isolating(false);
        if builtins {
            let _ = bundle.add_builtins();
        }
        for (name, f) in functions {
            let (tag, f) = (tag.to_owned(), *f);
            let _ = bundle.add_function(name, move |positional, _| match positional.first() {
                Some(FluentValue::String(s)) => FluentValue::from(f(&tag, s)),
                Some(other) => other.clone(),
                None => FluentValue::None,
            });
        }
        let mut keys = Vec::new();
        for source in sources {
            let resource = FluentResource::try_new(source.to_owned()).unwrap_or_else(|(r, _)| r);
            keys.extend(resource.entries().filter_map(|e| match e {
                Entry::Message(m) => Some(m.id.name.to_owned()),
                _ => None,
            }));
            let _ = bundle.add_resource(resource);
        }
        Language {
            bundle,
            keys,
            tag: tag.to_owned(),
        }
    }

    /// The key of every message of its sources, in their order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.keys.iter().map(String::as_str)
    }

    /// Whether it has the message `key`.
    pub fn has_message(&self, key: &str) -> bool {
        self.bundle.has_message(key)
    }

    /// Whether the message `key` has a value (`attribute` `None`) or the attribute `attribute`.
    pub fn has(&self, key: &str, attribute: Option<&str>) -> bool {
        let Some(message) = self.bundle.get_message(key) else {
            return false;
        };
        match attribute {
            None => message.value().is_some(),
            Some(name) => message.get_attribute(name).is_some(),
        }
    }

    /// The value of the message `key` (`attribute` `None`) or its attribute `attribute`, formatted with `args`; `None`
    /// when it has none, or by `on_error` when the pattern resolves with an error.
    pub fn format(
        &self,
        key: &str,
        attribute: Option<&str>,
        args: &[(&str, Value<'_>)],
        on_error: OnError,
    ) -> Option<String> {
        let message = self.bundle.get_message(key)?;
        let pattern = match attribute {
            None => message.value()?,
            Some(name) => message.get_attribute(name)?.value(),
        };
        let mut fluent_args = FluentArgs::with_capacity(args.len());
        for (name, value) in args {
            match value {
                // A sentence given as an argument: its full stop is marked, so that the pattern's own does not double it.
                Value::Text(s) => match s.strip_suffix('.') {
                    Some(open) if !open.ends_with('.') => {
                        fluent_args.set(*name, format!("{open}{CLOSING_STOP}"));
                    }
                    _ => fluent_args.set(*name, *s),
                },
                Value::Number(s) => fluent_args.set(*name, FluentValue::try_number(s)),
            }
        }
        let mut errors = Vec::new();
        let text = self
            .bundle
            .format_pattern(pattern, Some(&fluent_args), &mut errors);
        (on_error == OnError::Keep || errors.is_empty()).then(|| one_stop(&text))
    }

    /// `text` formatted: the value of its key with its arguments, the positional ones as `$p0`, `$p1`, … and the named
    /// ones by their names; an argument that is a text, or a list of them, is formatted in this language first. `None`
    /// when the key has no value here, or by `on_error` when a pattern resolves with an error (with [`OnError::Keep`] an
    /// argument that is a text without a value here is written as its English).
    pub fn text(&self, text: &Text, on_error: OnError) -> Option<String> {
        self.text_with(text, on_error, &|_| None)
    }

    /// [`Language::text`], with the words `own` gives for an argument that is a text in place of that text's pattern:
    /// a front end's own words for a key whose argument it names in its own terms (a JSON Pointer as a field's label).
    pub fn text_with(
        &self,
        text: &Text,
        on_error: OnError,
        own: &dyn Fn(&Text) -> Option<String>,
    ) -> Option<String> {
        if text.is_bare() {
            return self.words(text.args().first()?, on_error, own);
        }
        let mut owned: Vec<(Cow<'_, str>, Formatted)> = Vec::new();
        for (i, arg) in text.args().iter().enumerate() {
            owned.push((Cow::Owned(format!("p{i}")), self.arg(arg, on_error, own)?));
        }
        for (name, arg) in text.named() {
            owned.push((Cow::Borrowed(*name), self.arg(arg, on_error, own)?));
        }
        let args: Vec<(&str, Value<'_>)> = owned
            .iter()
            .map(|(name, value)| match value {
                Formatted::Words(s) => (name.as_ref(), Value::Text(s)),
                Formatted::Number(s) => (name.as_ref(), Value::Number(s)),
            })
            .collect();
        self.format(text.key(), None, &args, on_error)
    }

    /// An argument of a text as its pattern reads it.
    fn arg(
        &self,
        arg: &TextArg,
        on_error: OnError,
        own: &dyn Fn(&Text) -> Option<String>,
    ) -> Option<Formatted> {
        Some(match arg {
            TextArg::Number(n) => Formatted::Number(n.to_string()),
            other => Formatted::Words(self.words(other, on_error, own)?),
        })
    }

    /// An argument in words: a value as it is, a number in digits, a text (by `own` where it has words for it) and
    /// each item of a list in this language.
    fn words(
        &self,
        arg: &TextArg,
        on_error: OnError,
        own: &dyn Fn(&Text) -> Option<String>,
    ) -> Option<String> {
        let text = |t: &Text| match (own(t).or_else(|| self.text_with(t, on_error, own)), on_error) {
            (Some(s), _) => Some(s),
            (None, OnError::Keep) => Some(t.english()),
            (None, OnError::Miss) => None,
        };
        match arg {
            TextArg::Plain(s) => Some(s.clone()),
            TextArg::Measured(s) => Some(decimal(&self.tag, s)),
            TextArg::Number(n) => Some(n.to_string()),
            TextArg::Size(n) => Some(size_words(&self.tag, *n)),
            TextArg::Count(n) => Some(count_words(*n)),
            TextArg::Ratio(n) => Some(ratio_words(*n)),
            TextArg::Ml(m) => Some(crate::in_language(m, &self.tag)),
            TextArg::Text(t) => text(t),
            TextArg::List(list) => {
                let n = list.items.len();
                let mut out = String::new();
                for (i, item) in list.items.iter().enumerate() {
                    if i > 0 {
                        let join = text(if i + 1 == n { &list.last } else { &list.between })?;
                        // As [`crate::listed`]: an item that is a sentence takes no semicolon after its full stop.
                        let after = join.strip_prefix(';').filter(|_| out.ends_with('.'));
                        out.push_str(after.unwrap_or(&join));
                    }
                    out.push_str(&self.words(item, on_error, own)?);
                }
                Some(out)
            }
        }
    }
}

/// Stands in a formatted pattern for the full stop that closes an argument.
const CLOSING_STOP: char = '\u{E000}';

/// `text` with each [`CLOSING_STOP`] written as the full stop it stands for, or left out where the pattern's own full
/// stop follows it and ends a sentence there (not the dot of a file name).
fn one_stop(text: &str) -> String {
    let mut parts = text.split(CLOSING_STOP);
    let mut said = parts.next().unwrap_or_default().to_owned();
    for rest in parts {
        let doubled = rest
            .strip_prefix('.')
            .is_some_and(|after| !after.starts_with(char::is_alphanumeric));
        if !doubled {
            said.push('.');
        }
        said.push_str(rest);
    }
    said
}

/// An argument of a text, formatted for its pattern.
enum Formatted {
    /// Words, a string to the pattern.
    Words(String),
    /// A number written as text, a number to the pattern.
    Number(String),
}

/// The language every crate's text files hold every key in, and the one a text falls back to.
pub const DEFAULT_LANGUAGE: &str = "en-GB";

/// The tag of `shipped` (the languages of a catalogue, in its order) that a reader of `tag` is given: `tag` itself, else
/// the first shipped tag of the same primary language (`nl` and `nl-BE` take `nl-NL`, `en-US` takes `en-GB`), else
/// [`DEFAULT_LANGUAGE`]; a reader without a language takes [`DEFAULT_LANGUAGE`]. The lists choose so; the window and the
/// rule messages take a language by its exact tag.
pub fn language_for<'a>(tag: Option<&ew_mltext::LangTag>, shipped: &[&'a str]) -> &'a str {
    let Some(tag) = tag else {
        return DEFAULT_LANGUAGE;
    };
    let parsed = |s: &&str| s.parse::<ew_mltext::LangTag>().ok();
    shipped
        .iter()
        .find(|s| parsed(s).as_ref() == Some(tag))
        .or_else(|| {
            shipped
                .iter()
                .find(|s| parsed(s).is_some_and(|s| s.language().eq_ignore_ascii_case(tag.language())))
        })
        .copied()
        .unwrap_or(DEFAULT_LANGUAGE)
}

/// The languages of a crate's text files, each its sources as one bundle, built once: the one catalogue a crate
/// renders its texts with (`texts!` gives each crate a `catalogue()` over its `SOURCES`). Its two forms of a text
/// differ in what they do where a language cannot say it: [`Catalogue::text_or_english`] (a page, a list, a print)
/// falls back to en-GB and then to the English of the key table, [`Catalogue::text_kept`] (the derivation's words)
/// keeps what Fluent writes and falls back to the English.
pub struct Catalogue {
    languages: Vec<(&'static str, Language)>,
}

impl Catalogue {
    /// The catalogue of `sources`, lists of `(language, source)` (a crate's `SOURCES`, another crate's after it whose
    /// patterns it calls), its languages in the order they first appear; each language's patterns may call `functions`,
    /// and Fluent's `NUMBER` too when `builtins`.
    pub fn new(
        sources: &[&[(&'static str, &'static str)]],
        functions: &[Function],
        builtins: bool,
    ) -> Catalogue {
        let mut tags: Vec<&'static str> = Vec::new();
        for (tag, _) in sources.iter().flat_map(|s| s.iter()) {
            if !tags.contains(tag) {
                tags.push(tag);
            }
        }
        let languages = tags
            .into_iter()
            .map(|tag| {
                let of_tag = sources
                    .iter()
                    .flat_map(|s| s.iter())
                    .filter(|(l, _)| *l == tag)
                    .map(|(_, s)| *s);
                (tag, Language::new(tag, of_tag, functions, builtins))
            })
            .collect();
        Catalogue { languages }
    }

    /// Its languages' tags, in order.
    pub fn tags(&self) -> Vec<&'static str> {
        self.languages.iter().map(|(tag, _)| *tag).collect()
    }

    /// The language `tag` (in any case).
    pub fn language(&self, tag: &str) -> Option<&Language> {
        self.languages
            .iter()
            .find(|(l, _)| l.eq_ignore_ascii_case(tag))
            .map(|(_, language)| language)
    }

    /// Whether its en-GB files hold the message `key`.
    fn holds(&self, key: &str) -> bool {
        self.language(DEFAULT_LANGUAGE)
            .is_some_and(|l| l.has_message(key))
    }

    /// The catalogue that renders `t` in place of this one: its home ([`Text::home`]) when this catalogue does not
    /// hold its key, so that a word of another crate prints in the reader's language wherever it is printed.
    fn elsewhere(&self, t: &Text) -> Option<&'static Catalogue> {
        t.home()
            .filter(|home| !std::ptr::eq(*home, self) && !t.is_bare() && !self.holds(t.key()))
    }

    /// `t` in the language `tag` with `on_error`, a nested text whose key this catalogue does not hold rendered by its
    /// home in `tag` by `home_form`.
    fn in_language(
        &self,
        t: &Text,
        tag: &str,
        on_error: OnError,
        home_form: fn(&Catalogue, &Text, &str) -> String,
    ) -> Option<String> {
        let own = |n: &Text| self.elsewhere(n).map(|home| home_form(home, n, tag));
        self.language(tag)?.text_with(t, on_error, &own)
    }

    /// `t` in the language `tag`: its pattern there where it resolves, else en-GB's, else its English as the key
    /// table holds it. A text whose key this catalogue does not hold, and an argument that is such a text, is rendered
    /// by its home ([`Text::home`]).
    pub fn text_or_english(&self, t: &Text, tag: &str) -> String {
        if let Some(home) = self.elsewhere(t) {
            return home.text_or_english(t, tag);
        }
        let lookup = |tag: &str| self.in_language(t, tag, OnError::Miss, Catalogue::text_or_english);
        lookup(tag)
            .or_else(|| lookup(DEFAULT_LANGUAGE))
            .unwrap_or_else(|| t.english())
    }

    /// [`Catalogue::text_or_english`] in the language a page, a list or a print prints for `lang` ([`language_for`]
    /// over its languages: the tag, else its primary language, else en-GB; en-GB without a language).
    pub fn text_for(&self, t: &Text, lang: Option<&LangTag>) -> String {
        self.text_or_english(t, language_for(lang, &self.tags()))
    }

    /// `t` in the language `tag`, a pattern that resolves with an error as Fluent writes it; else its English. A text
    /// of another crate's, and an argument that is one, is rendered by its home as [`Catalogue::text_or_english`] does.
    pub fn text_kept(&self, t: &Text, tag: &str) -> String {
        if let Some(home) = self.elsewhere(t) {
            return home.text_kept(t, tag);
        }
        self.in_language(t, tag, OnError::Keep, Catalogue::text_kept)
            .unwrap_or_else(|| t.english())
    }

    /// `t` in every language of the catalogue, each by [`Catalogue::text_or_english`]: a word of the program as a row
    /// set carries it.
    pub fn in_languages(&self, t: &Text) -> MlText {
        MlText::from_langs(
            self.tags()
                .into_iter()
                .filter_map(|tag| Some((tag.parse().ok()?, self.text_or_english(t, tag)))),
        )
    }

    /// `t` in every language of the catalogue, each by [`Catalogue::text_kept`].
    pub fn in_languages_kept(&self, t: &Text) -> MlText {
        MlText::from_langs(
            self.tags()
                .into_iter()
                .filter_map(|tag| Some((tag.parse().ok()?, self.text_kept(t, tag)))),
        )
    }
}

/// The parse errors of the Fluent source `source` (empty when it parses): for the tests.
pub fn parse_errors(source: &str) -> Vec<String> {
    match FluentResource::try_new(source.to_owned()) {
        Ok(_) => Vec::new(),
        Err((_, errors)) => errors.iter().map(|e| format!("{e:?}")).collect(),
    }
}

/// The languages that write a decimal comma (`1,5 mm²`), by primary language: the one list of them.
const DECIMAL_COMMA: &[&str] = &[
    "nl", "de", "fr", "it", "es", "pt", "da", "sv", "nb", "fi", "pl", "cs",
];

/// Whether the language `tag` (a BCP 47 tag, or its primary language) writes a decimal comma.
pub fn writes_decimal_comma(tag: &str) -> bool {
    let language = tag.split('-').next().unwrap_or(tag);
    DECIMAL_COMMA.iter().any(|l| l.eq_ignore_ascii_case(language))
}

/// `text` with each decimal point between two digits written as the language `tag` writes it: the function `DECIMAL` of
/// a rule's pattern, which wraps an argument that holds a measured value (`1.5 mm²` is `1,5 mm²` in nl-NL).
pub fn decimal(tag: &str, text: &str) -> String {
    if writes_decimal_comma(tag) {
        decimal_with_comma(text)
    } else {
        text.to_owned()
    }
}

/// `bytes` as a person reads a size in the language `tag`, **the one form of a size**: below a KiB in bytes ("512 B"),
/// else in the largest binary unit it reaches, whole where it is whole and to one decimal otherwise ("32 MiB",
/// "1.5 GiB", "1,5 GiB" in a language that writes a decimal comma). The unit stands after a no-break space.
pub fn size_words(tag: &str, bytes: u64) -> String {
    const UNITS: [&str; 5] = ["KiB", "MiB", "GiB", "TiB", "PiB"];
    if bytes < 1024 {
        return format!("{bytes}\u{a0}B");
    }
    // A size has far fewer significant digits than an f64 holds; the cast's rounding cannot show in one decimal.
    #[allow(clippy::cast_precision_loss)]
    let mut value = bytes as f64 / 1024.0;
    let mut unit = 0;
    // 1023.96 KiB reads as 1 MiB, not as 1024 KiB.
    while (value * 10.0).round() / 10.0 >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    let tenths = (value * 10.0).round() / 10.0;
    let digits = if tenths.fract() == 0.0 {
        format!("{tenths:.0}")
    } else {
        format!("{tenths:.1}")
    };
    format!("{}\u{a0}{}", decimal(tag, &digits), UNITS[unit])
}

/// `n` as a person reads a count, **the one form of a count**: from 10 000 on, its thousands set apart by a no-break
/// space ("20 000", "1 500 000"), as both shipped languages may write it; below, its digits ("4096").
pub fn count_words(n: u64) -> String {
    let digits = n.to_string();
    if n < 10_000 {
        return digits;
    }
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push('\u{a0}');
        }
        out.push(c);
    }
    out
}

/// `n` to one as a person reads a ratio, **the one form of a ratio**, in every language: the count ([`count_words`]), a
/// colon between no-break spaces and the one ("200 : 1", "20 000 : 1"), so that it never reads as a bare number.
pub fn ratio_words(n: u64) -> String {
    format!("{}\u{a0}:\u{a0}1", count_words(n))
}

/// `text` with each decimal point between two digits written as a comma (`1.5 mm²` is `1,5 mm²`): what [`decimal`]
/// writes in a language that writes a decimal comma, and a message of a project that sets the comma in every language.
pub fn decimal_with_comma(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    chars
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let digit = |j: Option<usize>| j.and_then(|j| chars.get(j)).is_some_and(char::is_ascii_digit);
            if *c == '.' && digit(i.checked_sub(1)) && digit(Some(i + 1)) {
                ','
            } else {
                *c
            }
        })
        .collect()
}

/// `text` in the pseudo-locale of the window's tests: every letter accented, padded by 35 % of its length (rounded up)
/// and bracketed with `⟦ ⟧`; the arguments `{0}` … `{9}` stay as they are.
pub fn pseudo(text: &str) -> String {
    const FROM: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    const TO: &str = "áƀçďéƒĝĥíĵķĺɱñóþǫŕšţúṽŵẋýžÁƁÇĎÉƑĜĤÍĴĶĹṀÑÓÞǪŔŠŢÚṼŴẊÝŽ";
    let mut out = String::from('⟦');
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        // An argument `{0}` … `{9}` stays as it is.
        let bytes = rest.as_bytes();
        if c == '{' && bytes.len() >= 3 && bytes[1].is_ascii_digit() && bytes[2] == b'}' {
            out.push_str(&rest[..3]);
            rest = &rest[3..];
            continue;
        }
        match FROM.find(c) {
            Some(i) => out.extend(TO.chars().nth(i)),
            None => out.push(c),
        }
        rest = &rest[c.len_utf8()..];
    }
    let pad = (text.chars().count() * 35).div_ceil(100);
    out.extend(std::iter::repeat_n('~', pad));
    out.push('⟧');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::List;

    /// A size reads in its unit, whole or to one decimal in the reader's decimal mark; a count sets its thousands apart;
    /// a ratio is a count to one.
    #[test]
    fn a_size_and_a_count_read_as_a_person_writes_them() {
        let nb = |s: &str| s.replace(' ', "\u{a0}");
        assert_eq!(size_words("en-GB", 512), nb("512 B"));
        assert_eq!(size_words("en-GB", 32 << 20), nb("32 MiB"));
        assert_eq!(size_words("en-GB", 3 << 29), nb("1.5 GiB"));
        assert_eq!(size_words("nl-NL", 3 << 29), nb("1,5 GiB"));
        assert_eq!(size_words("en-GB", (1 << 20) - 1), nb("1 MiB"));
        assert_eq!(count_words(4096), "4096");
        assert_eq!(count_words(20_000), nb("20 000"));
        assert_eq!(count_words(1_500_000), nb("1 500 000"));
        assert_eq!(ratio_words(200), nb("200 : 1"));
        assert_eq!(ratio_words(20_000), nb("20 000 : 1"));
    }

    /// A sentence given as an argument keeps its stop, and the pattern's stop after it is not written twice; the dot
    /// of a file name and an ellipsis stay.
    #[test]
    fn an_arguments_full_stop_is_not_doubled() {
        let source = "glued = Cannot read it: { $p0 }.\nopen = { $p0 } Try { $p0 }.ew again";
        let language = Language::new("en-GB", [source], &[], false);
        let said = |key, p0| language.format(key, None, &[("p0", Value::Text(p0))], OnError::Miss);
        for (p0, glued) in [
            ("It is locked.", "Cannot read it: It is locked."),
            ("it is locked", "Cannot read it: it is locked."),
            ("Wait...", "Cannot read it: Wait...."),
        ] {
            assert_eq!(said("glued", p0).as_deref(), Some(glued));
        }
        assert_eq!(said("open", "V1.").as_deref(), Some("V1. Try V1..ew again"));
        let between = || Text::bare("; ");
        let items = ["It is set.", "it is used", "it stays"].map(TextArg::from);
        let list = Text::bare(List::new(items.to_vec(), between(), between()));
        assert_eq!(
            language.text(&list, OnError::Miss).as_deref(),
            Some("It is set. it is used; it stays")
        );
        assert_eq!(list.english(), "It is set. it is used; it stays");
    }

    /// A reader's tag takes its own language, else the first of its primary language, else en-GB.
    #[test]
    fn a_reader_takes_the_tag_else_its_language_else_english() {
        let shipped = ["en-GB", "nl-NL"];
        let pick = |tag: &str| language_for(tag.parse().ok().as_ref(), &shipped);
        assert_eq!(pick("nl-NL"), "nl-NL");
        assert_eq!(pick("nl"), "nl-NL");
        assert_eq!(pick("nl-BE"), "nl-NL");
        assert_eq!(pick("en-US"), "en-GB");
        assert_eq!(pick("de-DE"), "en-GB");
        assert_eq!(language_for(None, &shipped), "en-GB");
    }

    /// A text with named arguments, a number, a nested text and a list renders each in the language: the list by its
    /// joining rule, the number for an ordinal; a nested key the language lacks fails with `Miss` and is written in
    /// English with `Keep`.
    #[test]
    fn a_text_renders_its_arguments_in_the_language() {
        let nl = Language::new(
            "nl-NL",
            [
                "msg = { $who } heeft { $items } op de { NUMBER($nth, type: \"ordinal\") ->\n    [one] {$nth}ste\n   *[other] {$nth}e\n} plaats\nword = apparaat\ncomma = {\", \"}\nand = {\" en \"}\n",
            ],
            &[],
            true,
        );
        let word = |key| Text::checked_by_macro(key, "device", None, Vec::new());
        let sep = |key, english| Text::checked_by_macro(key, english, None, Vec::new());
        let items = List::new(
            vec!["-K1".into(), word("word").into(), "-K3".into()],
            sep("comma", ", "),
            sep("and", " and "),
        );
        let text = Text::checked_by_macro("msg", "?", None, Vec::new())
            .with("who", word("word"))
            .with("items", items.clone())
            .with("nth", TextArg::Number(3));
        assert_eq!(
            nl.text(&text, OnError::Miss).as_deref(),
            Some("apparaat heeft -K1, apparaat en -K3 op de 3e plaats")
        );
        assert_eq!(TextArg::List(items).english(), "-K1, device and -K3");
        let missing = text.with("who", word("no-such-word"));
        assert_eq!(nl.text(&missing, OnError::Miss), None);
        assert!(
            nl.text(&missing, OnError::Keep)
                .is_some_and(|s| s.starts_with("device heeft"))
        );
    }

    /// The catalogue of a crate that owns the key `set-word`, in English and Dutch.
    fn home() -> &'static Catalogue {
        static HOME: std::sync::OnceLock<Catalogue> = std::sync::OnceLock::new();
        HOME.get_or_init(|| {
            Catalogue::new(
                &[&[
                    ("en-GB", "set-word = Wire markers\n"),
                    ("nl-NL", "set-word = Draadmerkers\n"),
                ]],
                &[],
                false,
            )
        })
    }

    /// A text of another crate's printed through a catalogue that lacks its key, alone or as an argument, is in the
    /// reader's language by its home: it does not fall back to English unseen. A text without a home still does.
    #[test]
    fn a_text_of_another_crate_is_rendered_by_its_home() {
        let printer = Catalogue::new(
            &[&[
                ("en-GB", "for-word = For { $p0 }\n"),
                ("nl-NL", "for-word = Voor { $p0 }\n"),
            ]],
            &[],
            false,
        );
        let set = Text::checked_by_macro("set-word", "Wire markers", Some(home), Vec::new());
        let for_set = |set: Text| Text::checked_by_macro("for-word", "For {0}", None, vec![set.into()]);
        assert_eq!(printer.text_or_english(&set, "nl-NL"), "Draadmerkers");
        assert_eq!(printer.text_kept(&set, "nl-NL"), "Draadmerkers");
        assert_eq!(
            printer.text_or_english(&for_set(set.clone()), "nl-NL"),
            "Voor Draadmerkers"
        );
        assert_eq!(
            printer.text_kept(&for_set(set.clone()), "nl-NL"),
            "Voor Draadmerkers"
        );
        assert_eq!(
            printer.text_or_english(&for_set(set.clone()), "en-GB"),
            "For Wire markers"
        );
        let homeless = Text::checked_by_macro("set-word", "Wire markers", None, Vec::new());
        assert_eq!(
            printer.text_or_english(&for_set(homeless), "nl-NL"),
            "For Wire markers"
        );
    }
}
