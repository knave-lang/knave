use rustc_hash::FxHashMap;

use super::literal_bounds::LiteralBounds;
use super::shown_program::ShownProgram;
use super::suggested_scheme::SuggestedScheme;
use crate::core::BindingId;
use crate::types::ty::{GenericId, GenericParam, Scheme, Type};
use crate::types::type_paster::TypePaster;
use crate::types::typed::TypedDefinition;

pub(in crate::types) struct PinnedSignature<'a> {
    definition: &'a TypedDefinition,
    program: ShownProgram<'a>,
}

impl<'a> PinnedSignature<'a> {
    pub(super) fn new(definition: &'a TypedDefinition, program: ShownProgram<'a>) -> Self {
        Self {
            definition,
            program,
        }
    }

    pub(super) fn function(&self) -> BindingId {
        self.definition.binding
    }

    pub(super) fn giving(&self, one_types: &FxHashMap<GenericId, Type>) -> SuggestedScheme {
        let scheme = self.bounded_scheme(one_types);
        let text = TypePaster::paste_scheme(self.program.display, &scheme);
        let traits = self.program.latest.typed().declarations.traits();
        SuggestedScheme::new(scheme, text, traits.rust_paths().field_traits().bindings())
    }

    pub(super) fn bounded_scheme(&self, one_types: &FxHashMap<GenericId, Type>) -> Scheme {
        LiteralBounds::new(self.program.latest).added_to(self.scheme_with(one_types))
    }

    pub(super) fn scheme_with(&self, one_types: &FxHashMap<GenericId, Type>) -> Scheme {
        let scheme = &self.definition.scheme;
        let params = (scheme.params.iter())
            .filter(|param| !one_types.contains_key(&param.id))
            .map(|param| GenericParam {
                bounds: (param.bounds.iter())
                    .map(|bound| bound.substituted(one_types))
                    .collect(),
                ..param.clone()
            })
            .collect();
        Scheme {
            lifetimes: scheme.lifetimes.clone(),
            params,
            body: scheme.body.substitute(one_types),
        }
    }
}
