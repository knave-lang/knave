use super::code_book::CodeBook;
use super::failure::FailureDescription;
use crate::diagnostic::{CodeStage, Diagnostic, RuleName};
use crate::interpret::arguments::Arguments;
use crate::interpret::warning_problems::WarningProblems;
use crate::interpret::{Value, Warnings};
use crate::reader::{Form, FormKind};
use crate::source::Span;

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

    pub fn report(&self, warnings: &mut dyn Warnings) -> Result<Value, Diagnostic> {
        let warning = self.warning(warnings)?;
        warnings.report_warning(warning);
        Ok(Value::Unit)
    }

    fn warning(&self, warnings: &dyn Warnings) -> Result<Diagnostic, Diagnostic> {
        self.expect_count_in_range()?;
        let message = self.arguments.string(Self::MESSAGE)?.to_string();
        let culprit = self.arguments.form(Self::CULPRIT)?.span();
        let help = self.help()?;
        let description = self.description()?;
        let rule = self.rule(&description)?;
        self.expect_parts_of(culprit, warnings)?;
        let failure = description.diagnostic(message, culprit, help);
        Ok(failure.into_lint_warning(rule))
    }

    fn expect_parts_of(&self, culprit: Span, warnings: &dyn Warnings) -> Result<(), Diagnostic> {
        if warnings.is_folder(culprit) {
            self.expect_no_text_part()
        } else {
            Ok(())
        }
    }

    fn expect_no_text_part(&self) -> Result<(), Diagnostic> {
        let parts = self.arguments.list_forms(self.description_position())?;
        match parts.iter().step_by(2).find(|part| Self::needs_text(part)) {
            Some(part) => Err(WarningProblems::text_part_at_a_folder(part.span())),
            None => Ok(()),
        }
    }

    fn needs_text(part: &Form) -> bool {
        FailureDescription::part_name(part)
            .is_some_and(|name| FailureDescription::TEXT_PARTS.contains(&name))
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
    use crate::interpret::{StepBudget, Value, Warnings};
    use crate::reader::{Form, FormKind};
    use crate::source::Span;

    struct WarningsAt {
        in_folder: bool,
        reported: Vec<Diagnostic>,
    }

    impl Warnings for WarningsAt {
        fn report_warning(&mut self, warning: Diagnostic) {
            self.reported.push(warning);
        }

        fn is_folder(&self, _culprit: Span) -> bool {
            self.in_folder
        }
    }

    impl WarningsAt {
        fn a_folder() -> Self {
            Self {
                in_folder: true,
                reported: Vec::new(),
            }
        }

        fn a_file() -> Self {
            Self {
                in_folder: false,
                ..Self::a_folder()
            }
        }

        fn warn(&mut self, parts: &[(&str, Form)]) -> Result<Value, Diagnostic> {
            let code = (":code", Self::symbol("unmatched-link"));
            let description = std::iter::once(&code)
                .chain(parts)
                .flat_map(|(name, value)| [Self::symbol(name), value.clone()])
                .collect();
            let values = [
                Value::Form(Self::text("parked")),
                Value::Form(Self::symbol("van")),
                Value::Form(Self::form(FormKind::List(description))),
            ];
            let arguments = BuiltinFixture::arguments(&values, StepBudget::DEFAULT_LIMIT);
            WarnCall::new(&arguments).report(self)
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

        fn form(kind: FormKind) -> Form {
            Form::new(kind, BuiltinFixture::span())
        }
    }

    #[test]
    fn a_warning_at_a_folder_refuses_each_part_that_needs_text() {
        for parts in WarningsAt::text_parts() {
            let mut warnings = WarningsAt::a_folder();
            let refusal = warnings.warn(&parts).expect_err("the part is refused");
            assert_eq!(refusal.code(), Some(&DiagnosticCode::FAILURE_PART));
            assert!(warnings.reported.is_empty());
        }
    }

    #[test]
    fn a_warning_at_a_file_takes_each_part_that_needs_text() {
        for parts in WarningsAt::text_parts() {
            let mut warnings = WarningsAt::a_file();
            warnings.warn(&parts).expect("the part is taken");
            assert_eq!(warnings.reported.len(), 1);
        }
    }

    #[test]
    fn a_warning_at_a_folder_takes_a_note() {
        let mut warnings = WarningsAt::a_folder();
        warnings
            .warn(&[(":note", WarningsAt::text("vans fill the lot"))])
            .expect("a note needs no text");
        assert_eq!(warnings.reported[0].notes(), ["vans fill the lot"]);
    }
}
