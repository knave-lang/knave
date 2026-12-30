use super::sought_number::SoughtNumber;
use super::stating_rules::StatingRules;
use super::type_reading::TypeReading;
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
}
