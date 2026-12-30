use std::rc::Rc;

use crate::types::enums::{VariantDefinition, VariantPayload};

pub struct PayloadLabel;

impl PayloadLabel {
    pub fn of(case: &VariantDefinition, field: usize) -> Rc<str> {
        match &case.payload {
            VariantPayload::Named(fields) => format!("{}.{}", case.name, fields[field].0).into(),
            _ => format!("{}.{field}", case.name).into(),
        }
    }
}
