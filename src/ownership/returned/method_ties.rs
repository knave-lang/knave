use crate::core::BindingId;
use crate::ownership::signatures::MethodLenders;
use crate::types::{DefinitionTable, TemplateTies, TypedExpr, TypedProgram};

pub struct MethodTies<'p> {
    program: &'p TypedProgram,
    lenders: MethodLenders<'p>,
}

impl<'p> MethodTies<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            lenders: MethodLenders::new(program),
        }
    }

    pub fn of(&self, callee: &TypedExpr) -> Option<TemplateTies> {
        let method = DefinitionTable::called_global(callee)?;
        if !self.has_a_receiver(method) {
            return None;
        }
        let lent: Vec<usize> = self.lenders.positions_of(method)?.into_iter().collect();
        Some(TemplateTies::new(&lent, &[]))
    }

    fn has_a_receiver(&self, method: BindingId) -> bool {
        let methods = self.program.declarations.traits().methods();
        (methods.get(&method)).is_some_and(|declared| declared.receiver.is_some())
    }
}
