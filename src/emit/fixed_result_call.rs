use super::emitted_code::EmittedCode;
use super::operator::RustText;
use super::runtime_callee::RuntimeCallee;

pub(super) struct FixedResultCall;

impl FixedResultCall {
    const ARGUMENT: &'static str = "{0}";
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

    pub(super) fn is_whole(template: &str) -> bool {
        Self::is_method_call(template)
            || Self::path_callee(template).is_some_and(Self::has_one_result_type)
    }

    fn is_method_call(template: &str) -> bool {
        template
            .strip_suffix("()")
            .and_then(|call| call.rsplit_once('.'))
            .is_some_and(|(receiver, method)| {
                Self::METHODS_WITH_ONE_RESULT_TYPE.contains(&method) && Self::is_receiver(receiver)
            })
    }

    fn is_receiver(text: &str) -> bool {
        text == Self::ARGUMENT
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
    }

    #[test]
    fn a_method_with_an_inferred_result_type_is_not_fixed() {
        assert!(!FixedResultCall::is_whole("{0}.into()"));
        assert!(!FixedResultCall::is_whole("{0}.chars().collect()"));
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
