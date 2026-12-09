use super::bound_locals::BoundLocals;
use super::kept_temporary_problems::KeptUntil;
use crate::core::BindingId;
use crate::types::TypedBinder;

#[derive(Clone, Copy)]
pub enum ResultScope<'e> {
    Statement,
    ReturnedBy(&'e [TypedBinder]),
}

impl ResultScope<'_> {
    pub fn kept_until(self) -> KeptUntil {
        match self {
            Self::Statement => KeptUntil::StatementEnd,
            Self::ReturnedBy(_) => KeptUntil::FunctionReturn,
        }
    }

    pub fn outlived_by(self, local: BindingId, bound_in_value: &BoundLocals) -> bool {
        match self {
            Self::Statement => !bound_in_value.binds(local),
            Self::ReturnedBy(parameters) => parameters
                .iter()
                .any(|parameter| parameter.binding == local),
        }
    }
}
