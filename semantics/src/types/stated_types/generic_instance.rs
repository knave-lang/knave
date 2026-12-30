use rustc_hash::FxHashMap;

use super::type_holes::TypeHoles;
use super::type_opening::TypeOpening;
use crate::types::TraitTable;
use crate::types::scheme_bindings::SchemeBindings;
use crate::types::ty::{Bound, GenericId, Scheme, Type};

pub(super) struct GenericInstance<'s> {
    scheme: &'s Scheme,
    traits: &'s TraitTable,
}

impl<'s> GenericInstance<'s> {
    pub(super) fn new(scheme: &'s Scheme, traits: &'s TraitTable) -> Self {
        Self { scheme, traits }
    }

    pub(super) fn open(&self, instantiated: &Type, holes: &mut TypeHoles<'_>) -> Type {
        let opened: FxHashMap<GenericId, Type> = (self.scheme.params.iter())
            .map(|param| (param.id, holes.hole()))
            .collect();
        self.link_projections(instantiated, &opened, holes);
        self.scheme.body.substitute(&opened)
    }

    fn link_projections(
        &self,
        instantiated: &Type,
        opened: &FxHashMap<GenericId, Type>,
        holes: &mut TypeHoles<'_>,
    ) {
        let given = SchemeBindings::new(self.scheme).by_generic(instantiated);
        for param in &self.scheme.params {
            let mut opening = TypeOpening::of_numbers();
            for projected in param
                .bounds
                .iter()
                .filter_map(|bound| self.projected(bound))
            {
                for part in [&Type::Generic(param.id), projected] {
                    let shape = opening.open(&part.substitute(&given), holes);
                    holes.meet(&part.substitute(opened), &shape);
                }
            }
        }
    }

    fn projected<'b>(&self, bound: &'b Bound) -> Option<&'b Type> {
        let table = self.traits.get(bound.binding)?;
        (bound.argument.as_ref()).filter(|_| table.associated.is_some() || table.reads_field)
    }
}
