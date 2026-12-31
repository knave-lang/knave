use super::DefinitionLocals;
use crate::core::BindingId;
use crate::types::TypedLambda;

pub struct ParameterRebinder<'l, 'p> {
    locals: &'l mut DefinitionLocals<'p>,
}

impl<'l, 'p> ParameterRebinder<'l, 'p> {
    pub fn within(locals: &'l mut DefinitionLocals<'p>) -> Self {
        Self { locals }
    }

    pub fn rebind_changed_borrows_of(self, closure: &TypedLambda) -> Vec<BindingId> {
        let rebound: Vec<BindingId> = (closure.params.iter())
            .filter(|param| self.locals.program.borrow_lifetimes(&param.ty) > 0)
            .filter(|param| self.locals.is_changed(param))
            .map(|param| param.binding)
            .collect();
        self.locals.rebound.extend(&rebound);
        rebound
    }
}
