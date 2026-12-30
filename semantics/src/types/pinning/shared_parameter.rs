use crate::types::fields::FieldPlace;
use crate::types::structs::StructDefinition;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{TypedArgument, TypedExpr};

pub(super) struct SharedParameter {
    generic: GenericId,
    declared: Vec<Type>,
}

impl SharedParameter {
    pub(super) fn among(declared: &[Type], generic: GenericId) -> Option<Self> {
        let is_whole_type = declared.contains(&Type::Generic(generic));
        let types: Vec<&Type> = declared.iter().collect();
        (is_whole_type && StructDefinition::is_shared(generic, &types)).then(|| Self {
            generic,
            declared: declared.to_vec(),
        })
    }

    pub(super) fn is(&self, generic: GenericId) -> bool {
        self.generic == generic
    }

    pub(super) fn takes_a_lent_function_beside_another(&self, arguments: &[TypedArgument]) -> bool {
        self.takes_a_lent_value(arguments) && !self.takes_one_place(arguments)
    }

    fn takes_a_lent_value(&self, arguments: &[TypedArgument]) -> bool {
        self.given(arguments)
            .any(|(declared, value)| value.ty.is_reference() && !declared.is_reference())
    }

    fn takes_one_place(&self, arguments: &[TypedArgument]) -> bool {
        let mut places = self.given(arguments).map(|(_, value)| value.field_place());
        let Some(Some(first)) = places.next() else {
            return false;
        };
        places.all(|place| place.is_some_and(|place| Self::is_same_place(&first, &place)))
    }

    fn is_same_place(left: &FieldPlace<'_>, right: &FieldPlace<'_>) -> bool {
        left.root == right.root && left.names().eq(right.names())
    }

    fn given<'g>(
        &'g self,
        arguments: &'g [TypedArgument],
    ) -> impl Iterator<Item = (&'g Type, &'g TypedExpr)> {
        (self.declared.iter().zip(arguments))
            .filter(|(declared, _)| declared.mentions(self.generic))
            .map(|(declared, argument)| (declared, &argument.value))
    }
}
