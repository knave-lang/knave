use crate::types::ty::Type;

pub(in crate::types) trait PairShapes {
    fn pair_of(&self, first: Type, second: Type) -> Type;
}
