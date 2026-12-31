#[cfg(test)]
mod lint_default_entries;

use std::rc::Rc;

use super::level_words::LevelWords;
use super::lint_threshold::LintThreshold;
use super::rule_setting::RuleSetting;
use super::written_entries::WrittenEntries;
use crate::diagnostic::{CodeStage, DiagnosticCode, SimilarName};
use crate::reader::{Form, FormKind, Number};
use crate::source::Span;

#[cfg(test)]
pub(super) use lint_default_entries::LintDefaultEntries;

#[derive(Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct LintDefaults {
    by_number_in_stage: Vec<Option<RuleSetting>>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum LintDefaultProblem {
    Malformed(Span),
    Repeated {
        site: Span,
        lint: String,
        first: Span,
    },
    UnknownLint(Span, String, Option<Rc<str>>),
    UnknownLevel(Span, String, Option<Rc<str>>),
    Unstated(Rc<str>),
}

impl LintDefaultProblem {
    pub(crate) fn message(&self, written: &impl WrittenEntries) -> String {
        let refusal = match self.site() {
            Some(site) => format!("{} {}", written.quoted_call(site), self.fault()),
            None => self.fault(),
        };
        match self.first_site() {
            Some(first) => format!("{refusal}; the first is at {}", written.location(first)),
            None => refusal,
        }
    }

    fn site(&self) -> Option<Span> {
        match self {
            Self::Malformed(site)
            | Self::Repeated { site, .. }
            | Self::UnknownLint(site, ..)
            | Self::UnknownLevel(site, ..) => Some(*site),
            Self::Unstated(_) => None,
        }
    }

    fn first_site(&self) -> Option<Span> {
        match self {
            Self::Repeated { first, .. } => Some(*first),
            _ => None,
        }
    }

    fn fault(&self) -> String {
        match self {
            Self::Malformed(_) => {
                "needs one lint name, one level name and at most one threshold".to_string()
            }
            Self::Repeated { lint, .. } => format!("gives `{lint}` a second default level"),
            Self::UnknownLint(_, lint, closest) => {
                let suggestion = Self::suggestion("lint", closest.as_deref());
                format!("names `{lint}`, which is no lint{suggestion}")
            }
            Self::UnknownLevel(_, level, closest) => {
                let suggestion = Self::suggestion("level", closest.as_deref());
                format!("names `{level}`, which is no lint level{suggestion}")
            }
            Self::Unstated(lint) => format!("no entry gives `{lint}` a default level"),
        }
    }

    fn suggestion(kind: &str, closest: Option<&str>) -> String {
        closest.map_or_else(String::new, |name| {
            format!("; the closest {kind} is `{name}`")
        })
    }
}

impl LintDefaults {
    pub(crate) const NOTE: &'static str = "lint-defaults";

    pub(super) fn read(notes: &[Form], words: &LevelWords) -> Result<Self, LintDefaultProblem> {
        let mut reading = LintDefaultsReading::default();
        for note in notes {
            reading.add(note, words)?;
        }
        reading.stating_every_lint()
    }

    pub(super) fn setting_of(&self, code: &DiagnosticCode) -> RuleSetting {
        self.by_number_in_stage
            .get(CodeStage::number_in_stage(code))
            .copied()
            .flatten()
            .expect("the table states every lint")
    }

    fn of(settings: Vec<(DiagnosticCode, RuleSetting)>) -> Self {
        let mut by_number_in_stage = Vec::new();
        for (code, setting) in settings {
            let number = CodeStage::number_in_stage(&code);
            by_number_in_stage.resize(by_number_in_stage.len().max(number + 1), None);
            by_number_in_stage[number] = Some(setting);
        }
        Self { by_number_in_stage }
    }

