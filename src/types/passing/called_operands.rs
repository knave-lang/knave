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
        (self.templates).read_registered(callee, false, |template| {
            template.read(false, |parsed, _| {
                OperandUse::may_be_unevaluated_in(parsed, position)
            }) && template.operand_use(position) == OperandUse::Unevaluated
        })
    }

    pub fn use_of(&self, callee: &TypedExpr, position: usize) -> OperandUse {
        (self.templates).read_registered(callee, OperandUse::Taken, |template| {
            template.operand_use(position)
        })
    }
}
