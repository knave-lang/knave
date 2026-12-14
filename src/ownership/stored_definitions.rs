use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{
    ConstantDefinitions, DefinitionTable, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

#[derive(Default)]
pub struct StoredDefinitions {
    bindings: FxHashSet<BindingId>,
}

impl StoredDefinitions {
    pub fn of(program: &TypedProgram) -> Self {
        let definitions = DefinitionTable::of(program);
        let constants = ConstantDefinitions::new(program, &definitions);
        let bindings = program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
            .filter(|definition| Self::stores_value(&definition.value, &constants))
            .map(|definition| definition.binding)
            .collect();
        Self { bindings }
    }

    pub fn contains(&self, binding: BindingId) -> bool {
        self.bindings.contains(&binding)
    }

    fn stores_value<'p>(
        value: &TypedExpr,
        constants: &ConstantDefinitions<'p, '_, DefinitionTable<'p>>,
    ) -> bool {
        let is_function_or_template = matches!(
            value.kind,
            TypedExprKind::Fn(_) | TypedExprKind::Leaf(TypedLeaf::Rust(_))
        );
        !is_function_or_template && !constants.is_const_evaluable(value)
    }
}
