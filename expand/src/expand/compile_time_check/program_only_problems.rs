use crate::core::BindingInfo;
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::interpret::InterpretProblems;
use crate::source::Span;

pub struct ProgramOnlyProblems;

impl ProgramOnlyProblems {
    const CODE_REPLACEMENTS: [(&'static str, &'static str, &'static str); 10] = [
        ("+", "number-add", "code"),
        ("-", "number-sub", "code"),
        ("<", "number-lt", "code"),
        ("<=", "number-le", "code"),
        (">", "number-gt", "code"),
        (">=", "number-ge", "code"),
        ("=", "value-eq", "code"),
        ("not", "bool-not", "code"),
        ("map", "map-list", "prelude/macros"),
        ("drop", "drop", "code"),
    ];

    pub fn definition(name: &str, used: Span, defined: Span) -> Diagnostic {
        let reason = format!("`{name}` is Rust code that runs in the program");
        Self::reached(name, used, Label::new(defined, reason))
    }

    pub fn expansion(name: &str, used: Span, defined: Span) -> Diagnostic {
        let reason = format!("`{name}` expands to Rust code that runs in the program");
        Self::reached(name, used, Label::new(defined, reason))
    }

    pub fn trait_method(method: &BindingInfo, used: Span) -> Diagnostic {
        let name = method.name();
        let reason = format!("`{name}` is a trait method, which runs in the program");
        let declared = method.span().unwrap_or(used);
        Self::reached(name, used, Label::new(declared, reason))
    }

    fn reached(name: &str, used: Span, reason: Label) -> Diagnostic {
        let diagnostic = Diagnostic::error(
            DiagnosticCode::PROGRAM_ONLY,
            format!("`{name}` belongs to the program, so macro code cannot run it"),
            Label::new(used, "macro code runs this"),
        )
        .with_label(reason)
        .with_help(InterpretProblems::RETURN_AS_CODE_HELP);
        match Self::code_replacement(name) {
            Some((replacement, module)) => diagnostic.with_help(format!(
                "in macro code, use `{replacement}` from `{module}` instead"
            )),
            None => diagnostic,
        }
    }

    fn code_replacement(name: &str) -> Option<(&'static str, &'static str)> {
        Self::CODE_REPLACEMENTS
            .iter()
            .find(|(program, _, _)| *program == name)
            .map(|(_, replacement, module)| (*replacement, *module))
    }
}
