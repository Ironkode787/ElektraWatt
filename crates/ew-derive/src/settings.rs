// SPDX-FileCopyrightText: 2026 The ElektraWatt contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Project settings members as queries: `settings_member(name)` (ARCH §6.4, ADR-0002 amendment 4).
//!
//! The project row carries one revision stamp. A query that read it directly would be invalidated by every
//! edit of the row, a colour-profile edit included. `settings_member(m)` is one projection memo per member
//! over that stamp: an edit of the row re-executes the few member memos, and each member that did not change
//! cuts off, so its readers stay valid. No stamp is added to `ew-model` (ADR-0001 is not amended).
//!
//! Readers take a member through [`member`], which reads it as a value part (`Q::get_value_part`): a commit
//! that marks the member memo does not mark its readers; only a member whose value changed reaches them.

use std::sync::Arc;

use ew_schema::{EffectiveStyle, IpPairing};
use serde_json::Value;

use crate::Q;
use crate::query::{Policy, Query};

/// A settings member a derivation reads.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Member {
    /// `ProjectSettings.ip_pairing` (typed).
    IpPairing,
    /// `colour_profile` (a provisional member of `ProjectSettings.extra`, doc 03 §5.1).
    ColourProfile,
    /// `size_profile` (provisional, `extra`).
    SizeProfile,
    /// `numbering` (provisional, `extra`).
    Numbering,
    /// `frames` (provisional, `extra`).
    Frames,
    /// `xref_format` (provisional, `extra`).
    XrefFormat,
    /// The pinned derivation profile key, `Project.derivation_profile` (ADR-0003).
    DerivationProfile,
    /// `ProjectSettings.text_styles` (typed; ADR-0032): the overrides of the built-in text-style table.
    TextStyles,
    /// `ProjectSettings.process_tag_scheme` (typed; FR-PLC-049): the regular expression a process tag matches.
    ProcessTagScheme,
    /// `ProjectSettings.fluid` (typed; doc 11 §2.4, §5.4): the default tube and the line-tag scheme.
    Fluid,
}

impl Member {
    /// The member's name as stored (the key in `ProjectSettings.extra` for the provisional members).
    pub fn name(self) -> &'static str {
        match self {
            Member::IpPairing => "ip_pairing",
            Member::ColourProfile => "colour_profile",
            Member::SizeProfile => "size_profile",
            Member::Numbering => "numbering",
            Member::Frames => "frames",
            Member::XrefFormat => "xref_format",
            Member::DerivationProfile => "derivation_profile",
            Member::TextStyles => "text_styles",
            Member::ProcessTagScheme => "process_tag_scheme",
            Member::Fluid => "fluid",
        }
    }

    /// Every member, in declaration order.
    pub const ALL: [Member; 10] = [
        Member::IpPairing,
        Member::ColourProfile,
        Member::SizeProfile,
        Member::Numbering,
        Member::Frames,
        Member::XrefFormat,
        Member::DerivationProfile,
        Member::TextStyles,
        Member::ProcessTagScheme,
        Member::Fluid,
    ];

    /// The member stored under `name` ([`Member::name`]).
    pub fn from_name(name: &str) -> Option<Member> {
        Member::ALL.into_iter().find(|m| m.name() == name)
    }
}

