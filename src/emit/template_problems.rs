use super::template_error::TemplateError;

pub struct TemplateProblems;

impl TemplateProblems {
    pub const CLAUSES_WITHOUT_DEFINITION: &'static str =
        "a template with clauses needs a `def`, whose calls give the type that chooses a clause";

    pub fn unfilled(error: &TemplateError) -> String {
        match error {
            TemplateError::MissingArgument(placeholder) => {
                format!("`{}` has no matching argument", placeholder.written())
            }
            TemplateError::MissingTypeArgument(placeholder) => {
                format!("`{}` has no matching type argument", placeholder.written())
            }
            TemplateError::UnresolvedBinder(placeholder) => {
                format!("`{}` has no fresh name", placeholder.written())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TemplateProblems;
    use crate::core::{ParsedTemplate, Piece};
    use crate::emit::template_error::TemplateError;

    struct Placeholder;

    impl Placeholder {
        fn written(text: &str) -> Piece {
            let parsed = ParsedTemplate::parse(text).expect("a valid placeholder");
            parsed.pieces()[0].clone()
        }
    }

    #[test]
    fn an_unfilled_template_names_its_placeholder() {
        for (error, message) in [
            (
                TemplateError::MissingArgument(Placeholder::written("{&1}")),
                "`{&1}` has no matching argument",
            ),
            (
                TemplateError::MissingTypeArgument(Placeholder::written("{to}")),
                "`{to}` has no matching type argument",
            ),
            (
                TemplateError::MissingTypeArgument(Placeholder::written("{name to}")),
                "`{name to}` has no matching type argument",
            ),
            (
                TemplateError::UnresolvedBinder(Placeholder::written("{!left}")),
                "`{!left}` has no fresh name",
            ),
        ] {
            assert_eq!(TemplateProblems::unfilled(&error), message);
        }
    }
}
