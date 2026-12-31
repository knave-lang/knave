use super::function_type_ties::FunctionTypeTies;
use crate::core::BindingId;
use crate::types::{ReceiverKind, Type, TypedProgram};

pub(super) struct MethodTies<'p, 't> {
    program: &'p TypedProgram,
    method: BindingId,
    declared: &'t Type,
}

impl<'p, 't> MethodTies<'p, 't> {
    const RECEIVER: usize = 0;

    pub(super) fn new(program: &'p TypedProgram, method: BindingId, declared: &'t Type) -> Self {
        Self {
            program,
            method,
            declared,
        }
    }

    pub(super) fn tie(&self, position: usize) -> bool {
        let lifetimes = self.program.ownership.method_lifetimes.of(self.method);
        if lifetimes.shares_lifetime() {
            lifetimes.takes_shared_lifetime(position)
        } else {
            self.may_lend_by_elision(position)
                && FunctionTypeTies::new(self.program, self.declared).tie(position)
        }
    }

    fn may_lend_by_elision(&self, position: usize) -> bool {
        position == Self::RECEIVER || !self.borrows_its_receiver()
    }

    fn borrows_its_receiver(&self) -> bool {
        let methods = self.program.declarations.traits().methods();
        (methods.get(&self.method))
            .and_then(|method| method.receiver)
            .is_some_and(|receiver| receiver != ReceiverKind::Owned)
    }
}
