use super::primitive::{PrimitiveType, RustPrimitive};
use super::template_expression::TemplateExpression;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PromotedValue {
    Builtin,
    Other,
}

struct PromotedFunction {
    name: &'static [&'static str],
    certain_owners: CertainOwners,
    value: PromotedValue,
}

enum CertainOwners {
    Paths(&'static [&'static [&'static str]]),
    IntegerTypes,
    Nothing,
}

impl PromotedFunction {
    const MEMORY: CertainOwners =
        CertainOwners::Paths(&[&[], &["mem"], &["std", "mem"], &["core", "mem"]]);
    const POINTER: CertainOwners =
        CertainOwners::Paths(&[&["ptr"], &["std", "ptr"], &["core", "ptr"]]);
    const OPTION: CertainOwners =
        CertainOwners::Paths(&[&[], &["Option"], &["std", "option", "Option"]]);
    const RESULT: CertainOwners =
        CertainOwners::Paths(&[&[], &["Result"], &["std", "result", "Result"]]);

    const ALL: [Self; 12] = [
        Self::builtin(&["size_of"], Self::MEMORY),
        Self::builtin(&["align_of"], Self::MEMORY),
        Self::builtin(&["max_value"], CertainOwners::IntegerTypes),
        Self::builtin(&["min_value"], CertainOwners::IntegerTypes),
        Self::other(&["null"], Self::POINTER),
        Self::other(&["null_mut"], Self::POINTER),
        Self::other(&["Some"], Self::OPTION),
        Self::other(&["Ok"], Self::RESULT),
        Self::other(&["Err"], Self::RESULT),
        Self::other(&["RangeInclusive", "new"], CertainOwners::Nothing),
        Self::other(&["RawWaker", "new"], CertainOwners::Nothing),
        Self::other(&["RawWakerVTable", "new"], CertainOwners::Nothing),
    ];

    const fn builtin(name: &'static [&'static str], certain_owners: CertainOwners) -> Self {
        Self {
            name,
            certain_owners,
            value: PromotedValue::Builtin,
        }
    }

    const fn other(name: &'static [&'static str], certain_owners: CertainOwners) -> Self {
        Self {
            name,
            certain_owners,
            value: PromotedValue::Other,
        }
    }

    fn is_certainly(&self, path: &[&str]) -> bool {
        (path.strip_suffix(self.name)).is_some_and(|owner| self.certain_owners.include(owner))
    }

    fn may_be(&self, path: &[&str]) -> bool {
        path.ends_with(self.name)
    }
}

impl CertainOwners {
    fn include(&self, owner: &[&str]) -> bool {
        match self {
            Self::Paths(paths) => paths.contains(&owner),
            Self::IntegerTypes => matches!(owner, [name] if Self::is_integer(name)),
            Self::Nothing => false,
        }
    }

    fn is_integer(name: &str) -> bool {
        RustPrimitive::named(name).is_some_and(PrimitiveType::is_integer)
    }
}

pub struct PromotedCalls;

impl PromotedCalls {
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

    pub fn may_include(function: &[&str]) -> bool {
        PromotedFunction::ALL
            .iter()
            .any(|promoted| promoted.may_be(function))
            || function
                .last()
                .is_none_or(|name| Self::is_a_tuple_struct(name))
    }

    fn is_a_tuple_struct(name: &str) -> bool {
        name.starts_with(|first: char| first.is_ascii_uppercase())
    }

    fn function(path: &[&str]) -> Option<PromotedValue> {
        PromotedFunction::ALL
            .iter()
            .find(|promoted| promoted.is_certainly(path))
            .map(|promoted| promoted.value)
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
            "RangeInclusive::new({0}, {1})",
            "RawWaker::new({0}, {1})",
            "RawWakerVTable::new({0}, {1}, {2}, {3})",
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
