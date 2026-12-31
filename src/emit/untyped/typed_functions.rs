use super::literal_suffixes::LiteralSuffixes;
use super::rust_type_rules::RustTypeRules;
use crate::emit::generic_callees::GenericCallees;
use crate::types::TypedExpr;
use crate::types::stated_types::StatedTypes;

pub(in crate::emit) struct TypedFunctions<'a> {
    stated: StatedTypes<RustTypeRules<'a>>,
}

impl<'a> TypedFunctions<'a> {
    pub(in crate::emit) fn beside_literals(
        function: &'a TypedExpr,
        callees: &GenericCallees<'a>,
        suffixes: &'a LiteralSuffixes,
    ) -> Self {
        let rules = RustTypeRules::new(function, (callees.program(), callees.plan()), suffixes)
            .with_closures_left_open();
        Self {
            stated: StatedTypes::new(rules),
        }
    }

    pub(super) fn include(&self, value: &TypedExpr) -> bool {
        self.stated.include_every_part_of(value)
    }
}
