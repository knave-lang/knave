use super::runtime_callee::RuntimeCallee;
use super::written_callee::WrittenCallee;
use crate::core::{ParsedTemplate, TemplateExpression};
use crate::emit::emitted_code::EmittedCode;
use crate::emit::operator::RustText;

pub(super) struct FixedResultCall;

impl FixedResultCall {
    const ARGUMENTS: [&'static str; 2] = ["{0}", "{&0}"];
    const FORMAT_MACRO: &'static str = "format!";
    const METHODS_WITH_ONE_RESULT_TYPE: [&'static str; 7] = [
        "as_str",
        "is_empty",
        "len",
        "to_lowercase",
        "to_string",
        "to_uppercase",
        "trim",
    ];
    const METHODS_WITH_A_WRITTEN_RESULT_TYPE: [&'static str; 4] =
        ["collect", "parse", "product", "sum"];

    pub(super) fn is_whole(template: &str) -> bool {
        Self::is_method_call(template)
            || Self::is_method_call_with_a_written_result(template)
            || Self::path_callee(template).is_some_and(Self::has_one_result_type)
    }

    fn is_method_call(template: &str) -> bool {
        Self::receiver_and_method(template).is_some_and(|(receiver, method)| {
            Self::METHODS_WITH_ONE_RESULT_TYPE.contains(&method) && Self::is_receiver(receiver)
        })
    }

    fn is_method_call_with_a_written_result(template: &str) -> bool {
        Self::receiver_and_method(template)
            .map(|(_, method)| WrittenCallee::of(method))
            .is_some_and(|method| {
                Self::METHODS_WITH_A_WRITTEN_RESULT_TYPE.contains(&method.path())
                    && method.writes_every_type()
                    && Self::is_one_method_call(template)
            })
    }

    fn receiver_and_method(template: &str) -> Option<(&str, &str)> {
        template.strip_suffix("()")?.rsplit_once('.')
    }

    fn is_one_method_call(template: &str) -> bool {
        ParsedTemplate::parse(template).is_ok_and(|parsed| {
            matches!(
                parsed.operation().expression(),
                Ok(TemplateExpression::MethodCall(..))
            )
        })
    }

    fn is_receiver(text: &str) -> bool {
        Self::ARGUMENTS.contains(&text)
            || Self::is_string_literal(text)
            || Self::is_whole(text)
            || Self::path_callee(text).is_some_and(Self::is_runtime_item)
    }

    fn is_string_literal(text: &str) -> bool {
        text.strip_prefix('"')
            .and_then(|text| text.strip_suffix('"'))
            .is_some_and(|content| {
                let unescaped = content.replace(r"\\", "").replace(r#"\""#, "");
                !unescaped.contains('"')
            })
    }

    fn path_callee(template: &str) -> Option<&str> {
        let (callee, arguments) = template.strip_suffix(')')?.split_once('(')?;
        RustText::new(arguments)
            .closes_every_delimiter()
            .then_some(callee)
    }

    fn has_one_result_type(callee: &str) -> bool {
        callee == Self::FORMAT_MACRO
            || RuntimeCallee::of(callee).is_some_and(|callee| callee.has_one_result_type())
    }

    fn is_runtime_item(callee: &str) -> bool {
        callee.starts_with(EmittedCode::RUNTIME_PATH)
    }
}

#[cfg(test)]
mod tests {
    use super::FixedResultCall;

    #[test]
    fn a_method_with_one_result_type_is_fixed() {
        assert!(FixedResultCall::is_whole("{0}.len()"));
        assert!(FixedResultCall::is_whole("{0}.to_string()"));
        assert!(FixedResultCall::is_whole("{&0}.as_str()"));
    }

    #[test]
    fn a_method_with_an_inferred_result_type_is_not_fixed() {
        assert!(!FixedResultCall::is_whole("{0}.into()"));
        assert!(!FixedResultCall::is_whole("{0}.chars().collect()"));
    }

    #[test]
    fn a_method_with_a_written_result_type_is_fixed() {
        for template in [
            "{0}.parse::<{target}>()",
            "{0}.into_iter().map(|each| each + 1).sum::<{a}>()",
            "std::iter::empty::<{a}>().product::<{a}>()",
            "{0}.into_iter().collect::<Vec<{a}>>()",
        ] {
            assert!(FixedResultCall::is_whole(template), "{template}");
        }
    }

    #[test]
    fn a_method_that_leaves_its_result_type_to_inference_is_not_fixed() {
        assert!(!FixedResultCall::is_whole("{0}.parse()"));
        assert!(!FixedResultCall::is_whole("{0}.sum::<_>()"));
        assert!(!FixedResultCall::is_whole(
            "{0}.into_iter().collect::<Vec<_>>()"
        ));
    }

    #[test]
    fn a_written_result_type_inside_another_expression_is_not_fixed() {
        for template in [
            "|text| text.parse::<{a}>()",
            "1 << {0}.sum::<{a}>()",
            "!{0}.sum::<{a}>()",
            "{0}.parse::<{a}>().ok()",
        ] {
            assert!(!FixedResultCall::is_whole(template), "{template}");
        }
    }

    #[test]
    fn a_turbofish_of_an_unknown_callee_is_not_fixed() {
        assert!(!FixedResultCall::is_whole(
            "std::panic::panic_any::<{a}>({0})"
        ));
        assert!(!FixedResultCall::is_whole("{0}.convert_to::<{a}>()"));
    }

    #[test]
    fn a_runtime_call_is_fixed_only_when_its_turbofish_writes_the_result() {
        assert!(FixedResultCall::is_whole(
            "crate::rt::convert::<{to}, _>({0})"
        ));
        assert!(!FixedResultCall::is_whole(
            "crate::rt::convert::<_, {a}>({0})"
        ));
    }

    #[test]
    fn a_method_of_a_string_literal_is_fixed() {
        assert!(FixedResultCall::is_whole(r#""Leaf".to_string()"#));
        assert!(FixedResultCall::is_whole(r#""a \"b\" \\".to_string()"#));
    }

    #[test]
    fn a_method_of_another_receiver_is_not_fixed() {
        assert!(!FixedResultCall::is_whole("{0}.lock().unwrap().len()"));
        assert!(!FixedResultCall::is_whole(r#""a" + "b".to_string()"#));
        assert!(!FixedResultCall::is_whole("&{0}.to_string()"));
        assert!(!FixedResultCall::is_whole("Default::default().to_string()"));
    }

    #[test]
    fn a_method_of_another_fixed_call_is_fixed() {
        assert!(FixedResultCall::is_whole("{0}.trim().len()"));
    }

    #[test]
    fn a_method_of_a_runtime_call_is_fixed() {
        assert!(FixedResultCall::is_whole(
            "crate::rt::Shown({0}).to_string()"
        ));
    }

    #[test]
    fn an_expression_without_a_call_is_not_fixed() {
        assert!(!FixedResultCall::is_whole("1.0 / 3.0"));
    }

    #[test]
    fn a_runtime_call_is_fixed() {
        assert!(FixedResultCall::is_whole("crate::rt::length({0}.len())"));
    }

    #[test]
    fn a_runtime_call_with_an_inferred_result_is_fixed_only_as_a_receiver() {
        assert!(!FixedResultCall::is_whole("crate::rt::max({0}, 0.0)"));
        assert!(FixedResultCall::is_whole(
            "crate::rt::max({0}, 0.0).to_string()"
        ));
    }

    #[test]
    fn a_call_on_the_result_of_a_runtime_call_is_not_fixed() {
        assert!(!FixedResultCall::is_whole(
            "crate::rt::lines({0}).collect()"
        ));
        assert!(!FixedResultCall::is_whole("crate::rt::count({0}) as _"));
    }

    #[test]
    fn a_format_call_is_fixed() {
        assert!(FixedResultCall::is_whole(r#"format!("a) {}", {0})"#));
    }

    #[test]
    fn a_call_of_another_path_is_not_fixed() {
        assert!(!FixedResultCall::is_whole("Default::default()"));
        assert!(!FixedResultCall::is_whole("From::from({0})"));
    }
}