/// Checks a value for a settings member with the parser its derivations read it with, so that a command
/// can refuse what the derivation would pass over with its default: `Err` carries what is wrong (or, for
/// `ip_pairing`, the record type's error).
///
/// Checked:
/// - `numbering` ([`crate::NumberingSettings`]): `default` must name one of `schemes` (otherwise the
///   profile's scheme applies silently); every format must use only the known tokens
///   (an unknown one prints into tags); every scheme must be one that `device_tag` applies (the
///   rule of [`scheme_issue`](crate::tag): counter scope `"page"` and formats with `{page}`,
///   `{letter}` and `{counter}`); every format must make tags the check accepts as designations
///   ([`crate::format_issue`]);
/// - `xref_format`: the `XrefFormat` shape, its `structure` and `same_page` values, and only known tokens in
///   `ip`, `aux_to_main` and `main_to_aux`;
/// - `colour_profile` and `size_profile`: their `rows` there (a profile without them would be read as empty);
///   every colour code an IEC 60757 code or a company code that the profile's `codes` declare on an IEC 60757 base;
///   every cross-section a positive number (mm², AWG or kcmil);
/// - `ip_pairing`: its shape;
/// - `text_styles`: [`ew_schema::check_text_styles`] (identifier keys, sizes of 0.5 … 50 mm, known weights);
/// - `process_tag_scheme`: a text that compiles as a regular expression ([`crate::plc::process_tag_scheme`]).
/// - `fluid`: its shape (`ew_schema::FluidSettings`); the tube values are checked by the command (FI-05).
///
/// `frames` and `derivation_profile` have no checker here and are refused with an issue saying so.
pub fn check_member(member: Member, value: &Value) -> Result<(), SettingsIssue> {
    match member {
        Member::Numbering => {
            let settings = serde_json::from_value::<crate::profile::NumberingSettings>(value.clone())
                .map_err(SettingsIssue::Serde)?;
            // A default that names no scheme falls back to the profile's scheme.
            if !settings.schemes.iter().any(|s| s.key == settings.default) {
                return Err(SettingsIssue::NoDefaultScheme(settings.default));
            }
            for scheme in &settings.schemes {
                let formats = std::iter::once(&scheme.format).chain(scheme.rules.iter().map(|r| &r.format));
                for f in formats {
                    if let Some(token) = crate::tag::unknown_numbering_token(f) {
                        return Err(SettingsIssue::UnknownSchemeToken {
                            scheme: scheme.key.clone(),
                            format: f.clone(),
                            token: token.to_owned(),
                        });
                    }
                }
                if let Some(issue) = crate::tag::scheme_issue(scheme) {
                    return Err(SettingsIssue::SchemeNotApplied {
                        scheme: scheme.key.clone(),
                        issue,
                    });
                }
                let formats = std::iter::once(&scheme.format).chain(scheme.rules.iter().map(|r| &r.format));
                for f in formats {
                    if let Some(crate::FormatIssue::NotDesignation { sample }) = crate::format_issue(f) {
                        return Err(SettingsIssue::FormatNotDesignation {
                            scheme: scheme.key.clone(),
                            format: f.clone(),
                            sample,
                        });
                    }
                }
            }
            Ok(())
        }
        Member::XrefFormat => crate::xref::check_format_member(value),
        Member::ColourProfile | Member::SizeProfile => crate::wire_profile::check_member(member, value),
        Member::IpPairing => serde_json::from_value::<IpPairing>(value.clone())
            .map(drop)
            .map_err(SettingsIssue::Serde),
        Member::TextStyles => ew_schema::check_text_styles(value)
            .map(drop)
            .map_err(SettingsIssue::TextStyles),
        Member::ProcessTagScheme => match value.as_str() {
            Some(text) => crate::plc::process_tag_scheme(text)
                .map(drop)
                .map_err(SettingsIssue::SchemeRegex),
            None => Err(SettingsIssue::SchemeNotText),
        },
        Member::Fluid => serde_json::from_value::<ew_schema::FluidSettings>(value.clone())
            .map(drop)
            .map_err(SettingsIssue::Serde),
        Member::Frames | Member::DerivationProfile => Err(SettingsIssue::NoChecker(member)),
    }
}

