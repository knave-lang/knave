mod copied_impl_params;
mod copy_bound;

use rustc_hash::{FxHashMap, FxHashSet};

use self::copied_impl_params::CopiedImplParams;
use self::copy_bound::CopyBound;
use crate::core::BindingId;
use crate::types::fields::ReachingStructs;
use crate::types::instantiation::InstantiationReport;
use crate::types::ty::GenericId;
use crate::types::typed::TypedProgram;

#[derive(Default)]
pub(in crate::types) struct ReadSettlements {
    readers: FxHashMap<GenericId, BindingId>,
}

impl ReadSettlements {
    pub(in crate::types) fn require_copy(&mut self, reader: BindingId, owner: GenericId) {
        self.readers.insert(owner, reader);
    }

    pub(in crate::types) fn apply_to(
        &self,
        program: &mut TypedProgram,
        report: &InstantiationReport,
    ) {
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
