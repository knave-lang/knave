use std::rc::Rc;

use super::lint_level_problems::LintLevelProblems;
use super::lint_name_problems::LintNameProblems;
use super::lint_table::LintTable;
use super::named_lint::NamedLint;
use super::rule_setting_reader::RuleSettingReader;
use super::vocabulary::ProjectVocabulary;
use crate::diagnostic::{CodeStage, DiagnosticCode, Diagnostics};
use crate::reader::{Form, FormKind};
use crate::source::Span;

pub struct LintReader<'p> {
    vocabulary: &'p ProjectVocabulary,
    problems: &'p mut Diagnostics,
}

impl<'p> LintReader<'p> {
    pub fn new(vocabulary: &'p ProjectVocabulary, problems: &'p mut Diagnostics) -> Self {
        Self {
            vocabulary,
            problems,
        }
    }

    pub fn read(mut self, entries: &[Form], table: &mut LintTable) {
        for entry in entries {
            self.read_entry(entry, table);
        }
    }

    fn read_entry(&mut self, entry: &Form, table: &mut LintTable) {
        let Some((name, parts)) = entry.as_list().and_then(|items| items.split_first()) else {
            return self.without_level(entry);
        };
        let Some((code, written)) = self.code_of(name) else {
            return;
        };
        if parts.is_empty() {
            return self.without_level(entry);
        }
        let lint = NamedLint {
            code: &code,
            name: written,
        };
        let reader = RuleSettingReader::new(self.vocabulary.lints(), self.problems, lint);
        let Some(setting) = reader.read(parts) else {
            return;
        };
        match table.span_of(&code) {
            Some(first) => {
                self.problems
                    .push(LintNameProblems::listed_twice(written, name.span(), first))
            }
            None => table.add(code, setting, name.span()),
        }
    }

