use crate::types::Type;

pub struct LoanCarriers;

impl LoanCarriers {
    pub fn include(ty: &Type) -> bool {
        match ty {
            Type::Named(_, arguments) => arguments.iter().any(Self::is_a_closure),
            _ => Self::is_a_closure(ty),
        }
    }

    fn is_a_closure(ty: &Type) -> bool {
        matches!(ty, Type::Function(..))
    }
}