/// Why [`check_member`] refuses a value: the facts, which the commands word.
#[derive(Debug)]
pub enum SettingsIssue {
    /// The value does not read as the member's type: serde's error.
    Serde(serde_json::Error),
    /// `numbering`: `default` names no scheme of `schemes`.
    NoDefaultScheme(String),
    /// `numbering`: a scheme's format has a token that would print into tags.
    UnknownSchemeToken {
        /// The scheme's key.
        scheme: String,
        /// The format.
        format: String,
        /// The unknown token.
        token: String,
    },
    /// `numbering`: a scheme `device_tag` would not apply.
    SchemeNotApplied {
        /// The scheme's key.
        scheme: String,
        /// Why it would not be applied.
        issue: crate::note::SchemeIssue,
    },
    /// `numbering`: a scheme's format makes tags that are no designation the check accepts
    /// ([`crate::FormatIssue::NotDesignation`]).
    FormatNotDesignation {
        /// The scheme's key.
        scheme: String,
        /// The format.
        format: String,
        /// A tag it makes.
        sample: String,
    },
    /// `xref_format`: the value does not read as an xref format (serde's error).
    NotXrefFormat(serde_json::Error),
    /// `xref_format`: `structure` is neither `when_different` nor `always`.
    XrefStructure(String),
    /// `xref_format`: `same_page` is neither `full` nor `zone_only`.
    XrefSamePage(String),
    /// `xref_format`: a format member has a token that would print as text.
    UnknownXrefToken {
        /// The member (`ip`, `aux_to_main`, `main_to_aux`).
        member: &'static str,
        /// The format.
        format: String,
        /// The unknown token.
        token: String,
    },
    /// `size_profile`: a row's cross-section is not a positive number.
    NotPositiveSize {
        /// The row's index.
        row: usize,
        /// The cross-section as JSON.
        csa: String,
    },
    /// `colour_profile`: `codes` is not a list.
    CodesNotList,
    /// `colour_profile`: a declaration has no `code` text.
    CodeWithoutText {
        /// The declaration's index.
        index: usize,
    },
    /// `colour_profile`: a declared code is an IEC 60757 code.
    CodeIsIec {
        /// The declaration's index.
        index: usize,
        /// The code.
        code: String,
    },
    /// `colour_profile`: a company code without an IEC 60757 `base`.
    CodeWithoutBase {
        /// The declaration's index.
        index: usize,
        /// The code.
        code: String,
    },
    /// `colour_profile`: a row's company code is not declared in `codes`.
    UndeclaredCode {
        /// The row's index.
        row: usize,
        /// The code.
        code: String,
    },
    /// `colour_profile`: a row's code is a foreign colour code.
    ForeignCode {
        /// The row's index.
        row: usize,
        /// The code.
        code: String,
    },
    /// `colour_profile`: a row's value is no colour code.
    NotColourCode {
        /// The row's index.
        row: usize,
        /// The value as it reads.
        value: String,
    },
    /// `text_styles`: the text styles' validator refuses it.
    TextStyles(ew_schema::TextStyleError),
    /// `process_tag_scheme`: the value is not a text.
    SchemeNotText,
    /// `process_tag_scheme`: the text does not compile as a regular expression (the engine's reason).
    SchemeRegex(String),
    /// `frames` and `derivation_profile`: no checker.
    NoChecker(Member),
}