    fn code_of<'n>(&mut self, name: &'n Form) -> Option<(DiagnosticCode, &'n str)> {
        let Some(symbol) = name.as_symbol() else {
            self.report_name_not_a_symbol(name);
            return None;
        };
        let code = CodeStage::LINTS.code_named(symbol.name());
        if code.is_none() {
            self.report_unknown_lint(symbol.name(), name.span());
        }
        code.map(|code| (code, symbol.name()))
    }

    fn report_name_not_a_symbol(&mut self, name: &Form) {
        let lints = CodeStage::LINTS.names();
        let written = Self::string_of(name);
        let quoted_code = written.and_then(|text| Some((text, Self::name_of_code(text, &lints)?)));
        let problem = match quoted_code {
            Some((code, lint)) => LintNameProblems::quoted_code(code, name.span(), lint),
            None => LintNameProblems::name_not_a_symbol(
                name.span(),
                written.filter(|text| lints.iter().any(|lint| &**lint == *text)),
            ),
        };
        self.problems.push(problem);
    }

    fn report_unknown_lint(&mut self, text: &str, span: Span) {
        let lints = CodeStage::LINTS.names();
        let problem = match Self::name_of_code(text, &lints) {
            Some(name) => LintNameProblems::code_as_name(text, span, name),
            None => LintNameProblems::unknown_lint(text, span, &lints),
        };
        self.problems.push(problem);
    }

    fn name_of_code<'l>(text: &str, lints: &'l [Rc<str>]) -> Option<&'l str> {
        lints
            .iter()
            .find(|name| {
                CodeStage::LINTS
                    .code_named(name)
                    .is_some_and(|code| code.as_str() == text)
            })
            .map(|name| &**name)
    }

    fn without_level(&mut self, entry: &Form) {
        let levels = self.vocabulary.lints().level_words();
        self.problems
            .push(LintLevelProblems::without_level(entry.span(), &levels));
    }

    fn string_of(form: &Form) -> Option<&str> {
        match form.kind() {
            FormKind::String(text) => Some(text),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::diagnostic::{DiagnosticCode, Diagnostics};
    use crate::project::project_fixture::ProjectFixture;
    use crate::project::{LintLevel, LintThreshold, Project, RuleSetting};

    struct LintsFixture;

    impl LintsFixture {
        fn read(entries: &str) -> Result<Project, Diagnostics> {
            ProjectFixture::read(&format!("(defproject demo (lints {entries}))\n"))
        }

        fn settings(project: &Project) -> Vec<RuleSetting> {
            project
                .lints
                .settings()
                .map(|(_, setting)| setting)
                .collect()
        }

        fn threshold(entries: &str) -> (LintLevel, Option<u32>) {
            let project = Self::read(entries).expect("the section reads");
            let setting = Self::settings(&project)[0];
            (setting.level, setting.threshold.map(LintThreshold::count))
        }

        fn suggested_edit(entries: &str) -> (usize, String) {
            let problems = Self::read(entries).expect_err("the section is refused");
            let suggestion = problems.in_source_order()[0].helps()[0]
                .suggestion()
                .expect("the help is an edit");
            let edit = &suggestion.edits()[0];
            let entries_start = "(defproject demo (lints ".len();
            (
                edit.span().range().start - entries_start,
                edit.replacement().to_string(),
            )
        }

        fn help(entries: &str) -> String {
            let problems = Self::read(entries).expect_err("the section is refused");
            problems.in_source_order()[0].helps()[0]
                .message()
                .to_string()
        }

        fn codes(entries: &str) -> Vec<String> {
            let problems = Self::read(entries).err().unwrap_or_default();
            problems
                .in_source_order()
                .iter()
                .filter_map(|problem| problem.code())
                .map(|code| code.as_str().to_string())
                .collect()
        }
    }

    #[test]
    fn each_entry_takes_its_level() {
        let project = LintsFixture::read("(unused-binding allow) (unreachable-arm deny)")
            .expect("the section reads");
        let levels: Vec<(String, LintLevel)> = project
            .lints
            .settings()
            .map(|(code, setting)| (code.as_str().to_string(), setting.level))
            .collect();
        assert_eq!(
            levels,
            [
                (
                    DiagnosticCode::UNUSED_BINDING.as_str().to_string(),
                    LintLevel::Allow
                ),
                (
                    DiagnosticCode::UNREACHABLE_ARM.as_str().to_string(),
                    LintLevel::Deny
                ),
            ]
        );
    }

    #[test]
    fn a_warned_entry_takes_the_warn_level() {
        let project = LintsFixture::read("(unused-binding warn)").expect("the section reads");
        let levels: Vec<LintLevel> = LintsFixture::settings(&project)
            .into_iter()
            .map(|setting| setting.level)
            .collect();
        assert_eq!(levels, [LintLevel::Warn]);
    }

    #[test]
    fn an_unknown_lint_fails() {
        assert_eq!(
            LintsFixture::codes("(unused-bindings allow)"),
            [DiagnosticCode::UNKNOWN_LINT.as_str()]
        );
    }

    #[test]
    fn an_unknown_level_fails() {
        assert_eq!(
            LintsFixture::codes("(unused-binding hush)"),
            [DiagnosticCode::UNKNOWN_LINT_LEVEL.as_str()]
        );
    }

    #[test]
    fn a_lint_listed_twice_fails() {
        assert_eq!(
            LintsFixture::codes("(unused-binding allow) (unused-binding deny)"),
            [DiagnosticCode::LINT_LISTED_TWICE.as_str()]
        );
    }

    #[test]
    fn an_entry_without_a_level_fails() {
        assert_eq!(
            LintsFixture::codes("(unused-binding)"),
            [DiagnosticCode::LINT_WITHOUT_LEVEL.as_str()]
        );
    }

    #[test]
    fn a_bare_name_fails_as_an_entry_without_a_level() {
        assert_eq!(
            LintsFixture::codes("unused-binding"),
            [DiagnosticCode::LINT_WITHOUT_LEVEL.as_str()]
        );
    }

    #[test]
    fn an_entry_named_by_a_string_fails_as_a_name_that_is_no_symbol() {
        assert_eq!(
            LintsFixture::codes("(\"unused-binding\" allow)"),
            [DiagnosticCode::LINT_NAME_NOT_A_SYMBOL.as_str()]
        );
    }

    #[test]
    fn a_level_written_as_a_string_fails_as_a_level_that_is_no_symbol() {
        assert_eq!(
            LintsFixture::codes("(unused-binding \"allow\")"),
            [DiagnosticCode::LINT_LEVEL_NOT_A_SYMBOL.as_str()]
        );
    }

    #[test]
    fn a_level_written_as_a_list_fails_as_a_level_that_is_no_symbol() {
        assert_eq!(
            LintsFixture::codes("(unused-binding (allow))"),
            [DiagnosticCode::LINT_LEVEL_NOT_A_SYMBOL.as_str()]
        );
    }

    #[test]
    fn a_lint_written_as_its_code_fails_as_an_unknown_lint() {
        assert_eq!(
            LintsFixture::codes("(L0801 allow)"),
            [DiagnosticCode::UNKNOWN_LINT.as_str()]
        );
    }

    #[test]
    fn a_threshold_of_a_rule_that_takes_none_fails() {
        for entry in ["(unused-binding 3)", "(unused-binding warn 3)"] {
            assert_eq!(
                LintsFixture::codes(entry),
                [DiagnosticCode::UNREAD_LINT_THRESHOLD.as_str()]
            );
        }
    }

    #[test]
    fn the_help_for_a_rule_that_takes_no_threshold_shows_the_written_level() {
        for (entry, level) in [
            ("(unused-binding deny 3)", "deny"),
            ("(unused-binding 3 deny)", "deny"),
            ("(unused-binding allow 3)", "allow"),
            ("(unused-binding warn 3)", "warn"),
        ] {
            assert_eq!(
                LintsFixture::help(entry),
                format!("give the lint a level alone, as in `(unused-binding {level})`"),
                "{entry}"
            );
        }
    }

    #[test]
    fn the_help_for_a_rule_that_takes_no_threshold_shows_the_default_level_beside_no_level() {
        assert_eq!(
            LintsFixture::help("(unused-binding 3)"),
            "give the lint a level alone, as in `(unused-binding deny)`"
        );
    }

    #[test]
    fn the_help_for_a_rule_off_by_default_that_takes_no_threshold_shows_warn_beside_no_level() {
        assert_eq!(
            LintsFixture::help("(needless-derive 3)"),
            "give the lint a level alone, as in `(needless-derive warn)`"
        );
    }

    #[test]
    fn a_threshold_beside_a_level_is_read() {
        for entry in ["(needless-type warn 20)", "(needless-type 20 warn)"] {
            assert_eq!(
                LintsFixture::threshold(entry),
                (LintLevel::Warn, Some(20)),
                "{entry}"
            );
        }
    }

    #[test]
    fn a_level_alone_writes_no_threshold() {
        assert_eq!(
            LintsFixture::threshold("(needless-type warn)"),
            (LintLevel::Warn, None)
        );
    }

    #[test]
    fn a_threshold_alone_keeps_the_default_level() {
        assert_eq!(
            LintsFixture::threshold("(unreachable-arm 4)"),
            (LintLevel::Deny, Some(4))
        );
    }

    #[test]
    fn a_threshold_of_a_rule_at_allow_fails() {
        for entry in [
            "(needless-type 20)",
            "(needless-type allow 20)",
            "(unreachable-arm allow 4)",
        ] {
            assert_eq!(
                LintsFixture::codes(entry),
                [DiagnosticCode::UNREAD_LINT_THRESHOLD.as_str()],
                "{entry}"
            );
        }
    }

    #[test]
    fn a_threshold_alone_at_allow_is_offered_the_warn_level_before_it() {
        assert_eq!(
            LintsFixture::suggested_edit("(needless-type 20)"),
            ("(needless-type ".len(), "warn ".to_string())
        );
    }

    #[test]
    fn a_threshold_beside_allow_is_offered_the_warn_level_in_its_place() {
        assert_eq!(
            LintsFixture::suggested_edit("(needless-type 20 allow)"),
            ("(needless-type 20 ".len(), "warn".to_string())
        );
    }

    #[test]
    fn a_threshold_beside_allow_is_offered_the_default_level_of_a_lint_that_is_on() {
        assert_eq!(
            LintsFixture::suggested_edit("(unreachable-arm allow 4)"),
            ("(unreachable-arm ".len(), "deny".to_string())
        );
    }

    #[test]
    fn a_malformed_threshold_fails() {
        for number in ["-3", "1.5", "4294967296"] {
            assert_eq!(
                LintsFixture::codes(&format!("(needless-type warn {number})")),
                [DiagnosticCode::MALFORMED_LINT_THRESHOLD.as_str()],
                "{number}"
            );
        }
    }

    #[test]
    fn two_thresholds_in_one_entry_fail() {
        assert_eq!(
            LintsFixture::codes("(needless-type warn 3 4)"),
            [DiagnosticCode::DUPLICATE_PROJECT_ENTRY.as_str()]
        );
    }

    #[test]
    fn a_threshold_beside_a_refused_level_reports_the_level_alone() {
        assert_eq!(
            LintsFixture::codes("(needless-type hush 20)"),
            [DiagnosticCode::UNKNOWN_LINT_LEVEL.as_str()]
        );
        assert_eq!(
            LintsFixture::codes("(needless-type \"warn\" 20)"),
            [DiagnosticCode::LINT_LEVEL_NOT_A_SYMBOL.as_str()]
        );
    }

    #[test]
    fn a_refused_level_after_a_level_keeps_the_threshold_read() {
        assert_eq!(
            LintsFixture::codes("(needless-type allow hush 20)"),
            [
                DiagnosticCode::UNKNOWN_LINT_LEVEL.as_str(),
                DiagnosticCode::UNREAD_LINT_THRESHOLD.as_str()
            ]
        );
    }

    #[test]
    fn two_levels_in_one_entry_fail() {
        assert_eq!(
            LintsFixture::codes("(unused-binding allow deny)"),
            [DiagnosticCode::DUPLICATE_PROJECT_ENTRY.as_str()]
        );
    }
}
