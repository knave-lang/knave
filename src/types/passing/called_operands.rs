use crate::core::OperandUse;
use crate::types::templates::TemplateBorrows;
use crate::types::typed::TypedExpr;

pub struct CalledOperands<'t> {
    templates: &'t TemplateBorrows,
}

impl<'t> CalledOperands<'t> {
    pub fn new(templates: &'t TemplateBorrows) -> Self {
        Self { templates }
    }

    pub fn borrows(&self, callee: &TypedExpr, position: usize) -> bool {
        (self.templates).read_template(callee, false, |parsed, _| parsed.borrows(position))
    }

    pub fn receives(&self, callee: &TypedExpr, position: usize) -> bool {
        (self.templates).read_template(callee, false, |parsed, _| parsed.receives(position))
    }

    pub fn leaves_out(&self, callee: &TypedExpr, position: usize) -> bool {
        let is_written = (self.templates).read_template(callee, true, |parsed, _| {
            parsed.placeholders().any(|written| written == position)
        });
        !is_written && self.use_of(callee, position) == OperandUse::Untouched
    }

    pub fn use_of(&self, callee: &TypedExpr, position: usize) -> OperandUse {
        (self.templates).read_registered(callee, OperandUse::Taken, |template| {
            template.operand_use(position)
        })
    }
}
