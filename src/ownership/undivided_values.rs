use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::part_types::PartTypes;
use crate::core::BindingId;
use crate::types::{Destructors, FieldPlace, Type, TypeDeclarations, TypedProgram};

pub struct UndividedValues<'a> {
    types: &'a TypeDeclarations,
    destroyed: FxHashSet<BindingId>,
}

#[derive(Clone, Copy)]
pub struct UndividedValue {
    pub owner: BindingId,
    pub depth: usize,
}

impl<'a> UndividedValues<'a> {
    pub fn of(program: &'a TypedProgram) -> Self {
        Self {
            types: program.declarations.types(),
            destroyed: Destructors::new(program.declarations.traits()).types(),
        }
    }

    pub fn types(&self) -> &'a TypeDeclarations {
        self.types
    }

    pub fn around_part(
        &self,
        place: &FieldPlace,
        place_type: &Type,
        part: &[Rc<str>],
    ) -> Option<UndividedValue> {
        self.around_place(place).or_else(|| {
            let value = self.inside_place(place_type, part)?;
            Some(UndividedValue {
                depth: place.path.len() + value.depth,
                ..value
            })
        })
    }

    fn around_place(&self, place: &FieldPlace) -> Option<UndividedValue> {
        let parts = PartTypes::new(self.types);
        self.outermost(place.root_type, &place.path, |owner, label| {
            parts.at(owner, label)
        })
    }

    fn inside_place(&self, place_type: &Type, part: &[Rc<str>]) -> Option<UndividedValue> {
        let parts = PartTypes::new(self.types);
        self.outermost(place_type, part, |owner, name| parts.named(owner, name))
    }

    fn outermost<Step>(
        &self,
        whole: &Type,
        steps: &[Step],
        part_at: impl Fn(&Type, &Step) -> Option<Type>,
    ) -> Option<UndividedValue> {
        let mut holder = whole.clone();
        for (depth, step) in steps.iter().enumerate() {
            if let Some(owner) = self.destroyed_type(&holder) {
                return Some(UndividedValue { owner, depth });
            }
            holder = part_at(&holder, step)?;
        }
        None
    }

    fn destroyed_type(&self, holder: &Type) -> Option<BindingId> {
        match holder {
            Type::Named(owner, _) => self.destroyed.get(owner).copied(),
            _ => None,
        }
    }
}
