use super::declared_parts::DeclaredParts;
use super::part_moves::PartMoves;
use super::part_placement::PartPlacement;
use super::type_parts::TypeParts;
use super::value_part::ValuePart;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedStructExpr};

pub struct BuiltValue<'w> {
    built: &'w TypedExpr,
    declared: DeclaredParts<'w>,
}

impl<'w> BuiltValue<'w> {
    const SUCCESS: usize = 0;

    pub fn new(built: &'w TypedExpr, declared: DeclaredParts<'w>) -> Self {
        Self { built, declared }
    }

    pub fn parts(&self) -> Vec<(&'w TypedExpr, PartMoves)> {
        match &self.built.kind {
            TypedExprKind::Struct(
                TypedStructExpr::New(_, fields) | TypedStructExpr::Update(_, _, fields),
            ) => (fields.iter())
                .map(|field| (&field.1, self.declared.written_field(self.built, field)))
                .collect(),
            TypedExprKind::Variant(_, values, _) => (values.iter().enumerate())
                .map(|(written, value)| (value, self.declared.written_payload(self.built, written)))
                .collect(),
            TypedExprKind::Try { value, .. } => vec![(value, self.success_of(&value.ty))],
            _ => (self.built.children().into_iter())
                .map(|child| (child, PartMoves::spread()))
                .collect(),
        }
    }

    fn success_of(&self, tried: &Type) -> PartMoves {
        if ![tried, &self.built.ty].into_iter().any(TypeParts::exist_in) {
            return PartMoves::unchanged();
        }
        let success = TypeParts::of(tried)
            .inner()
            .get(Self::SUCCESS)
            .map(TypeParts::part);
        PartMoves::from(vec![PartPlacement::moving(
            success.unwrap_or(ValuePart::WHOLE),
            ValuePart::WHOLE,
        )])
    }
}
