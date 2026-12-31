use rustc_hash::FxHashSet;

use super::sought_number::SoughtNumber;
use super::stating_rules::StatingRules;
use super::type_reading::TypeReading;
use crate::source::Span;
use crate::types::ty::GenericId;
use crate::types::typed::TypedExpr;

pub struct StatedTypes<R> {
    rules: R,
}

impl<R: StatingRules> StatedTypes<R> {
    pub fn new(rules: R) -> Self {
        Self { rules }
    }

    pub fn include(&self, value: &TypedExpr, sought: SoughtNumber<'_>) -> bool {
        TypeReading::new(&self.rules, value.span).states(value, sought)
    }

    pub fn include_every_part_of(&self, value: &TypedExpr) -> bool {
        TypeReading::new(&self.rules, value.span).states_every_part_of(value)
    }

    pub fn type_arguments_fixed_in(&self, call: &TypedExpr) -> FxHashSet<(Span, GenericId)> {
        TypeReading::new(&self.rules, call.span).type_arguments_fixed_in(call)
    }

    pub fn literals_left_open(&self, definition: &TypedExpr) -> Vec<Span> {
        TypeReading::new(&self.rules, definition.span).literals_left_open(definition)
    }
}
