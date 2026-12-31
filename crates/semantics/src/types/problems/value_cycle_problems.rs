use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub struct ValueCycleProblems;

impl ValueCycleProblems {
    pub fn reads_itself(definition: &str, span: Span) -> Diagnostic {
        let label = Label::new(
            span,
            format!("this reads `{definition}` before it has a value"),
        );
        Self::needs_itself(definition, label)
            .with_help(format!("write a value that does not read `{definition}`"))
    }

    pub fn read_each_other(first: &str, reads: impl IntoIterator<Item = Label>) -> Diagnostic {
        let mut labels = reads.into_iter();
        let primary = labels.next().expect("a cycle holds a read");
        labels
            .fold(Self::needs_itself(first, primary), Diagnostic::with_label)
            .with_help("write one of these values without the name marked in it")
    }

    pub fn read(user: &str, used: &str, span: Span) -> Label {
        Label::new(span, format!("the value of `{user}` needs `{used}`"))
    }

    fn needs_itself(definition: &str, label: Label) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::VALUE_CYCLE,
            format!("the value of `{definition}` needs itself"),
            label,
        )
    }
}