    fn entry_of(
        note: &Form,
        words: &LevelWords,
    ) -> Result<(DiagnosticCode, RuleSetting), LintDefaultProblem> {
        let Some([lint, level, thresholds @ ..]) = note.as_list() else {
            return Err(Self::malformed(note));
        };
        let (lint_name, level_name) = Self::name_of(lint)
            .zip(Self::name_of(level))
            .ok_or_else(|| Self::malformed(note))?;
        let code = CodeStage::LINTS
            .code_named(lint_name)
            .ok_or_else(|| Self::unknown_lint(lint, lint_name))?;
        let level = words
            .level_named(level_name)
            .ok_or_else(|| Self::unknown_level(level, level_name, words))?;
        let threshold = Self::threshold_of(note, thresholds)?;
        Ok((code, RuleSetting { level, threshold }))
    }

    fn threshold_of(
        note: &Form,
        written: &[Form],
    ) -> Result<Option<LintThreshold>, LintDefaultProblem> {
        match written {
            [] => Ok(None),
            [form] => Self::number_of(form)
                .and_then(LintThreshold::read)
                .map(Some)
                .ok_or_else(|| Self::malformed(note)),
            _ => Err(Self::malformed(note)),
        }
    }

    fn number_of(form: &Form) -> Option<&Number> {
        match form.kind() {
            FormKind::Number(number) => Some(number),
            _ => None,
        }
    }

    fn unknown_lint(lint: &Form, name: &str) -> LintDefaultProblem {
        let closest = SimilarName::closest(name, &CodeStage::LINTS.names());
        LintDefaultProblem::UnknownLint(lint.span(), name.to_string(), closest)
    }

    fn unknown_level(level: &Form, name: &str, words: &LevelWords) -> LintDefaultProblem {
        let closest = SimilarName::closest(name, &words.words());
        LintDefaultProblem::UnknownLevel(level.span(), name.to_string(), closest)
    }

    fn repeated(note: &Form, code: &DiagnosticCode, first: Span) -> LintDefaultProblem {
        let lint = CodeStage::LINTS
            .name_of(code)
            .expect("a lint default names a lint");
        LintDefaultProblem::Repeated {
            site: Self::site_of(note),
            lint,
            first,
        }
    }

    fn malformed(note: &Form) -> LintDefaultProblem {
        LintDefaultProblem::Malformed(Self::site_of(note))
    }

    fn site_of(note: &Form) -> Span {
        note.as_list()
            .and_then(|parts| parts.first())
            .unwrap_or(note)
            .span()
    }

    fn name_of(form: &Form) -> Option<&str> {
        form.as_symbol().map(|symbol| symbol.name())
    }
}

#[derive(Default)]
struct LintDefaultsReading {
    settings: Vec<(DiagnosticCode, RuleSetting)>,
    first_sites: Vec<Span>,
}

impl LintDefaultsReading {
    fn add(&mut self, note: &Form, words: &LevelWords) -> Result<(), LintDefaultProblem> {
        let (code, setting) = LintDefaults::entry_of(note, words)?;
        if let Some(position) = self.position_of(&code) {
            return Err(LintDefaults::repeated(
                note,
                &code,
                self.first_sites[position],
            ));
        }
        self.settings.push((code, setting));
        self.first_sites.push(LintDefaults::site_of(note));
        Ok(())
    }

    fn stating_every_lint(self) -> Result<LintDefaults, LintDefaultProblem> {
        match self.first_unstated() {
            Some(lint) => Err(LintDefaultProblem::Unstated(lint)),
            None => Ok(LintDefaults::of(self.settings)),
        }
    }

    fn first_unstated(&self) -> Option<Rc<str>> {
        CodeStage::LINTS.names().into_iter().find(|lint| {
            CodeStage::LINTS
                .code_named(lint)
                .is_some_and(|code| self.position_of(&code).is_none())
        })
    }

    fn position_of(&self, code: &DiagnosticCode) -> Option<usize> {
        self.settings
            .iter()
            .position(|(stated_code, _)| stated_code == code)
    }
}

#[cfg(test)]
mod tests {
    use super::{LintDefaultEntries, LintDefaultProblem, LintDefaults};
    use crate::diagnostic::DiagnosticCode;
    use crate::project::level_words::LevelWords;
    use crate::project::{LintLevel, LintThreshold, WrittenEntries};
    use crate::reader::{Form, Reader};
    use crate::source::{SourceMap, Span};

