use super::code_book::CodeBook;
use super::failure::FailureDescription;
use crate::diagnostic::{CodeStage, Diagnostic, RuleName};
use crate::interpret::arguments::Arguments;
use crate::interpret::builtin_host::BuiltinHost;
use crate::interpret::warning_problems::WarningProblems;
use crate::interpret::{SourceQueries, Value};
use crate::reader::{Form, FormKind};

pub struct WarnCall<'a> {
    arguments: &'a Arguments<'a>,
}

impl<'a> WarnCall<'a> {
    const MESSAGE: usize = 0;
    const CULPRIT: usize = 1;
    const HELP: usize = 2;
    const FEWEST_ARGUMENTS: usize = 3;
    const MOST_ARGUMENTS: usize = 4;

    pub fn new(arguments: &'a Arguments<'a>) -> Self {
        Self { arguments }
    }

    pub(super) fn report(&self, mut host: BuiltinHost<'_, '_>) -> Result<Value, Diagnostic> {
        let sources = host.reborrowed().granted(|host| host.source_queries())?;
        let warning = self.warning(sources)?;
        let warnings = host.granted(|host| host.warnings())?;
        warnings.report_warning(warning);
        Ok(Value::Unit)
    }

    pub fn warning(&self, sources: &dyn SourceQueries) -> Result<Diagnostic, Diagnostic> {
        self.expect_count_in_range()?;
        let message = self.arguments.string(Self::MESSAGE)?.to_string();
        let culprit = self.arguments.form(Self::CULPRIT)?;
        let help = self.help()?;
        let description = self.description()?;
        let rule = self.rule(&description)?;
        Self::expect_text_at(&culprit, &description, sources)?;
        let failure = description.diagnostic(message, culprit.span(), help);
        Ok(failure.into_lint_warning(rule))
    }

    fn expect_text_at(
        culprit: &Form,
        description: &FailureDescription,
        sources: &dyn SourceQueries,
    ) -> Result<(), Diagnostic> {
        match description.first_text_part() {
            Some(part) if sources.is_folder(culprit) => {
                Err(WarningProblems::text_part_at_a_folder(part))
            }
            _ => Ok(()),
        }
    }

    fn expect_count_in_range(&self) -> Result<(), Diagnostic> {
        let count = self.arguments.values().len();
        self.arguments
            .expect_count(count.clamp(Self::FEWEST_ARGUMENTS, Self::MOST_ARGUMENTS))
    }

    fn description(&self) -> Result<FailureDescription, Diagnostic> {
        let position = self.description_position();
        match self.arguments.value(position) {
            Value::Form(description) if matches!(description.kind(), FormKind::String(_)) => {
                Err(WarningProblems::missing_lint(description.span()))
            }
            _ => FailureDescription::read(&self.arguments.list_forms(position)?, &CodeBook::LINTS),
        }
    }

    fn rule(&self, description: &FailureDescription) -> Result<RuleName, Diagnostic> {
        match description
            .code()
            .and_then(|code| CodeStage::LINTS.name_of(code))
        {
            Some(name) => Ok(RuleName::new(&name)),
            None => Err(WarningProblems::missing_lint(
                self.arguments.form(self.description_position())?.span(),
            )),
        }
    }

    fn help(&self) -> Result<Option<String>, Diagnostic> {
        if self.description_position() == Self::HELP {
            Ok(None)
        } else {
            Ok(Some(self.arguments.string(Self::HELP)?.to_string()))
        }
    }

    fn description_position(&self) -> usize {
        self.arguments.values().len() - 1
    }
}

#[cfg(test)]
mod tests {
    use super::WarnCall;
    use crate::diagnostic::{Diagnostic, DiagnosticCode};
    use crate::interpret::builtins::builtin_fixture::BuiltinFixture;
    use crate::interpret::builtins::known_sources::KnownSources;
    use crate::interpret::{StepBudget, Value};
    use crate::reader::{Form, FormKind};
    use crate::source::{SourceId, Span};

    struct WarningAt {
        sources: KnownSources,
    }

