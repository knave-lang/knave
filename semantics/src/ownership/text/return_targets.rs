use super::slot_owner::SlotOwner;
use super::text_program::TextProgram;
use crate::core::BindingId;
use crate::types::Type;

#[derive(Clone)]
pub struct ReturnTarget {
    pub owner: SlotOwner,
    pub ty: Type,
}

pub struct ReturnTargets {
    function: ReturnTarget,
    closures: Vec<ReturnTarget>,
}

impl ReturnTargets {
    pub fn of(function: BindingId, program: &TextProgram<'_>) -> Self {
        Self {
            function: ReturnTarget {
                owner: SlotOwner::Result(function),
                ty: Self::result_type(function, program),
            },
            closures: Vec::new(),
        }
    }

    fn result_type(function: BindingId, program: &TextProgram<'_>) -> Type {
        match (program.definitions().get(function)).map(|definition| &definition.value.ty) {
            Some(Type::Function(_, _, result)) => result.as_ref().clone(),
            _ => Type::unit(),
        }
    }

    pub fn enter(&mut self, closure: ReturnTarget) {
        self.closures.push(closure);
    }

    pub fn leave(&mut self) {
        self.closures.pop();
    }

    pub fn function(&self) -> &ReturnTarget {
        &self.function
    }

    pub fn innermost(&self) -> &ReturnTarget {
        self.closures.last().unwrap_or(&self.function)
    }
}
