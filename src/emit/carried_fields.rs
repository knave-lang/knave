use crate::core::{BindingId, FieldLabel, FieldSpelling};
use crate::ownership::{CarriedDefinition, CarriedType};
use crate::types::{FieldOrder, Type, TypedExpr, TypedProgram};

#[derive(Clone, Copy)]
pub struct CarriedFields<'p> {
    program: &'p TypedProgram,
}

impl<'p> CarriedFields<'p> {
    const PAIR_CASE: usize = 0;

    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn built_variant(
        self,
        (variant, values, order): (BindingId, &[TypedExpr], &FieldOrder),
        child: &TypedExpr,
        carried: &CarriedType,
    ) -> Option<CarriedType> {
        let written = values.iter().position(|value| std::ptr::eq(value, child))?;
        let definition = CarriedDefinition::of_variant(self.program, variant)?;
        Some(definition.holding(order.field_of(written), carried))
    }

    pub fn built_struct(
        self,
        (owner, fields): (BindingId, &[(FieldLabel, TypedExpr)]),
        child: &TypedExpr,
        carried: &CarriedType,
    ) -> Option<CarriedType> {
        let (label, _) = (fields.iter()).find(|(_, value)| std::ptr::eq(value, child))?;
        let (definition, position) = self.labeled_field(owner, label)?;
        Some(definition.holding(position, carried))
    }

    pub fn read(
        self,
        owner: &TypedExpr,
        label: &FieldLabel,
        carried: CarriedType,
    ) -> Option<CarriedType> {
        let Type::Named(binding, _) = Self::without_references(&owner.ty) else {
            return None;
        };
        let (definition, position) = self.labeled_field(*binding, label)?;
        let mut fields = definition.fields_of(&carried.behind_references());
        Some(fields.swap_remove(position))
    }

    fn without_references(ty: &Type) -> &Type {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::without_references(inner),
            _ => ty,
        }
    }

    fn labeled_field(
        self,
        owner: BindingId,
        label: &FieldLabel,
    ) -> Option<(CarriedDefinition<'p>, usize)> {
        if let FieldSpelling::Pair(position) = label.spelling {
            let pair = CarriedDefinition::of_case(self.program, owner, Self::PAIR_CASE)?;
            return Some((pair, position.index()));
        }
        let structure = self.program.declarations.types().structs().get(owner)?;
        let position = (structure.fields.iter()).position(|(name, _)| *name == label.name)?;
        Some((CarriedDefinition::of_struct(self.program, owner)?, position))
    }
}
