use super::template_error::TemplateError;

pub struct TemplateProblems;

impl TemplateProblems {
    pub fn unfilled(error: &TemplateError) -> String {
        match error {
            TemplateError::MissingArgument(index) => {
                format!("`{{{index}}}` has no matching argument")
            }
            TemplateError::MissingTypeArgument(name) => {
                format!("`{{{name}}}` has no matching type argument")
            }
            TemplateError::UnresolvedBinder(name) => {
                format!("`{{!{name}}}` has no fresh name")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TemplateProblems;
    use crate::emit::template_error::TemplateError;

    #[test]
    fn an_unfilled_template_names_its_placeholder() {
        for (error, message) in [
            (
                TemplateError::MissingArgument(1),
                "`{1}` has no matching argument",
            ),
            (
                TemplateError::MissingTypeArgument("to".to_string()),
                "`{to}` has no matching type argument",
            ),
            (
                TemplateError::UnresolvedBinder("left".to_string()),
                "`{!left}` has no fresh name",
            ),
        ] {
            assert_eq!(TemplateProblems::unfilled(&error), message);
        }
    }
}
