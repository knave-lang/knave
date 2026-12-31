use super::decided_text::DecidedText;
use super::generic_texts::GenericTexts;
use crate::core::{BindingId, PrimitiveType};
use crate::ownership::text::slot::Slot;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::text_decision_table::TextDecisionTable;
use crate::ownership::text::text_position::TextPositions;
use crate::ownership::text::type_path::TypePath;
use crate::types::{GenericId, Type, UnsizedParameters};

#[derive(Clone, Copy)]
pub struct SlotTypes<'t, 'g> {
    table: &'t TextDecisionTable<'g>,
    generics: &'t GenericTexts,
    unsized_parameters: &'t UnsizedParameters,
}

impl<'t, 'g> SlotTypes<'t, 'g> {
    pub fn new(
        (table, generics): (&'t TextDecisionTable<'g>, &'t GenericTexts),
        unsized_parameters: &'t UnsizedParameters,
    ) -> Self {
        Self {
            table,
            generics,
            unsized_parameters,
        }
    }

    pub fn names_text(&self, generic: GenericId) -> bool {
        self.generics.names(generic)
    }

    pub fn knows(&self, owner: &SlotOwner) -> bool {
        self.table.knows(&Slot::from(owner.clone()))
    }

    pub fn decided(&self, owner: &SlotOwner, ty: &Type) -> Type {
        if !TextPositions::holds_text(ty) {
            return ty.clone();
        }
        self.at(&Slot::from(owner.clone()), ty)
    }

    pub fn at(&self, slot: &Slot, ty: &Type) -> Type {
        if let Some(text) = DecidedText::of(ty) {
            if let Some(generic) = self.generics.of_slot(self.table, slot) {
                return generic;
            }
            return text.held_as(self.table.of_slot(slot));
        }
        match ty {
            Type::Ref(lifetime, inner) => Type::Ref(*lifetime, Box::new(self.at(slot, inner))),
            Type::Mut(lifetime, inner) if DecidedText::of(inner).is_none() => {
                Type::Mut(*lifetime, Box::new(self.at(slot, inner)))
            }
            Type::Named(binding, arguments) => {
                Type::Named(*binding, self.arguments(slot, (*binding, arguments)))
            }
            Type::Function(kind, parameters, result) => Type::Function(
                *kind,
                self.parts(slot, parameters),
                Box::new(self.at(&slot.nested(&TypePath::default().result()), result)),
            ),
            other => other.clone(),
        }
    }

    fn arguments(&self, slot: &Slot, (named, arguments): (BindingId, &[Type])) -> Vec<Type> {
        let decided = self.parts(slot, arguments);
        (arguments.iter().zip(decided).enumerate())
            .map(|(position, (written, decided))| match written {
                Type::Primitive(PrimitiveType::Str)
                    if self.unsized_parameters.include((named, position)) =>
                {
                    written.clone()
                }
                _ => decided,
            })
            .collect()
    }

    fn parts(&self, slot: &Slot, parts: &[Type]) -> Vec<Type> {
        parts
            .iter()
            .enumerate()
            .map(|(part, ty)| self.at(&slot.nested(&TypePath::default().child(part)), ty))
            .collect()
    }
}
