use super::template_expression::TemplateExpression;

pub struct UnpromotedCalls;

impl UnpromotedCalls {
    const PROMOTED_FUNCTIONS: [&'static str; 6] = [
        "align_of",
        "max_value",
        "min_value",
        "null",
        "null_mut",
        "size_of",
    ];
    const PROMOTED_CONSTRUCTORS: [&'static str; 3] =
        ["RangeInclusive", "RawWaker", "RawWakerVTable"];
    const BUILDING_MACROS: [&'static str; 2] = ["format", "vec"];

    pub fn include(expression: &TemplateExpression) -> bool {
        match expression {
            TemplateExpression::MethodCall(..) => true,
            TemplateExpression::Macro(path, _) => {
                matches!(path.as_slice(), [name] if Self::BUILDING_MACROS.contains(name))
            }
            TemplateExpression::Call(callee, _) => match callee.unwrapped() {
                TemplateExpression::Path(segments) => !Self::may_promote(segments),
                _ => false,
            },
            _ => false,
        }
    }

    fn may_promote(function: &[&str]) -> bool {
        match function {
            [.., constructed, "new"] => Self::PROMOTED_CONSTRUCTORS.contains(constructed),
            [.., name] => Self::PROMOTED_FUNCTIONS.contains(name) || Self::is_a_tuple_struct(name),
            [] => true,
        }
    }

    fn is_a_tuple_struct(name: &str) -> bool {
        name.starts_with(|first: char| first.is_ascii_uppercase())
    }
}

#[cfg(test)]
mod tests {
    use super::UnpromotedCalls;
    use crate::core::ParsedTemplate;

    struct CallFixture;

    impl CallFixture {
        fn is_included(text: &str) -> bool {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            let operation = template.operation();
            let expression = operation.expression().expect("a supported template");
            UnpromotedCalls::include(expression.unwrapped())
        }
    }

    #[test]
    fn includes_each_call_that_runs() {
        for text in [
            "{0}.len()",
            "format!(\"{{}}\", {0})",
            "vec![1]",
            "crate::rt::length({0})",
            "String::new()",
            "new()",
        ] {
            assert!(CallFixture::is_included(text), "{text}");
        }
    }

    #[test]
    fn leaves_out_each_expression_that_rust_may_promote() {
        for text in [
            "7",
            "{0}",
            "i64::max_value()",
            "<i64>::max_value()",
            "std::primitive::i64::min_value()",
            "size_of::<i64>()",
            "std::ops::RangeInclusive::new(1, 2)",
            "Wrapping({0})",
            "std::num::Wrapping(7)",
            "({0})(7)",
            "line!()",
            "println!(\"{{}}\", {0})",
            "crate::format!()",
        ] {
            assert!(!CallFixture::is_included(text), "{text}");
        }
    }
}
