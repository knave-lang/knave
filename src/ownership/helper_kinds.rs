use std::cell::OnceCell;

use rustc_hash::FxHashMap;

use super::helper_value::HelperValue;
use super::kind_sources::KindSources;
use super::kinds::ClosureKinds;
use crate::core::BindingId;
use crate::types::{ClosureKind, TypedModule, TypedProgram};

pub struct HelperKinds<'p> {
    program: &'p TypedProgram,
    inferred: OnceCell<FxHashMap<BindingId, ClosureKind>>,
}

impl<'p> HelperKinds<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            inferred: OnceCell::new(),
        }
    }

    pub fn only_reads(&self, helper: BindingId) -> bool {
        let kinds = self.inferred.get_or_init(|| self.infer());
        kinds.get(&helper) == Some(&ClosureKind::Fn)
    }

    fn infer(&self) -> FxHashMap<BindingId, ClosureKind> {
        let mut modules: Vec<_> = self.program.modules.iter().map(Self::copy_of).collect();
        ClosureKinds::new(KindSources::of(self.program, &modules)).run(&mut modules);
        Self::of_bound_closures(&modules)
    }

    fn copy_of(module: &TypedModule) -> TypedModule {
        TypedModule {
            id: module.id,
            path: module.path.clone(),
            library: module.library.clone(),
            definitions: module.definitions.clone(),
            structs: module.structs.clone(),
            enums: module.enums.clone(),
            exports: module.exports.clone(),
        }
    }

    fn of_bound_closures(modules: &[TypedModule]) -> FxHashMap<BindingId, ClosureKind> {
        modules
            .iter()
            .flat_map(|module| &module.definitions)
            .flat_map(|definition| definition.value.let_bindings())
            .filter_map(|(binder, value)| {
                Some((binder.binding, HelperValue::closure_in(value)?.kind))
            })
            .collect()
    }
}
