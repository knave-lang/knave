use super::macro_arguments::MacroArguments;
use super::promoted_calls::PromotedCalls;
use super::template::ParsedTemplate;
use super::template_expression::TemplateExpression;

pub struct UnnamedValues;

impl UnnamedValues {
    pub fn may_be_made_by(template: &ParsedTemplate) -> bool {
        (template.operation().expression()).map_or(true, |expression| {
            Self::are_made_inside(expression.unwrapped())
        })
    }

    fn are_made_inside(expression: &TemplateExpression) -> bool {
        match expression {
            TemplateExpression::Macro(_, Ok(arguments)) => arguments.iter().any(Self::are_made_by),
            TemplateExpression::Macro(_, Err(_)) => true,
            _ => expression.children().into_iter().any(Self::are_made_by),
        }
    }

    fn are_made_by(expression: &TemplateExpression) -> bool {
        Self::is_an_unknown_call(expression) || Self::are_made_inside(expression)
    }

    fn is_an_unknown_call(expression: &TemplateExpression) -> bool {
        let is_known = match expression {
            TemplateExpression::Call(called, _) => called.placeholder().is_some(),
            TemplateExpression::Macro(path, _) => MacroArguments::evaluates_each(path),
            _ => false,
        };
        PromotedCalls::is_a_call(expression) && !is_known
    }
}

#[cfg(test)]
mod tests {
    use super::UnnamedValues;
    use crate::core::ParsedTemplate;

    struct UnnamedFixture;

    impl UnnamedFixture {
        fn makes_one(text: &str) -> bool {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            UnnamedValues::may_be_made_by(&template)
        }
    }

    #[test]
    fn a_call_inside_the_template_may_make_a_value() {
        for text in [
            "make(8).id",
            "{0}.clone().id",
            "{0}.push(make({1}))",
            "wrap!({0}).id",
            "println!(\"{{}}\", make({0}))",
            "{{ let held = make({0}); held.id }}",
            "std::ops::Range {{ start: {0}, end: {1} }}.start",
            "println!(\"{{}}\", {0} {0})",
        ] {
            assert!(UnnamedFixture::makes_one(text), "{text}");
        }
    }

    #[test]
    fn the_result_and_a_call_of_an_argument_are_named() {
        for text in [
            "make({0})",
            "{0}.len()",
            "wrap!({0}, 1)",
            "vec![{0}]",
            "{0}.id",
            "{0} + 1",
            "{0}.push({1}() + {2})",
            "{0}.push(Some({1}))",
            "{{ println!(\"{{}}\", {0}); {0} }}",
            "{0}.push(line!())",
        ] {
            assert!(!UnnamedFixture::makes_one(text), "{text}");
        }
    }
}
