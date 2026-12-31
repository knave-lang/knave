use super::fixed_type_arguments::FixedTypeArguments;
use super::rust_type_rules::RustTypeRules;
use crate::types::TypedExpr;
use crate::types::stated_types::{SoughtNumber, StatedTypes};

pub(super) struct UntypedValues<'a> {
    stated: StatedTypes<RustTypeRules<'a>>,
}

impl<'a> UntypedValues<'a> {
    pub(super) fn new(rules: RustTypeRules<'a>) -> Self {
        Self {
            stated: StatedTypes::new(rules),
        }
    }

    pub(super) fn include(&self, value: &TypedExpr, sought: SoughtNumber<'_>) -> bool {
        !self.stated.include(value, sought)
    }

    pub(super) fn type_arguments_fixed_in(&self, call: &TypedExpr) -> FixedTypeArguments {
        FixedTypeArguments::new(self.stated.type_arguments_fixed_in(call))
    }
}
