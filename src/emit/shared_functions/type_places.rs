use super::held_functions::HeldFunctions;
use crate::core::BindingId;
use crate::types::{AccessPath, AccessStep, DeclaredHolders, DeclaredParts, Type, TypedProgram};

pub(super) struct TypePlaces<'a> {
    program: &'a TypedProgram,
    holders: DeclaredHolders<'a>,
}

impl<'a> TypePlaces<'a> {
    const ELEMENT: usize = 0;
    const MAP_VALUE: usize = 1;

    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self {
            program,
            holders: DeclaredHolders::new(program.declarations.types(), &program.bindings),
        }
    }

    pub(super) fn payloads(&self, variant: BindingId) -> Option<DeclaredParts<'a>> {
        self.holders.payloads(variant)
    }

    pub(super) fn written<'t>(&self, stored: &'t Type, payload: &Type) -> &'t Type {
        let is_boxed_by_the_compiler = self.program.is_box(stored) && !self.program.is_box(payload);
        match stored {
            Type::Named(_, content) if is_boxed_by_the_compiler => &content[0],
            _ => stored,
        }
    }

    pub(super) fn at_path<K>(path: &AccessPath<K>, held: HeldFunctions) -> Option<HeldFunctions> {
        (path.steps().iter().rev()).try_fold(held, |held, step| match step {
            AccessStep::Field(..) => None,
            AccessStep::Index(_) => Some(held.within(Self::ELEMENT)),
            AccessStep::MapKey(_) => Some(held.within(Self::MAP_VALUE)),
        })
    }

    pub(super) fn in_element(held: HeldFunctions) -> HeldFunctions {
        held.within(Self::ELEMENT)
    }

    pub(super) fn in_part(holder: &Type, part: &Type, held: HeldFunctions) -> HeldFunctions {
        held.moved(|place| Self::place_in(holder, part, place))
    }

    fn place_in(holder: &Type, part: &Type, place: &[usize]) -> Option<Vec<usize>> {
        let (parameter, inner) = Self::parameter_at(part, place)?;
        let position = (holder.parts().into_iter()).position(|declared| declared == parameter)?;
        Some([&[position], inner].concat())
    }

    fn parameter_at<'t, 'p>(part: &'t Type, place: &'p [usize]) -> Option<(&'t Type, &'p [usize])> {
        match part {
            Type::Generic(_) => Some((part, place)),
            Type::Named(_, parts) => {
                let (first, inner) = place.split_first()?;
                Self::parameter_at(parts.get(*first)?, inner)
            }
            _ => None,
        }
    }
}
