use rustc_hash::FxHashSet;

use super::copy_bound::CopyBound;
use crate::types::definition_table::DefinitionTable;
use crate::types::impls::ImplPosition;
use crate::types::ty::{GenericId, GenericParam};
use crate::types::typed::TypedProgram;
use crate::types::typed_trait_impl::TypedTraitImpl;

pub(super) struct CopiedImplParams<'p> {
    program: &'p TypedProgram,
    definitions: DefinitionTable<'p>,
    copied: FxHashSet<GenericId>,
}

impl<'p> CopiedImplParams<'p> {
    pub(super) fn new(program: &'p TypedProgram, copied: FxHashSet<GenericId>) -> Self {
        Self {
            program,
            definitions: DefinitionTable::of(program),
            copied,
        }
    }

    pub(super) fn bounded_by(&self, copy: &CopyBound) -> Vec<(ImplPosition, Vec<GenericParam>)> {
        let impls = self.program.declarations.traits().impls();
        ImplPosition::all(impls.len())
            .filter_map(|position| Some((position, self.params(position.among(impls), copy)?)))
            .collect()
    }

    fn params(
        &self,
        implementation: &TypedTraitImpl,
        copy: &CopyBound,
    ) -> Option<Vec<GenericParam>> {
        let copied: Vec<usize> = (0..implementation.params.len())
            .filter(|param| self.is_copied(implementation, *param))
            .collect();
        if copied.is_empty() {
            return None;
        }
        let mut params = implementation.params.clone();
        copied
            .iter()
            .for_each(|param| copy.add_to(&mut params[*param]));
        Some(params)
    }

    fn is_copied(&self, implementation: &TypedTraitImpl, param: usize) -> bool {
        let methods = implementation.methods.iter();
        let mut bodies = methods.filter_map(|method| self.definitions.definition(method.binding));
        bodies.any(|body| {
            let param = body.scheme.params.get(param);
            param.is_some_and(|param| self.copied.contains(&param.id))
        })
    }
}
