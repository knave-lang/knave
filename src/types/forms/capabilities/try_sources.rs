use crate::types::try_source::TrySource;
use crate::types::ty::Type;

pub(in crate::types) trait TrySources {
    fn try_source(&self, operand: &Type) -> Option<TrySource>;
}
