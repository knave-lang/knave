use super::held_closures::HeldClosures;
use super::unnamed_type::UnnamedType;
use crate::types::Type;

pub(super) struct WrittenClosures {
    held: HeldClosures,
}

impl WrittenClosures {
    pub(super) fn new(held: HeldClosures) -> Self {
        Self { held }
    }

    pub(super) fn in_type(&self, ty: &Type) -> Type {
        Self::write(ty, &self.held)
    }

    fn write(ty: &Type, held: &HeldClosures) -> Type {
        match (ty, held) {
            (Type::Ref(..) | Type::Mut(..), _) => {
                ty.map_parts(|referent| Self::write(referent, held.referent()))
            }
            (_, HeldClosures::Borrowed(inner)) => Self::write(ty, inner),
            (Type::Function(..), HeldClosures::Closure(hold)) if !hold.needs_written_type() => {
                UnnamedType::placeholder()
            }
            (Type::Named(..), HeldClosures::Parts(parts)) => Self::write_parts(ty, parts),
            _ => ty.clone(),
        }
    }

    fn write_parts(ty: &Type, held: &[HeldClosures]) -> Type {
        let mut held = held.iter();
        ty.map_parts(|part| {
            (held.next()).map_or_else(|| part.clone(), |held| Self::write(part, held))
        })
    }
}
