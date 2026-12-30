use super::sought_number::SoughtNumber;
use super::stating_rules::StatingRules;
use super::type_reading::TypeReading;
use crate::source::Span;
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

    pub fn literals_left_open(&self, definition: &TypedExpr) -> Vec<Span> {
        TypeReading::new(&self.rules, definition.span).literals_left_open(definition)
    }
}