    impl WarningAt {
        fn a_folder() -> Self {
            Self {
                sources: KnownSources {
                    are_folders: true,
                    ..KnownSources::default()
                },
            }
        }

        fn a_file() -> Self {
            Self {
                sources: KnownSources::default(),
            }
        }

        fn warn(&self, parts: &[(&str, Form)]) -> Result<Diagnostic, Diagnostic> {
            self.warn_of(
                parts
                    .iter()
                    .map(|(name, value)| (Self::symbol(name), value.clone()))
                    .collect(),
            )
        }

        fn warn_of(&self, parts: Vec<(Form, Form)>) -> Result<Diagnostic, Diagnostic> {
            let code = (Self::symbol(":code"), Self::symbol("unmatched-link"));
            let description = std::iter::once(code)
                .chain(parts)
                .flat_map(|(name, value)| [name, value])
                .collect();
            let values = [
                Value::Form(Self::text("parked")),
                Value::Form(Self::symbol("van")),
                Value::Form(Self::form(FormKind::List(description))),
            ];
            let arguments = BuiltinFixture::arguments(&values, StepBudget::DEFAULT_LIMIT);
            WarnCall::new(&arguments).warning(&self.sources)
        }

        fn text_parts() -> [Vec<(&'static str, Form)>; 3] {
            [
                vec![(":label", Self::text("here"))],
                vec![
                    (":earlier", Self::symbol("bus")),
                    (":earlier-label", Self::text("before")),
                ],
                vec![(":suggest", Self::symbol("bus"))],
            ]
        }

        fn text(text: &str) -> Form {
            Self::form(FormKind::String(text.into()))
        }

        fn symbol(name: &str) -> Form {
            let Value::Form(symbol) = BuiltinFixture::symbol(name) else {
                panic!("a symbol is a form");
            };
            symbol
        }

        fn symbol_at(name: &str, span: Span) -> Form {
            Form::new(Self::symbol(name).kind().clone(), span)
        }

        fn form(kind: FormKind) -> Form {
            Form::new(kind, BuiltinFixture::span())
        }
    }

    #[test]
    fn a_warning_at_a_folder_refuses_each_part_that_needs_text() {
        for parts in WarningAt::text_parts() {
            let refusal = WarningAt::a_folder()
                .warn(&parts)
                .expect_err("the part is refused");
            assert_eq!(refusal.code(), Some(&DiagnosticCode::FAILURE_PART));
        }
    }

    #[test]
    fn a_refusal_at_a_folder_points_at_the_first_part_that_needs_text() {
        let first = Span::new(SourceId::new(0), 3..9);
        let label = WarningAt::symbol_at(":label", first);
        let refusal = WarningAt::a_folder()
            .warn_of(vec![
                (
                    WarningAt::symbol(":note"),
                    WarningAt::text("vans fill the lot"),
                ),
                (label, WarningAt::text("here")),
                (WarningAt::symbol(":suggest"), WarningAt::symbol("bus")),
            ])
            .expect_err("the part is refused");
        assert_eq!(refusal.primary().span(), first);
    }

    #[test]
    fn a_refusal_at_a_folder_points_at_an_earlier_part_before_its_label() {
        let first = Span::new(SourceId::new(0), 3..11);
        let earlier = WarningAt::symbol_at(":earlier", first);
        let refusal = WarningAt::a_folder()
            .warn_of(vec![
                (earlier, WarningAt::symbol("bus")),
                (
                    WarningAt::symbol(":earlier-label"),
                    WarningAt::text("before"),
                ),
            ])
            .expect_err("the part is refused");
        assert_eq!(refusal.primary().span(), first);
    }

    #[test]
    fn a_warning_at_a_file_takes_each_part_that_needs_text() {
        for parts in WarningAt::text_parts() {
            assert!(WarningAt::a_file().warn(&parts).is_ok());
        }
    }

    #[test]
    fn a_warning_at_a_folder_takes_a_note() {
        let warning = WarningAt::a_folder()
            .warn(&[(":note", WarningAt::text("vans fill the lot"))])
            .expect("a note needs no text");
        assert_eq!(warning.notes(), ["vans fill the lot"]);
    }
}
