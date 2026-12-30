use super::linked_type::LinkedType;
use crate::core::PrimitiveType;
use crate::types::ty::{Bound, Type};
use crate::types::typed::TypedProgram;

#[derive(PartialEq)]
pub(super) enum TraitRow {
    Lone { implementor: Type, argument: Type },
    Several,
    Missing,
}

impl TraitRow {
    pub(super) fn of(
        program: &TypedProgram,
        implementor: &LinkedType,
        (bound, known_argument): (&Bound, &Type),
    ) -> Self {
        let rows = (program.declarations.traits().table().rows(bound.binding))
            .fitting_rows(bound, &implementor.opened);
        let mut fitting = (rows.into_iter())
            .filter(|row| {
                Self::differ_only_in_numbers(&row.implementor.scheme.body, &implementor.known)
                    && Self::differ_only_in_numbers(&row.argument, known_argument)
            })
            .map(|row| Self::Lone {
                implementor: if row.implementor.scheme.params.is_empty() {
                    row.implementor.scheme.body.clone()
                } else {
                    implementor.opened.clone()
                },
                argument: row.argument,
            });
        match fitting.next() {
            None => Self::Missing,
            Some(first) if fitting.all(|row| row == first) => first,
            Some(_) => Self::Several,
        }
    }

    fn differ_only_in_numbers(left: &Type, right: &Type) -> bool {
        match (left, right) {
            (Type::Var(_) | Type::Generic(_), _) | (_, Type::Var(_) | Type::Generic(_)) => true,
            (Type::Primitive(left), Type::Primitive(right)) => {
                left == right || (Self::is_number(*left) && Self::is_number(*right))
            }
            _ => {
                left.shares_head_with(right)
                    && (left.parts().iter().zip(right.parts()))
                        .all(|(left, right)| Self::differ_only_in_numbers(left, right))
            }
        }
    }

    fn is_number(primitive: PrimitiveType) -> bool {
        primitive.is_integer() || primitive.is_float()
    }
}

#[cfg(test)]
mod tests {
    use super::TraitRow;
    use crate::core::{BindingId, PrimitiveType};
    use crate::types::ty::Type;

    #[test]
    fn types_differ_only_in_numbers_if_their_other_parts_are_equal() {
        let int = Type::Primitive(PrimitiveType::I64);
        let byte = Type::Primitive(PrimitiveType::U8);
        let truth = Type::Primitive(PrimitiveType::Bool);
        assert!(TraitRow::differ_only_in_numbers(&int, &byte));
        assert!(!TraitRow::differ_only_in_numbers(&int, &truth));
        let [first, second] =
            [0, 1].map(|index| Type::Named(BindingId::from_index(index), vec![int.clone()]));
        assert!(TraitRow::differ_only_in_numbers(&first, &first));
        assert!(!TraitRow::differ_only_in_numbers(&first, &second));
    }
}
