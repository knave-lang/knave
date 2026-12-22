use super::closure_hold::ClosureHold;
use super::held_closures::HeldClosures;
use super::type_parts::TypeParts;
use crate::types::Type;

pub(super) struct WrittenClosures {
    held: HeldClosures,
}

impl WrittenClosures {
    pub(super) fn new(held: HeldClosures) -> Self {
        Self { held }
    }

    pub(super) fn in_type(&self, ty: &Type) -> Type {
        Self::write(ty, self.held.marked())
    }

    fn write(ty: &Type, marked: &Type) -> Type {
        match (ty, marked) {
            (Type::Function(..), Type::Var(marker))
                if !ClosureHold::marked(*marker).needs_written_type() =>
            {
                marked.clone()
            }
            _ => TypeParts::changed_beside(ty, marked, Self::write),
        }
    }
}
