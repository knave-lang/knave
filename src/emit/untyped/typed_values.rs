use super::literal_suffixes::LiteralSuffixes;
use super::rust_type_rules::RustTypeRules;
use crate::emit::generic_callees::GenericCallees;
use crate::types::stated_types::StatedTypes;
use crate::types::{TypedBinder, TypedExpr, TypedExprKind, TypedLeaf};

pub(in crate::emit) struct TypedValues<'a> {
    parameters: &'a [TypedBinder],
    stated: StatedTypes<RustTypeRules<'a>>,
}

impl<'a> TypedValues<'a> {
    pub(in crate::emit) fn beside_literals(
        definition: &'a TypedExpr,
        callees: &GenericCallees<'a>,
        suffixes: &'a LiteralSuffixes,
    ) -> Self {
        let parameters = match &definition.kind {
            TypedExprKind::Fn(function) => function.params.as_slice(),
            _ => &[],
        };
        let rules = RustTypeRules::new(definition, (callees.program(), callees.plan()), suffixes)
            .with_closures_left_open();
        Self {
            parameters,
            stated: StatedTypes::new(rules),
        }
    }

    pub(super) fn include_the_function(&self, value: &TypedExpr) -> bool {
        self.stated.include_every_part_of(value)
    }

    pub(super) fn include_the_parameter(&self, value: &TypedExpr) -> bool {
        let TypedExprKind::Leaf(TypedLeaf::Local(local)) = &value.kind else {
            return false;
        };
        (self.parameters.iter()).any(|parameter| parameter.binding == *local)
    }
}
