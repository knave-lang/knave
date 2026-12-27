use super::{CalledOperands, ReadUsage};
use crate::types::templates::TemplateBorrows;
use crate::types::typed::{TypedArgument, TypedExpr};

pub struct ArgumentUsage<'t> {
    templates: &'t TemplateBorrows,
}

impl<'t> ArgumentUsage<'t> {
    pub fn new(templates: &'t TemplateBorrows) -> Self {
        Self { templates }
    }

    pub fn of(&self, callee: &TypedExpr, position: usize, argument: &TypedArgument) -> ReadUsage {
        if CalledOperands::new(self.templates).borrows(callee, position) {
            ReadUsage::Borrow
        } else {
            ReadUsage::of_argument(argument)
        }
    }
}
