use super::primitive::{PrimitiveType, RustPrimitive};
use super::template_expression::TemplateExpression;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromotedValue {
    Builtin,
    Other,
}

pub struct PromotedCalls;

impl PromotedCalls {
    const FUNCTIONS: [(&'static str, PromotedValue); 23] = [
        ("size_of", PromotedValue::Builtin),
        ("mem::size_of", PromotedValue::Builtin),
        ("std::mem::size_of", PromotedValue::Builtin),
        ("core::mem::size_of", PromotedValue::Builtin),
        ("align_of", PromotedValue::Builtin),
        ("mem::align_of", PromotedValue::Builtin),
        ("std::mem::align_of", PromotedValue::Builtin),
        ("core::mem::align_of", PromotedValue::Builtin),
        ("ptr::null", PromotedValue::Other),
        ("std::ptr::null", PromotedValue::Other),
        ("core::ptr::null", PromotedValue::Other),
        ("ptr::null_mut", PromotedValue::Other),
        ("std::ptr::null_mut", PromotedValue::Other),
        ("core::ptr::null_mut", PromotedValue::Other),
        ("Some", PromotedValue::Other),
        ("Option::Some", PromotedValue::Other),
        ("std::option::Option::Some", PromotedValue::Other),
        ("Ok", PromotedValue::Other),
        ("Result::Ok", PromotedValue::Other),
        ("std::result::Result::Ok", PromotedValue::Other),
        ("Err", PromotedValue::Other),
        ("Result::Err", PromotedValue::Other),
        ("std::result::Result::Err", PromotedValue::Other),
    ];
    const BOUNDS: [&'static str; 2] = ["max_value", "min_value"];
    const MACRO_CRATES: [&'static str; 2] = ["std", "core"];
    const LITERAL_MACROS: [(&'static str, PromotedValue); 9] = [
        ("cfg", PromotedValue::Builtin),
        ("column", PromotedValue::Builtin),
        ("concat", PromotedValue::Other),
        ("env", PromotedValue::Other),
        ("file", PromotedValue::Other),
        ("line", PromotedValue::Builtin),
        ("module_path", PromotedValue::Other),
        ("option_env", PromotedValue::Other),
        ("stringify", PromotedValue::Other),
    ];

    pub fn value(call: &TemplateExpression) -> Option<PromotedValue> {
        match call {
            TemplateExpression::Call(callee, _) => match callee.unwrapped() {
                TemplateExpression::Path(segments) => Self::function(segments),
                _ => None,
            },
            TemplateExpression::Macro(path, _) => Self::literal_macro(path),
            _ => None,
        }
    }

    pub fn is_a_call(expression: &TemplateExpression) -> bool {
        matches!(
            expression,
            TemplateExpression::Call(..)
                | TemplateExpression::MethodCall(..)
                | TemplateExpression::Macro(..)
        ) && Self::value(expression).is_none()
    }

    fn function(segments: &[&str]) -> Option<PromotedValue> {
        Self::listed(&Self::FUNCTIONS, &segments.join("::")).or_else(|| Self::bound(segments))
    }

    fn bound(segments: &[&str]) -> Option<PromotedValue> {
        match segments {
            [integer, name] if Self::is_integer(integer) && Self::BOUNDS.contains(name) => {
                Some(PromotedValue::Builtin)
            }
            _ => None,
        }
    }

    fn is_integer(name: &str) -> bool {
        RustPrimitive::named(name).is_some_and(PrimitiveType::is_integer)
    }

    fn literal_macro(path: &[&str]) -> Option<PromotedValue> {
        match path {
            [name] => Self::listed(&Self::LITERAL_MACROS, name),
            [library, name] if Self::MACRO_CRATES.contains(library) => {
                Self::listed(&Self::LITERAL_MACROS, name)
            }
            _ => None,
        }
    }

    fn listed(list: &[(&str, PromotedValue)], name: &str) -> Option<PromotedValue> {
        list.iter()
            .find(|(listed, _)| *listed == name)
            .map(|(_, value)| *value)
    }
}

#[cfg(test)]
mod tests {
    use super::{PromotedCalls, PromotedValue};
    use crate::core::ParsedTemplate;

    struct CallFixture;

    impl CallFixture {
        fn value(text: &str) -> Option<PromotedValue> {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            let operation = template.operation();
            let expression = operation.expression().expect("a supported template");
            PromotedCalls::value(expression.unwrapped())
        }
    }

    #[test]
    fn promotes_the_listed_paths() {
        for (text, value) in [
            ("size_of::<i64>()", PromotedValue::Builtin),
            ("std::mem::size_of::<i64>()", PromotedValue::Builtin),
            ("core::mem::align_of::<i64>()", PromotedValue::Builtin),
            ("i64::max_value()", PromotedValue::Builtin),
            ("u8::min_value()", PromotedValue::Builtin),
            ("std::ptr::null::<u8>()", PromotedValue::Other),
            ("Some({0})", PromotedValue::Other),
            ("Result::Ok({0})", PromotedValue::Other),
            ("line!()", PromotedValue::Builtin),
            ("core::cfg!(unix)", PromotedValue::Builtin),
            ("std::stringify!({0})", PromotedValue::Other),
        ] {
            assert_eq!(CallFixture::value(text), Some(value), "{text}");
        }
    }

    #[test]
    fn refuses_a_call_of_another_path() {
        for text in [
            "crate::rt::size_of({0})",
            "rt::null()",
            "Wrapper({0})",
            "crate::Some({0})",
            "String::max_value()",
            "f64::max_value()",
            "bool::min_value()",
            "i64::max()",
            "crate::line!()",
            "vec![{0}]",
            "{0}.len()",
            "({0})({1})",
        ] {
            assert_eq!(CallFixture::value(text), None, "{text}");
        }
    }

    #[test]
    fn promotes_the_bounds_of_every_integer_type() {
        for integer in [
            "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize",
        ] {
            for bound in ["max_value", "min_value"] {
                let text = format!("{integer}::{bound}()");
                assert_eq!(
                    CallFixture::value(&text),
                    Some(PromotedValue::Builtin),
                    "{text}"
                );
            }
        }
    }
}
