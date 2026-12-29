use crate::types::literal_defaults::LiteralDefault;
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

    pub fn help(function: &str) -> String {
        format!(
            "give `{function}` one parameter type with a `type` signature, and pass that type at every use"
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
