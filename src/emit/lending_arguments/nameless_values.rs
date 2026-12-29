use crate::core::{FieldLabel, PlaceholderValue};
use crate::types::{
    LentPlaces, PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
    TypedStructExpr, WrittenBorrows,
};

pub(super) struct NamelessValues<'p> {
    program: &'p TypedProgram,
    places: LentPlaces<'p>,
}

impl<'p> NamelessValues<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            places: LentPlaces::new(program),
        }
    }

    pub(super) fn are_lent_to(&self, call: PassedCall) -> bool {
        (call.arguments.iter()).any(|argument| {
            self.are_borrowed_by(&argument.value)
                || self.is_lent(argument) && self.include(&argument.value)
        })
    }

    pub(super) fn are_borrowed_by(&self, value: &TypedExpr) -> bool {
        matches!(value.kind, TypedExprKind::Borrow(..))
            && self.include(WrittenBorrows::beneath_every_layer(value))
    }

    pub(super) fn passed_to(&self, call: PassedCall) -> Vec<PlaceholderValue> {
        (call.arguments.iter())
            .map(|argument| self.placeholder_value(argument))
            .collect()
    }

    fn placeholder_value(&self, argument: &TypedArgument) -> PlaceholderValue {
        let value = &argument.value;
        if matches!(value.kind, TypedExprKind::Leaf(TypedLeaf::Literal(_))) {
            PlaceholderValue::Literal
        } else if self.is_lent(argument) || Self::is_a_borrow_from_a_getter(value) {
            PlaceholderValue::Borrow
        } else if value.is_place() && !self.include(value) {
            PlaceholderValue::Place
        } else {
            PlaceholderValue::Computed
        }
    }

    fn is_lent(&self, argument: &TypedArgument) -> bool {
        argument.lends_its_value() || self.is_a_lent_field(&argument.value)
    }

    fn is_a_lent_field(&self, value: &TypedExpr) -> bool {
        Self::field_read(value).is_some_and(|(owner, label)| {
            self.places.lends_field(&owner.ty, &label.name, &value.ty)
        })
    }

    fn include(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(_) | TypedLeaf::Global(..)) => {
                !matches!(value.ty, Type::Function(..))
                    && self.program.template_borrows.is_template(value)
            }
            _ => Self::field_read(value).is_some_and(|(owner, _)| {
                LentPlaces::reads_through_getter(&owner.ty)
                    || !owner.ty.is_reference() && self.include(owner)
            }),
        }
    }

    fn is_a_borrow_from_a_getter(value: &TypedExpr) -> bool {
        value.ty.is_reference()
            && Self::field_read(value)
                .is_some_and(|(owner, _)| LentPlaces::reads_through_getter(&owner.ty))
    }

    fn field_read(value: &TypedExpr) -> Option<(&TypedExpr, &FieldLabel)> {
        match &value.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => Some((owner, label)),
            _ => None,
        }
    }
}
