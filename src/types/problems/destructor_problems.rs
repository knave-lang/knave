use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub struct DestructorProblems;

pub struct DestructorSite<'n> {
    pub trait_name: &'n str,
    pub type_name: &'n str,
    pub span: Span,
}

pub struct TraitNeededByBody<'n> {
    pub name: &'n str,
    pub span: Option<Span>,
}

impl TraitNeededByBody<'_> {
    fn label(&self) -> Option<Label> {
        let used = self.span?;
        Some(Label::new(used, format!("this needs `{}`", self.name)))
    }
}

impl DestructorProblems {
    pub fn called(method: &str, span: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::DESTRUCTOR_CALL,
            format!("a program cannot call `{method}`"),
            Label::new(span, "this runs on its own when a value is dropped"),
        )
        .with_help("to drop a value early, end the `let` that binds it earlier")
    }

    pub fn one_instance(
        site: &DestructorSite<'_>,
        written: &str,
        every_instance: &str,
    ) -> Diagnostic {
        let DestructorSite {
            trait_name,
            type_name,
            span,
        } = site;
        Diagnostic::error(
            DiagnosticCode::DESTRUCTOR_OF_ONE_INSTANCE,
            format!("`{trait_name}` must cover every `{type_name}`"),
            Label::new(*span, format!("this covers only `{written}`")),
        )
        .with_help(format!("write `{every_instance}` here"))
    }

    pub fn needs_traits(
        site: &DestructorSite<'_>,
        parameter: &str,
        needed: &[TraitNeededByBody<'_>],
    ) -> Diagnostic {
        let DestructorSite {
            trait_name,
            type_name,
            span,
        } = site;
        let names: Vec<String> = (needed.iter())
            .map(|needed| format!("`{}`", needed.name))
            .collect();
        let diagnostic = Diagnostic::error(
            DiagnosticCode::DESTRUCTOR_NEEDS_TRAIT,
            format!(
                "`{trait_name}` of `{type_name}` cannot need {} of `{parameter}`",
                names.join(", ")
            ),
            Label::new(*span, format!("`{parameter}` can be any type here")),
        );
        (needed.iter())
            .filter_map(TraitNeededByBody::label)
            .fold(diagnostic, Diagnostic::with_label)
            .with_help(format!(
                "use only what works for every `{parameter}`, or define `{type_name}` with a concrete type in place of `{parameter}`"
            ))
    }

    pub fn copied(site: &DestructorSite<'_>, copy_trait: &str, copied: Span) -> Diagnostic {
        let DestructorSite {
            trait_name,
            type_name,
            span,
        } = site;
        Diagnostic::error(
            DiagnosticCode::COPY_WITH_DESTRUCTOR,
            format!("`{type_name}` cannot be `{copy_trait}`, because it has a destructor"),
            Label::new(copied, format!("this makes `{type_name}` `{copy_trait}`")),
        )
        .with_label(Label::new(*span, "the destructor is here"))
        .with_help(format!(
            "remove `{copy_trait}` and write `(clone ...)` where two places need the value, or remove the `{trait_name}` impl"
        ))
    }
}