    struct DefaultsFixture {
        sources: SourceMap,
        notes: Vec<Form>,
        read: Result<LintDefaults, LintDefaultProblem>,
    }

    impl DefaultsFixture {
        const FILE: &str = "lint.knv";

        fn read(text: &str) -> Self {
            let mut sources = SourceMap::default();
            let source = sources.add(Self::FILE, text);
            let notes: Vec<Form> = Reader::new(sources.file(source))
                .read()
                .expect("the notes read");
            let read = LintDefaults::read(&notes, &Self::words());
            Self {
                sources,
                notes,
                read,
            }
        }

        fn completed(entries: &str) -> Self {
            Self::read(&LintDefaultEntries::completed(entries, "note"))
        }

        fn words() -> LevelWords {
            LevelWords::new(
                LintLevel::ALL
                    .into_iter()
                    .zip(["hush", "note", "stop"])
                    .map(|(level, word)| (level, word.to_string()))
                    .collect(),
            )
        }

        fn defaults(self) -> LintDefaults {
            self.read.expect("the notes state every lint")
        }

        fn refusal(&self) -> (&str, String) {
            let problem = self.problem();
            let site = problem.site().expect("the refusal points at a default");
            (self.text_at(site), problem.fault())
        }

        fn message(&self) -> String {
            self.problem().message(self)
        }

        fn problem(&self) -> &LintDefaultProblem {
            let Err(problem) = &self.read else {
                panic!("the notes are refused");
            };
            problem
        }

        fn text_at(&self, site: Span) -> &str {
            &self.sources.file(site.source()).text()[site.range()]
        }

        fn written_note(&self, site: Span) -> Span {
            let note = self.notes.iter().find(|note| note.span().contains(site));
            note.map_or(site, Form::span)
        }
    }

    impl WrittenEntries for DefaultsFixture {
        fn quoted_call(&self, site: Span) -> String {
            let written = self.written_note(site);
            format!(
                "{}: `{}`",
                self.sources.locations().named(written),
                self.text_at(written)
            )
        }

        fn location(&self, site: Span) -> String {
            self.sources.locations().named(self.written_note(site))
        }
    }

    #[test]
    fn each_note_gives_its_lint_a_default_level() {
        let defaults =
            DefaultsFixture::completed("(needless-type hush) (unused-binding stop)").defaults();
        assert_eq!(
            defaults.setting_of(&DiagnosticCode::NEEDLESS_TYPE),
            LintLevel::Allow.into()
        );
        assert_eq!(
            defaults.setting_of(&DiagnosticCode::UNUSED_BINDING),
            LintLevel::Deny.into()
        );
    }

    #[test]
    fn a_note_gives_its_lint_a_default_threshold() {
        let defaults = DefaultsFixture::completed("(needless-type hush 15)").defaults();
        let setting = defaults.setting_of(&DiagnosticCode::NEEDLESS_TYPE);
        assert_eq!(setting.level, LintLevel::Allow);
        assert_eq!(setting.threshold.map(LintThreshold::count), Some(15));
    }

    #[test]
    fn a_default_with_a_malformed_threshold_is_refused() {
        for thresholds in ["-3", "many", "15 20"] {
            let fixture = DefaultsFixture::read(&format!("(needless-type hush {thresholds})"));
            assert_eq!(
                fixture.refusal().1,
                "needs one lint name, one level name and at most one threshold"
            );
        }
    }

    #[test]
    fn a_lint_without_a_default_is_refused_by_its_name() {
        assert_eq!(
            DefaultsFixture::read("(unused-binding stop)").message(),
            "no entry gives `unmatched-link` a default level"
        );
    }

    #[test]
    fn a_default_for_every_lint_is_accepted_at_any_level() {
        for level in ["hush", "note", "stop"] {
            let entries = LintDefaultEntries::completed("", level);
            assert!(DefaultsFixture::read(&entries).read.is_ok(), "{level}");
        }
    }

