use super::emitted_code::EmittedCode;
use super::operator::RustText;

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
        Self::is_method_call(template) || Self::is_path_call(template)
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
        text == Self::ARGUMENT || Self::is_string_literal(text) || Self::is_whole(text)
    }

    fn is_string_literal(text: &str) -> bool {
        text.strip_prefix('"')
            .and_then(|text| text.strip_suffix('"'))
            .is_some_and(|content| {
                let unescaped = content.replace(r"\\", "").replace(r#"\""#, "");
                !unescaped.contains('"')
            })
    }

    fn is_path_call(template: &str) -> bool {
        template
            .strip_suffix(')')
            .and_then(|call| call.split_once('('))
            .is_some_and(|(callee, arguments)| {
                Self::has_one_result_type(callee)
                    && RustText::new(arguments).closes_every_delimiter()
            })
    }

    fn has_one_result_type(callee: &str) -> bool {
        callee == Self::FORMAT_MACRO || callee.starts_with(EmittedCode::RUNTIME_PATH)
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