/// The company colour codes that [`check_member`] accepts for the `colour_profile` value `colour_profile`, as
/// `(code, base IEC 60757 code)` in the order the profile's `codes` declare them (doc 08 §4.5: `("DBU", "BU")`);
/// empty for a value [`check_member`] would refuse, and for a profile that declares none (the
/// property grid's colour editor accepts exactly these besides the IEC codes).
pub fn company_codes(colour_profile: &Value) -> Vec<(String, String)> {
    if check_member(Member::ColourProfile, colour_profile).is_err() {
        return Vec::new();
    }
    colour_profile
        .get("codes")
        .and_then(Value::as_array)
        .map(|codes| {
            codes
                .iter()
                .filter_map(|c| {
                    let code = c.get("code")?.as_str()?;
                    let base = c.get("base")?.as_str()?;
                    Some((code.to_owned(), base.to_owned()))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// `settings_member(m)`: the member's value as JSON, `None` when absent. The pinned derivation profile is its
/// key as a JSON string; `ip_pairing` is its typed value written as JSON. Policy Memo: a cut-off point, not a
/// cost saving (ARCH §6.4).
#[derive(Debug)]
pub struct SettingsMember;

impl Query for SettingsMember {
    type Key = Member;
    type Value = Option<Value>;
    const FAMILY: &'static str = "settings_member";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, member: &Member) -> Arc<Option<Value>> {
        let project = q.project();
        let value = match member {
            Member::IpPairing => project
                .settings
                .ip_pairing
                .as_ref()
                .map(|p| serde_json::to_value(p).expect("a typed settings member serialises")),
            Member::DerivationProfile => Some(Value::String(project.derivation_profile.as_str().to_owned())),
            Member::ProcessTagScheme => project.settings.process_tag_scheme.clone().map(Value::String),
            Member::TextStyles => (!project.settings.text_styles.is_empty()).then(|| {
                serde_json::to_value(&project.settings.text_styles)
                    .expect("a typed settings member serialises")
            }),
            Member::Fluid => (!project.settings.fluid.is_empty()).then(|| {
                serde_json::to_value(&project.settings.fluid).expect("a typed settings member serialises")
            }),
            other => project.settings.extra.get(other.name()).cloned(),
        };
        Arc::new(value)
    }
}

/// The drawing settings of the project: the member `drawing` of `ProjectSettings.extra`,
/// typed. Absent, not an object, or a member of an unknown value: the as-built defaults.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct DrawingSettings {
    /// `crossings: "hops"`: crossing wires are drawn as hops (FR-CON-031); else plain.
    pub hops: bool,
    /// `marker_mode` (FR-CON-024): which wires carry a marker; `None` (absent or an unknown value) is
    /// the as-built rule, a connection's `show_marker`.
    pub marker_mode: Option<crate::items::MarkerMode>,
    /// `wire_numbers: true`: every wire prints its number on the page; absent or anything else: no number.
    pub wire_numbers: bool,
    /// `wire_numbering: "per_potential"` (doc 08 §5.2): a wire's number is its potential's code; absent or anything
    /// else: each wire its own `{page}.{counter}`.
    pub per_potential: bool,
    /// `plc_address_at_terminals: true` (FR-PLC-018's option, doc 10 §3.5): a terminal on a traced channel's path prints
    /// the channel's address in its `PlcAddress` slot; absent or anything else: none.
    pub plc_address_at_terminals: bool,
}

/// `drawing_settings()`: the project's [`DrawingSettings`]. Policy Memo: a cut-off point
/// over the project row, so an edit of another settings member leaves the readers (the wires layer of every page)
/// valid.
#[derive(Debug)]
pub struct DrawingSettingsQ;

impl Query for DrawingSettingsQ {
    type Key = ();
    type Value = DrawingSettings;
    const FAMILY: &'static str = "drawing_settings";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _: &()) -> Arc<DrawingSettings> {
        let project = q.project();
        let drawing = project.settings.extra.get("drawing");
        let hops = drawing.and_then(|d| d.get("crossings")).and_then(Value::as_str) == Some("hops");
        let marker_mode = drawing
            .and_then(|d| d.get("marker_mode"))
            .and_then(Value::as_str)
            .and_then(crate::items::MarkerMode::from_name);
        let wire_numbers = drawing
            .and_then(|d| d.get("wire_numbers"))
            .and_then(Value::as_bool)
            == Some(true);
        let per_potential = drawing
            .and_then(|d| d.get("wire_numbering"))
            .and_then(Value::as_str)
            == Some("per_potential");
        let plc_address_at_terminals = drawing
            .and_then(|d| d.get("plc_address_at_terminals"))
            .and_then(Value::as_bool)
            == Some(true);
        Arc::new(DrawingSettings {
            hops,
            marker_mode,
            wire_numbers,
            per_potential,
            plc_address_at_terminals,
        })
    }
}

/// `text_styles()`: the project's effective text-style table (ADR-0032 decision 5): the built-in rows with the
/// project's overrides applied, then its extending keys ([`ew_schema::effective_text_styles`]). Policy Memo: a
/// cut-off point over the project row, read through [`text_styles`], so an edit of another member of the row leaves
/// every page's texts and EW-CORE-061 valid.
#[derive(Debug)]
pub struct TextStyles;

impl Query for TextStyles {
    type Key = ();
    type Value = Vec<EffectiveStyle>;
    const FAMILY: &'static str = "text_styles";
    const POLICY: Policy = Policy::Memo;

    fn run(q: &Q, _: &()) -> Arc<Vec<EffectiveStyle>> {
        Arc::new(ew_schema::effective_text_styles(&q.project().settings))
    }
}

/// The project's effective text-style table ([`TextStyles`]), read as a cut-off point: a reader is invalidated only
/// when the table changes.
pub fn text_styles(q: &Q) -> Arc<Vec<EffectiveStyle>> {
    q.get_value_part::<TextStyles>(())
}

/// The value of member `m`, read as a cut-off point (see the module documentation).
pub(crate) fn member(q: &Q, m: Member) -> Arc<Option<Value>> {
    q.get_value_part::<SettingsMember>(m)
}

/// The project's `ip_pairing` setting, typed; `None` when absent.
pub(crate) fn ip_pairing(q: &Q) -> Option<IpPairing> {
    member(q, Member::IpPairing)
        .as_ref()
        .as_ref()
        .map(|v| serde_json::from_value(v.clone()).expect("a typed settings member parses back"))
}

/// The pinned derivation profile key (`Project.derivation_profile`).
pub(crate) fn profile_key(q: &Q) -> String {
    match member(q, Member::DerivationProfile).as_ref() {
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn member_names_round_trip() {
        for m in Member::ALL {
            assert_eq!(Member::from_name(m.name()), Some(m));
        }
        assert_eq!(Member::from_name("identifier_set"), None);
    }

    #[test]
    fn company_codes_are_the_declared_ones_of_an_accepted_profile() {
        let profile = json!({"key": "k", "codes": [
            {"code": "DBU", "base": "BU", "shade": "dark"},
            {"code": "LGN", "base": "GN"}
        ], "rows": [{"colour": ["DBU"]}]});
        assert_eq!(
            company_codes(&profile),
            [
                ("DBU".to_owned(), "BU".to_owned()),
                ("LGN".to_owned(), "GN".to_owned())
            ]
        );
        assert!(company_codes(&json!({"key": "k", "rows": []})).is_empty());
        // A value check_member refuses (an IEC code declared as a company code) has none.
        let bad = json!({"key": "k", "codes": [{"code": "BU", "base": "BU"}], "rows": []});
        assert!(check_member(Member::ColourProfile, &bad).is_err());
        assert!(company_codes(&bad).is_empty());
        assert!(company_codes(&Value::Null).is_empty());
    }

    #[test]
    fn a_refused_numbering_scheme_says_why_it_would_not_apply() {
        let numbering = json!({"default": "plain", "schemes": [
            {"key": "plain", "format": "{counter}", "rules": []}]});
        let issue = check_member(Member::Numbering, &numbering).unwrap_err();
        assert!(
            matches!(&issue, SettingsIssue::SchemeNotApplied { scheme, .. } if scheme == "plain"),
            "{issue:?}"
        );
    }

    /// The one rule of a numbering format: why one is refused, in order (a code that is none, no `{page}`, no
    /// `{letter}` or `{counter}`, tags the check refuses, shown by one it makes); `check_member` refuses a format whose
    /// tags the check refuses in a scheme's own format and in each rule's, a strip's and a cable's.
    #[test]
    fn a_format_whose_tags_the_check_refuses_is_refused_with_a_tag_it_makes() {
        use crate::FormatIssue as F;
        let good = "{page}{letter}{counter}";
        for ok in [
            good,
            "{page}-{letter}{counter}",
            "{letter}{page}{counter}",
            "A{page}{letter}{counter}",
        ] {
            assert_eq!(crate::format_issue(ok), None, "{ok}");
        }
        assert_eq!(
            crate::format_issue("{page}{let"),
            Some(F::UnknownToken("{let".to_owned()))
        );
        assert_eq!(crate::format_issue("{letter}{counter}"), Some(F::WithoutPage));
        assert_eq!(crate::format_issue("{page}{counter}"), Some(F::WithoutCounter));
        assert_eq!(
            crate::format_issue("{letter}{page}.{counter}"),
            Some(F::NotDesignation {
                sample: "-K101.1".to_owned()
            })
        );
        for bad in [
            "{page}_{letter}{counter}",
            "x{page}{letter}{counter}",
            "{page}{letter} {counter}",
            "{page}+{letter}{counter}",
        ] {
            assert!(
                matches!(crate::format_issue(bad), Some(F::NotDesignation { .. })),
                "{bad}"
            );
        }
        let scheme = |format: &str, strip: &str, cable: &str| {
            json!({"default": "s", "schemes": [{"key": "s", "format": format, "rules": [
                {"select": {"aspect": "strip"}, "format": strip},
                {"select": {"aspect": "cable"}, "format": cable}]}]})
        };
        assert!(check_member(Member::Numbering, &scheme(good, "{letter}{page}-{counter}", good)).is_ok());
        for (kind, value) in [
            ("device", scheme("{page}/{letter}{counter}", good, good)),
            ("strip", scheme(good, "{letter}{page}.{counter}", good)),
            ("cable", scheme(good, good, "{letter}{page}_{counter}")),
        ] {
            let issue = err(Member::Numbering, value);
            assert!(
                matches!(&issue, SettingsIssue::FormatNotDesignation { scheme, sample, .. }
                    if scheme == "s" && sample.starts_with('-') && sample.contains("K1")),
                "{kind}: {issue:?}"
            );
        }
    }

    #[test]
    fn check_member_uses_the_derivation_parsers() {
        let numbering = json!({"default": "page-based", "schemes": [
            {"key": "page-based", "format": "{page}{letter}{counter}", "rules": []}]});
        assert!(check_member(Member::Numbering, &numbering).is_ok());
        assert!(
            check_member(Member::Numbering, &json!({"schemes": []})).is_err(),
            "no default"
        );
        assert!(check_member(Member::Numbering, &json!(7)).is_err());
        let flat = json!({"default": "flat", "schemes": [{"key": "flat", "format": "{letter}{counter}"}]});
        let issue = err(Member::Numbering, flat);
        assert!(
            matches!(&issue, SettingsIssue::SchemeNotApplied { scheme, issue: crate::SchemeIssue::FormatWithoutPage }
                if scheme == "flat"),
            "{issue:?}"
        );

        let xref = json!({"name": "QET", "ip": "{page}-{row}{column}", "aux_to_main": "({page}-{row}{column})",
            "main_to_aux": "∞ {list}", "matrix": {"per_row": 2, "max": 6, "overflow": "…"}});
        assert!(check_member(Member::XrefFormat, &xref).is_ok());
        let mut bad = xref.clone();
        bad["structure"] = json!("sometimes");
        let issue = err(Member::XrefFormat, bad);
        assert!(
            matches!(&issue, SettingsIssue::XrefStructure(s) if s == "sometimes"),
            "{issue:?}"
        );

        assert!(check_member(Member::ColourProfile, &json!({"key": "k", "rows": []})).is_ok());
        assert!(check_member(Member::ColourProfile, &json!({"rows": 3})).is_err());
        assert!(check_member(Member::SizeProfile, &json!({"rows": [{"class": "control"}]})).is_err());
        assert!(check_member(Member::Frames, &json!({})).is_err());
    }

    fn err(member: Member, value: Value) -> SettingsIssue {
        check_member(member, &value).expect_err("refused")
    }

    /// The unknown token of a refused numbering format.
    fn token(issue: &SettingsIssue) -> &str {
        match issue {
            SettingsIssue::UnknownSchemeToken { token, .. }
            | SettingsIssue::UnknownXrefToken { token, .. } => token,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn numbering_that_would_fall_back_or_print_a_bogus_token_is_refused() {
        let scheme = |format: &str| json!({"key": "page-based", "format": format});
        let e = err(
            Member::Numbering,
            json!({"default": "other", "schemes": [scheme("{page}{letter}{counter}")]}),
        );
        assert!(
            matches!(&e, SettingsIssue::NoDefaultScheme(d) if d == "other"),
            "{e:?}"
        );
        let e = err(Member::Numbering, json!({"default": "page-based", "schemes": []}));
        assert!(matches!(e, SettingsIssue::NoDefaultScheme(_)), "{e:?}");
        let e = err(
            Member::Numbering,
            json!({"default": "page-based", "schemes": [scheme("{page}{letter}{counter}{bogus}")]}),
        );
        assert_eq!(token(&e), "{bogus}");
        let e = err(
            Member::Numbering,
            json!({"default": "page-based", "schemes": [scheme("{page}{letter}{counter}{page")]}),
        );
        assert_eq!(token(&e), "{page");
        let rule = json!({"default": "page-based", "schemes": [{"key": "page-based",
            "format": "{page}{letter}{counter}",
            "rules": [{"select": {"aspect": "strip"}, "format": "{letter}{page}{cnt}"}]}]});
        assert_eq!(token(&err(Member::Numbering, rule)), "{cnt}");
    }

    #[test]
    fn xref_formats_with_unknown_tokens_are_refused() {
        let xref = |ip: &str| {
            json!({"ip": ip, "aux_to_main": "({page}-{row}{column})", "main_to_aux": "∞ {list}",
                "matrix": {"per_row": 2, "max": 6, "overflow": "…"}})
        };
        assert!(check_member(Member::XrefFormat, &xref("%F-%l%c %%")).is_ok());
        assert_eq!(token(&err(Member::XrefFormat, xref("{page}-{bogus}"))), "{bogus}");
        assert_eq!(token(&err(Member::XrefFormat, xref("%F-%Z"))), "%Z");
        assert!(matches!(
            err(Member::XrefFormat, xref("{page")),
            SettingsIssue::UnknownXrefToken { member: "ip", .. }
        ));
    }

    #[test]
    fn colour_codes_and_cross_sections_are_checked() {
        let colour =
            |codes: Value, colour: Value| json!({"key": "k", "codes": codes, "rows": [{"colour": colour}]});
        let dbu = json!([{"code": "DBU", "base": "BU", "shade": "dark"}]);
        assert!(check_member(Member::ColourProfile, &colour(dbu.clone(), json!(["DBU"]))).is_ok());
        assert!(check_member(Member::ColourProfile, &colour(json!([]), json!(["GN", "YE"]))).is_ok());
        assert!(matches!(
            err(Member::ColourProfile, colour(json!([]), json!(["DBU"]))),
            SettingsIssue::UndeclaredCode { row: 0, .. }
        ));
        assert!(matches!(
            err(Member::ColourProfile, colour(dbu, json!([{"foreign": "BR"}]))),
            SettingsIssue::ForeignCode { row: 0, .. }
        ));
        let no_base = json!([{"code": "DBU"}]);
        assert!(matches!(
            err(Member::ColourProfile, colour(no_base, json!(["DBU"]))),
            SettingsIssue::CodeWithoutBase { index: 0, .. }
        ));
        let iec = json!([{"code": "BK", "base": "BK"}]);
        assert!(matches!(
            err(Member::ColourProfile, colour(iec, json!(["BK"]))),
            SettingsIssue::CodeIsIec { index: 0, .. }
        ));

        let size = |csa: Value| json!({"key": "s", "rows": [{"class": "control", "csa": csa}]});
        assert!(check_member(Member::SizeProfile, &size(json!("0.75"))).is_ok());
        assert!(check_member(Member::SizeProfile, &size(json!({"awg": 18}))).is_ok());
        assert!(matches!(
            err(Member::SizeProfile, size(json!("thick"))),
            SettingsIssue::NotPositiveSize { row: 0, .. }
        ));
        assert!(matches!(
            err(Member::SizeProfile, size(json!("0"))),
            SettingsIssue::NotPositiveSize { row: 0, .. }
        ));
    }
}
