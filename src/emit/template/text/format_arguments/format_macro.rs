use super::super::argument_start::ArgumentStart;
use super::super::macro_call::MacroCall;
use super::format_string::{FormatString, PassedArgument};

pub(super) struct FormatMacro {
    name: &'static str,
    format_string: usize,
}

impl FormatMacro {
    const CALL_OPENS: char = '(';
    const ALL: [Self; 18] = [
        Self::at("assert", 1),
        Self::at("assert_eq", 2),
        Self::at("assert_ne", 2),
        Self::at("debug_assert", 1),
        Self::at("debug_assert_eq", 2),
        Self::at("debug_assert_ne", 2),
        Self::at("eprint", 0),
        Self::at("eprintln", 0),
        Self::at("format", 0),
        Self::at("format_args", 0),
        Self::at("panic", 0),
        Self::at("print", 0),
        Self::at("println", 0),
        Self::at("todo", 0),
        Self::at("unimplemented", 0),
        Self::at("unreachable", 0),
        Self::at("write", 1),
        Self::at("writeln", 1),
    ];

    const fn at(name: &'static str, format_string: usize) -> Self {
        Self {
            name,
            format_string,
        }
    }

    pub(super) fn is_called_in(text: &str) -> bool {
        text.match_indices(Self::CALL_OPENS)
            .any(|(parenthesis, _)| {
                MacroCall::ending(&text[..parenthesis])
                    .is_some_and(|call| Self::named(call.name()).is_some())
            })
    }

    pub(super) fn called_at(start: &ArgumentStart<'_>) -> Option<&'static Self> {
        Self::named(start.open().callee()?)
    }

    pub(super) fn displays(&self, start: &ArgumentStart<'_>) -> bool {
        let Some(argument) = self.passed_argument(start) else {
            return false;
        };
        (start.open().text_at(self.format_string))
            .is_some_and(|text| !FormatString::new(text).points_at(&argument))
    }

    fn passed_argument<'t>(&self, start: &ArgumentStart<'t>) -> Option<PassedArgument<'t>> {
        let first_formatted = self.format_string + 1;
        let position = (start.open().passed_arguments()).checked_sub(first_formatted)?;
        Some(PassedArgument::new(position, start.name()))
    }

    fn named(name: &str) -> Option<&'static Self> {
        Self::ALL
            .iter()
            .find(|format_macro| format_macro.name == name)
    }
}
