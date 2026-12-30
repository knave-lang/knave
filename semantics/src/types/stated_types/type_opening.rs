use rustc_hash::FxHashMap;

use super::type_holes::TypeHoles;
use super::written_numbers::WrittenNumbers;
use crate::types::ty::Type;

pub(super) struct TypeOpening {
    opens: fn(&Type) -> bool,
    kept: WrittenNumbers,
    holes: FxHashMap<Type, Type>,
}

impl TypeOpening {
    pub(super) fn known(ty: &Type, holes: &mut TypeHoles<'_>) -> Type {
        Self::of(|part| matches!(part, Type::Var(_))).open(ty, holes)
    }

    pub(super) fn of_numbers() -> Self {
        Self::of(|part| match part {
            Type::Primitive(primitive) => primitive.is_integer() || primitive.is_float(),
            Type::Generic(_) | Type::Var(_) => true,
            _ => false,
        })
    }

    pub(super) fn of_numbers_except(kept: WrittenNumbers) -> Self {
        Self {
            kept,
            ..Self::of_numbers()
        }
    }

    fn of(opens: fn(&Type) -> bool) -> Self {
        Self {
            opens,
            kept: WrittenNumbers::default(),
            holes: FxHashMap::default(),
        }
    }

    pub(super) fn open(&mut self, ty: &Type, holes: &mut TypeHoles<'_>) -> Type {
        if (self.opens)(ty) && !self.kept.include(ty) {
            return (self.holes.entry(ty.clone()))
                .or_insert_with(|| holes.hole())
                .clone();
        }
        ty.map_parts(|part| self.open(part, holes))
    }
}