    #[test]
    fn a_default_of_an_unknown_lint_is_refused_at_the_lint() {
        let fixture = DefaultsFixture::read("(tidy-names hush)");
        assert_eq!(
            fixture.refusal(),
            (
                "tidy-names",
                "names `tidy-names`, which is no lint".to_string()
            )
        );
    }

    #[test]
    fn a_default_of_an_unknown_level_is_refused_at_the_level() {
        let fixture = DefaultsFixture::read("(needless-type allow)");
        assert_eq!(
            fixture.refusal(),
            ("allow", "names `allow`, which is no lint level".to_string())
        );
    }

    #[test]
    fn a_second_default_of_one_lint_is_refused_at_the_second() {
        let fixture = DefaultsFixture::read("(needless-type hush) (needless-type note)");
        let (site, fault) = fixture.refusal();
        assert_eq!(fault, "gives `needless-type` a second default level");
        assert_eq!(site, "needless-type");
        let Err(problem) = &fixture.read else {
            panic!("the second default is refused");
        };
        let second = problem.site().expect("a repeat points at the second");
        assert!(second.range().start > "(needless-type hush)".len());
    }

    #[test]
    fn a_second_default_of_one_lint_points_at_the_first() {
        let fixture = DefaultsFixture::read(
            "(unused-binding stop) (needless-type hush) (needless-type note)",
        );
        let Err(problem) = &fixture.read else {
            panic!("the second default is refused");
        };
        let first = problem.first_site().expect("a repeat points at the first");
        let first_start = "(unused-binding stop) (".len();
        assert_eq!(
            first.range(),
            first_start..first_start + "needless-type".len()
        );
    }

    #[test]
    fn an_unknown_lint_is_offered_the_closest_lint() {
        let fixture = DefaultsFixture::read("(needles-type hush)");
        assert_eq!(
            fixture.refusal().1,
            "names `needles-type`, which is no lint; the closest lint is `needless-type`"
        );
    }

    #[test]
    fn an_unknown_level_is_offered_the_closest_level() {
        let fixture = DefaultsFixture::read("(needless-type hsh)");
        assert_eq!(
            fixture.refusal().1,
            "names `hsh`, which is no lint level; the closest level is `hush`"
        );
    }

    #[test]
    fn the_message_of_a_repeat_ends_at_the_first_default() {
        let fixture = DefaultsFixture::read(
            "(unused-binding stop) (needless-type hush) (needless-type note)",
        );
        assert_eq!(
            fixture.message(),
            "lint.knv:1:44: `(needless-type note)` gives `needless-type` a second default \
             level; the first is at lint.knv:1:23"
        );
    }

    #[test]
    fn the_message_of_another_refusal_names_no_first_default() {
        let fixture = DefaultsFixture::read("(tidy-names hush)");
        assert_eq!(
            fixture.message(),
            "lint.knv:1:1: `(tidy-names hush)` names `tidy-names`, which is no lint"
        );
    }

    #[test]
    fn only_a_repeat_points_at_a_first_default() {
        let fixture = DefaultsFixture::read("(tidy-names hush)");
        let Err(problem) = &fixture.read else {
            panic!("an unknown lint is refused");
        };
        assert_eq!(problem.first_site(), None);
    }

    #[test]
    fn a_default_without_a_level_is_refused() {
        let fixture = DefaultsFixture::read("(needless-type)");
        assert_eq!(
            fixture.refusal(),
            (
                "needless-type",
                "needs one lint name, one level name and at most one threshold".to_string()
            )
        );
    }

    #[test]
    fn a_default_that_names_its_level_by_a_string_is_refused() {
        let fixture = DefaultsFixture::read("(needless-type \"hush\")");
        assert_eq!(
            fixture.refusal().1,
            "needs one lint name, one level name and at most one threshold"
        );
    }

    #[test]
    fn an_empty_default_is_refused_at_itself() {
        let fixture = DefaultsFixture::read("()");
        assert_eq!(fixture.refusal().0, "()");
    }
}
