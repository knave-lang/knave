use std::rc::Rc;

use crate::core::{FieldLabel, Keyword};
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub(in crate::types) struct BoundedOwnerProblems<'b> {
    owner: &'b str,
    bound_fields: String,
}

impl<'b> BoundedOwnerProblems<'b> {
    pub(in crate::types) fn new(owner: &'b str, fields: &[Rc<str>]) -> Self {
        let marked: Vec<String> = (fields.iter())
            .map(|field| format!("`{}{field}`", Keyword::MARKER))
            .collect();
        Self {
            owner,
            bound_fields: marked.join(", "),
        }
    }

    pub(in crate::types) fn unbound_read(&self, label: &FieldLabel, span: Span) -> Diagnostic {
        let owner = self.owner;
        let field = &label.name;
        Diagnostic::error(
            DiagnosticCode::NO_FIELDS,
            format!(
                "no `has` bound on `{owner}` names `{}{field}`",
                Keyword::MARKER
            ),
            Label::new(
                span,
                format!("the bounds on `{owner}` read {}", self.bound_fields),
            ),
        )
        .with_help(format!(
            "add `(has {}{field} type)` to the bounds on `{owner}`",
            Keyword::MARKER
        ))
    }

    pub(in crate::types) fn sole_declarer_read(
        &self,
        label: &FieldLabel,
        declarer: &str,
        span: Span,
    ) -> Diagnostic {
        let owner = self.owner;
        let field = format!("{}{}", Keyword::MARKER, label.name);
        Diagnostic::error(
            DiagnosticCode::NO_FIELDS,
            format!("no `has` bound can read `{field}`: only `{declarer}` declares it"),
            Label::new(span, format!("the bounds on `{owner}` read {}", self.bound_fields)),
        )
        .with_help(format!(
            "read `{field}` where the value's type is `{declarer}`, and pass what it reads into this function"
        ))
    }

    pub(in crate::types) fn update(&self, span: Span) -> Diagnostic {
        let owner = self.owner;
        Diagnostic::error(
            DiagnosticCode::NO_FIELDS,
            format!("cannot update `{owner}` through its `has` bounds"),
            Label::new(
                span,
                format!("the bounds on `{owner}` only read {}", self.bound_fields),
            ),
        )
        .with_help("name the struct in the signature to build an updated copy")
    }
}
