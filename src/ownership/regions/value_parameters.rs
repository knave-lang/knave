use std::cell::OnceCell;

use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{DefinitionTable, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub(super) struct ValueParameters<'a> {
    program: &'a TypedProgram,
    definitions: &'a DefinitionTable<'a>,
    parameters: OnceCell<FxHashSet<BindingId>>,
}

impl<'a> ValueParameters<'a> {
    pub(super) fn new(program: &'a TypedProgram, definitions: &'a DefinitionTable<'a>) -> Self {
        Self {
            program,
            definitions,
            parameters: OnceCell::new(),
        }
    }

    pub(super) fn contain(&self, parameter: BindingId) -> bool {
        self.parameters
            .get_or_init(|| self.of_functions_used_as_values())
            .contains(&parameter)
    }

    fn of_functions_used_as_values(&self) -> FxHashSet<BindingId> {
        let mut functions = FxHashSet::default();
        for definition in (self.program.modules.iter()).flat_map(|module| &module.definitions) {
            Self::collect(&definition.value, &mut functions);
        }
        functions
            .into_iter()
            .filter_map(|function| self.definitions.definition(function)?.value.lambda_value())
            .flat_map(|lambda| lambda.params.iter().map(|param| param.binding))
            .collect()
    }

    fn collect(expr: &TypedExpr, functions: &mut FxHashSet<BindingId>) {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function)) => {
                functions.insert(*function);
            }
            TypedExprKind::Call(callee, arguments) => {
                if !matches!(callee.kind, TypedExprKind::Leaf(_)) {
                    Self::collect(callee, functions);
                }
                for argument in arguments {
                    Self::collect(&argument.value, functions);
                }
            }
            _ => {
                functions.extend(expr.function_value().map(|(function, _)| function));
                for child in expr.children() {
                    Self::collect(child, functions);
                }
            }
        }
    }
}
