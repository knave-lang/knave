use std::cell::OnceCell;

use rustc_hash::FxHashMap;

use super::trait_method::TraitMethod;
use crate::core::{BindingId, ModuleId};
use crate::types::TypedProgram;

pub struct DeclaredTraits<'p> {
    program: &'p TypedProgram,
    by_receiver_method: OnceCell<FxHashMap<String, Vec<BindingId>>>,
}

impl<'p> DeclaredTraits<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            by_receiver_method: OnceCell::new(),
        }
    }

    pub(super) fn is_defined_in(&self, trait_binding: BindingId, module: ModuleId) -> bool {
        let definitions = self.program.declarations.traits().definitions();
        (definitions.iter())
            .any(|definition| definition.binding == trait_binding && definition.module == module)
    }

    pub(super) fn with_receiver_method(&self, rust_name: &str) -> &[BindingId] {
        let traits = (self.by_receiver_method).get_or_init(|| self.grouped_by_receiver_method());
        traits.get(rust_name).map_or(&[], Vec::as_slice)
    }

    fn grouped_by_receiver_method(&self) -> FxHashMap<String, Vec<BindingId>> {
        let methods = self.program.declarations.traits().methods();
        let mut traits: FxHashMap<String, Vec<BindingId>> = FxHashMap::default();
        for binding in methods.method_bindings() {
            if let Some(method) = TraitMethod::of(self.program, binding)
                && method.info().receiver.is_some()
            {
                traits
                    .entry(method.written_name().to_string())
                    .or_default()
                    .push(method.info().trait_binding);
            }
        }
        traits
    }
}
