use super::constructed_types::ConstructedTypes;
use super::type_holes::TypeHoles;
use crate::core::BindingId;
use crate::types::ty::Type;
use crate::types::typed::{TypedPattern, TypedPatternKind};

pub(super) struct PatternNames<'n, 'p> {
    constructed: &'n ConstructedTypes<'p>,
    holes: &'n mut TypeHoles<'p>,
}

impl<'n, 'p> PatternNames<'n, 'p> {
    pub(super) fn new(constructed: &'n ConstructedTypes<'p>, holes: &'n mut TypeHoles<'p>) -> Self {
        Self { constructed, holes }
    }

    pub(super) fn of(&mut self, pattern: &TypedPattern, matched: &Type) -> Vec<(BindingId, Type)> {
        match &pattern.kind {
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => Vec::new(),
            TypedPatternKind::Bind(binder) => vec![(binder.binding, matched.clone())],
            TypedPatternKind::Variant(variant, parts) => {
                let constructed = self.constructed.variant(*variant, self.holes);
                self.of_parts(parts, constructed, matched)
            }
            TypedPatternKind::Struct(structure, parts) => {
                let constructed = self.constructed.structure(*structure, self.holes);
                self.of_parts(parts, constructed, matched)
            }
        }
    }

    fn of_parts(
        &mut self,
        parts: &[TypedPattern],
        (owner, types): (Type, Vec<Type>),
        matched: &Type,
    ) -> Vec<(BindingId, Type)> {
        self.holes.meet(&owner, matched);
        (parts.iter().zip(&types))
            .flat_map(|(part, ty)| self.of(part, ty))
            .collect()
    }
}
