mod literal_default;
#[allow(clippy::module_inception)]
mod literal_defaults;
mod literal_uses;
mod number_literals;
mod result_literal_default;

pub use literal_default::LiteralDefault;
pub use literal_defaults::LiteralDefaults;
pub(super) use number_literals::NumberLiterals;
pub use result_literal_default::ResultLiteralDefault;
