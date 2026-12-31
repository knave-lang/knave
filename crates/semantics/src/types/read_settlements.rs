mod copied_impl_params;
mod copy_bound;

use rustc_hash::{FxHashMap, FxHashSet};

use self::copied_impl_params::CopiedImplParams;
use self::copy_bound::CopyBound;
use super::pinning::InstantiationReport;
use super::reaching_structs::ReachingStructs;
use super::ty::GenericId;
use super::typed::TypedProgram;
use crate::core::BindingId;

#[derive(Default)]
pub(super) struct ReadSettlements {
    readers: FxHashMap<GenericId, BindingId>,
}

impl ReadSettlements {
    pub(super) fn require_copy(&mut self, reader: BindingId, owner: GenericId) {
        self.readers.insert(owner, reader);
    }

    pub(super) fn apply_to(&self, program: &mut TypedProgram, report: &InstantiationReport) {
        if self.readers.is_empty() {
            return;
        }
        if let Some(copy) = CopyBound::of(program) {
            self.bound_functions(program, &copy);
            let impls =
                CopiedImplParams::new(program, self.generic_callers(report)).bounded_by(&copy);
            for (position, params) in impls {
                (program.declarations).record_impl_params(position.index(), params);
            }
        }
    }

    fn bound_functions(&self, program: &mut TypedProgram, copy: &CopyBound) {
        let generics =
            (program.generics.iter_mut()).filter(|(id, _)| self.readers.contains_key(id));
        generics.for_each(|(_, param)| copy.add_to(param));
        let definitions = (program.modules.iter_mut()).flat_map(|module| &mut module.definitions);
        let params = definitions.flat_map(|definition| &mut definition.scheme.params);
        let copied = params.filter(|param| self.readers.contains_key(&param.id));
        copied.for_each(|param| copy.add_to(param));
    }

    fn generic_callers(&self, report: &InstantiationReport) -> FxHashSet<GenericId> {
        let readers = self.readers.iter();
        readers
            .flat_map(|(owner, reader)| {
                ReachingStructs::new(report).generic_callers(*reader, *owner)
            })
            .collect()
    }
}
