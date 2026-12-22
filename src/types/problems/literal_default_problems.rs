use crate::types::literal_default::LiteralDefault;
use crate::types::pasted_type::PastedType;

pub struct LiteralDefaultProblems;

impl LiteralDefaultProblems {
    pub fn note(default: &LiteralDefault, function: &str) -> String {
        format!(
            "`{}` defaulted to `{}`, because `{function}` is {}",
            default.parameter,
            default.default,
            Self::literal_uses(default)
        )
    }

    pub fn help(default: &LiteralDefault, function: &str) -> String {
        if default.values.is_empty() {
            return format!(
                "give `{function}` one parameter type with a `type` signature, such as `(type {function} {})`, and pass that type at every call",
                default.signature
            );
        }
        format!(
            "give `{function}` a type parameter with a `type` signature, such as `(type {function} {})`, so that each use takes its own type",
            default.generic_signature
        )
    }

    fn literal_uses(default: &LiteralDefault) -> String {
        let calls = (!default.calls.is_empty())
            .then(|| format!("called with {}", Self::listed_types(&default.calls)));
        let values = (!default.values.is_empty()).then(|| {
            format!(
                "passed as a value with {}",
                Self::listed_types(&default.values)
            )
        });
        calls
            .into_iter()
            .chain(values)
            .collect::<Vec<_>>()
            .join(" and ")
    }

    fn listed_types(types: &[PastedType]) -> String {
        types
            .iter()
            .map(|ty| format!("`{ty}`"))
            .collect::<Vec<_>>()
            .join(" and with ")
    }
}
