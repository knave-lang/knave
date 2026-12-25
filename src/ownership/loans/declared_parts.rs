use super::part_moves::PartMoves;
use super::type_moves::TypeMoves;
use super::type_parts::TypeParts;
use crate::core::{BindingId, BindingKind, FieldLabel, FieldSpelling, VariantInfo};
use crate::ownership::kept_borrows::KeptBorrows;
use crate::types::{
    FieldOrder, GenericParam, Type, TypedBinder, TypedExpr, TypedExprKind, TypedPattern,
    TypedPatternKind, TypedProgram, TypedStructExpr,
};

#[derive(Clone, Copy)]
pub struct DeclaredParts<'p> {
    program: &'p TypedProgram,
    kept: &'p dyn KeptBorrows,
}

struct DeclaredPart<'p> {
    whole: Type,
    part: &'p Type,
}

impl DeclaredPart<'_> {
    fn read(&self) -> PartMoves {
        TypeMoves::new(&self.whole, self.part).to_a_known_part()
    }

    fn written(&self) -> PartMoves {
        TypeMoves::new(self.part, &self.whole).to_a_known_part()
    }
}

impl<'p> DeclaredParts<'p> {
    pub fn new(program: &'p TypedProgram, kept: &'p dyn KeptBorrows) -> Self {
        Self { program, kept }
    }

    pub fn read_along(&self, place: &TypedExpr) -> PartMoves {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) = &place.kind else {
            return PartMoves::unchanged();
        };
        let moves = if !self.kept.tells_apart_the_parts_read_by(place) {
            PartMoves::spread()
        } else if Self::are_apart_in([&owner.ty, &place.ty]) {
            Self::moves(self.field(&owner.ty, label), DeclaredPart::read)
        } else {
            PartMoves::unchanged()
        };
        moves.after(&self.read_along(owner))
    }

    pub fn written_along(&self, place: &TypedExpr) -> PartMoves {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) = &place.kind else {
            return PartMoves::unchanged();
        };
        let moves = if Self::are_apart_in([&owner.ty, &place.ty]) {
            Self::moves(self.field(&owner.ty, label), DeclaredPart::written)
        } else {
            PartMoves::unchanged()
        };
        self.written_along(owner).after(&moves)
    }

    pub fn written_field(
        &self,
        structure: &TypedExpr,
        field: &(FieldLabel, TypedExpr),
    ) -> PartMoves {
        let (label, value) = field;
        if Self::are_apart_in([&structure.ty, &value.ty]) {
            Self::moves(self.field(&structure.ty, label), DeclaredPart::written)
        } else {
            PartMoves::unchanged()
        }
    }

    pub fn kept_field(&self, structure: &Type, name: &str) -> PartMoves {
        let Type::Named(binding, _) = structure else {
            return PartMoves::unchanged();
        };
        if !TypeParts::exist_in(structure) {
            return PartMoves::unchanged();
        }
        Self::moves(self.structure_field(*binding, name), |kept| {
            kept.written().after(&kept.read())
        })
    }

    pub fn written_payload(&self, built: &TypedExpr, written: usize) -> PartMoves {
        let TypedExprKind::Variant(variant, values, order) = &built.kind else {
            return PartMoves::unchanged();
        };
        if !Self::are_apart_in([&built.ty, &values[written].ty]) {
            return PartMoves::unchanged();
        }
        let position = FieldOrder::field_of(order, written);
        Self::moves(self.payload(*variant, position), DeclaredPart::written)
    }

    pub fn bound_by<'e>(
        &self,
        pattern: &'e TypedPattern,
        matched: &Type,
    ) -> Vec<(&'e TypedBinder, PartMoves)> {
        let binders = pattern.binders();
        let are_apart = (binders.iter()).any(|binder| Self::are_apart_in([matched, &binder.ty]));
        if are_apart {
            self.bound_after(&PartMoves::unchanged(), pattern)
        } else {
            (binders.into_iter())
                .map(|binder| (binder, PartMoves::unchanged()))
                .collect()
        }
    }

    fn bound_after<'e>(
        &self,
        moves: &PartMoves,
        pattern: &'e TypedPattern,
    ) -> Vec<(&'e TypedBinder, PartMoves)> {
        let inside = |parts: &'e [TypedPattern],
                      declared: &dyn Fn(usize) -> Option<DeclaredPart<'p>>| {
            (parts.iter().enumerate())
                .flat_map(|(position, part)| {
                    let inner = Self::moves(declared(position), DeclaredPart::read);
                    self.bound_after(&inner.after(moves), part)
                })
                .collect()
        };
        match &pattern.kind {
            TypedPatternKind::Bind(binder) => vec![(binder, moves.clone())],
            TypedPatternKind::Variant(variant, parts) => {
                inside(parts, &|position| self.payload(*variant, position))
            }
            TypedPatternKind::Struct(structure, parts) => inside(parts, &|position| {
                let definition = self
                    .program
                    .declarations
                    .types()
                    .structs()
                    .get(*structure)?;
                Some(DeclaredPart {
                    whole: Self::whole(*structure, &definition.params),
                    part: &definition.fields.get(position)?.1,
                })
            }),
            TypedPatternKind::Wildcard | TypedPatternKind::Literal(..) => Vec::new(),
        }
    }

    fn field(&self, owner: &Type, label: &FieldLabel) -> Option<DeclaredPart<'p>> {
        let Type::Named(binding, _) = Self::behind_references(owner) else {
            return None;
        };
        let types = self.program.declarations.types();
        if let FieldSpelling::Pair(position) = label.spelling {
            let definition = types.enums().get(*binding)?;
            let [variant] = definition.variants.as_slice() else {
                return None;
            };
            return Some(DeclaredPart {
                whole: Self::whole(*binding, &definition.params),
                part: position.part_of(&variant.payload_types()).copied()?,
            });
        }
        self.structure_field(*binding, &label.name)
    }

    fn structure_field(&self, structure: BindingId, name: &str) -> Option<DeclaredPart<'p>> {
        let definition = (self.program.declarations.types().structs()).get(structure)?;
        Some(DeclaredPart {
            whole: Self::whole(structure, &definition.params),
            part: definition.field(name)?,
        })
    }

    fn payload(&self, variant: BindingId, position: usize) -> Option<DeclaredPart<'p>> {
        let BindingKind::Variant(_, VariantInfo { owner, index, .. }) =
            self.program.bindings.get(variant).kind()
        else {
            return None;
        };
        let definition = self.program.declarations.types().enums().get(owner)?;
        Some(DeclaredPart {
            whole: Self::whole(owner, &definition.params),
            part: *definition.variants[index].payload_types().get(position)?,
        })
    }

    fn moves(
        declared: Option<DeclaredPart<'p>>,
        moved: impl FnOnce(&DeclaredPart<'p>) -> PartMoves,
    ) -> PartMoves {
        declared.map_or_else(PartMoves::spread, |declared| moved(&declared))
    }

    fn whole(binding: BindingId, params: &[GenericParam]) -> Type {
        let params = params.iter().map(|param| Type::Generic(param.id)).collect();
        Type::Named(binding, params)
    }

    fn are_apart_in(types: [&Type; 2]) -> bool {
        types.into_iter().any(TypeParts::exist_in)
    }

    fn behind_references(ty: &Type) -> &Type {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::behind_references(inner),
            _ => ty,
        }
    }
}
