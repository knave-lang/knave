use crate::types::result_literal_default::ResultLiteralDefault;

pub struct ResultLiteralDefaultProblems;

impl ResultLiteralDefaultProblems {
    pub fn note(default: &ResultLiteralDefault) -> String {
        let function = &default.function;
        format!(
            "the result of `{function}` defaulted to `{}`, because uses of `{function}` take its result as {}",
            default.default,
            Self::listed_uses(default)
        )
    }

    pub fn help(default: &ResultLiteralDefault) -> String {
        let function = &default.function;
        format!(
            "give `{function}` one result type with a `type` signature, such as `(type {function} {})`, and use that type at every call",
            default.signature
        )
    }

    fn listed_uses(default: &ResultLiteralDefault) -> String {
        default
            .use_types
            .iter()
            .map(|ty| format!("`{ty}`"))
            .collect::<Vec<_>>()
            .join(" and as ")
    }
}
