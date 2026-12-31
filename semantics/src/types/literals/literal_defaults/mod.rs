mod literal_default;
mod literal_default_problems;
#[allow(clippy::module_inception)]
mod literal_defaults;
mod literal_uses;
mod open_literals;
mod result_literal_default;
mod result_literal_default_problems;

pub(in crate::types) use literal_default::LiteralDefault;
pub(in crate::types) use literal_default_problems::LiteralDefaultProblems;
pub(in crate::types) use literal_defaults::LiteralDefaults;
pub(in crate::types) use open_literals::OpenLiterals;
#[cfg(test)]
use result_literal_default::ResultLiteralDefault;
