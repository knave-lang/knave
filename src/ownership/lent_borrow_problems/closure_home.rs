use crate::types::{TypedDefinition, TypedExprKind};

#[derive(Clone, Copy)]
pub enum ClosureHome {
    Function,
    Value,
}

impl ClosureHome {
    pub fn of(definition: &TypedDefinition) -> Self {
        match definition.value.kind {
            TypedExprKind::Fn(_) => Self::Function,
            _ => Self::Value,
        }
    }

    pub fn needed_length(self) -> &'static str {
        match self {
            Self::Function => "outlives the function",
            Self::Value => "lasts for the whole program",
        }
    }
}
