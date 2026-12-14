use rustc_hash::FxHashSet;

use super::functions::FunctionTable;
use super::names::ChangingFunctionNames;
use crate::core::BindingId;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub struct ShrinkableFunctions<'a> {
    functions: &'a FunctionTable,
    fixed_signatures: FxHashSet<BindingId>,
    trait_methods: FxHashSet<BindingId>,
}

impl<'a> ShrinkableFunctions<'a> {
    pub fn of(program: &TypedProgram, functions: &'a FunctionTable) -> Self {
        let mut fixed_signatures = Self::annotated_closures(program);
        for definition in program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
        {
            Self::scan_values(&definition.value, &mut fixed_signatures);
        }
        let mut trait_methods = ChangingFunctionNames::impl_methods(program);
        trait_methods.extend(ChangingFunctionNames::default_methods(program));
        Self {
            functions,
            fixed_signatures,
            trait_methods,
        }
    }

    pub fn bindings(&self) -> impl Iterator<Item = BindingId> + '_ {
        self.functions
            .iter()
            .map(|(function, _)| *function)
            .filter(|function| !self.has_fixed_signature(*function))
            .filter(|function| !self.trait_methods.contains(function))
    }

    pub fn has_fixed_signature(&self, function: BindingId) -> bool {
        self.fixed_signatures.contains(&function)
    }

    fn annotated_closures(program: &TypedProgram) -> FxHashSet<BindingId> {
        program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
            .flat_map(|definition| definition.value.let_bindings())
            .filter(|(binder, value)| {
                binder.annotated && matches!(value.kind, TypedExprKind::Fn(_))
            })
            .map(|(binder, _)| binder.binding)
            .collect()
    }

    fn scan_values(expr: &TypedExpr, values: &mut FxHashSet<BindingId>) {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding) | TypedLeaf::Local(binding)) => {
                values.insert(*binding);
            }
            TypedExprKind::Call(callee, arguments) => {
                Self::scan_callee(callee, values);
                for argument in arguments {
                    Self::scan_values(&argument.value, values);
                }
            }
            _ => {
                for child in expr.children() {
                    Self::scan_values(child, values);
                }
            }
        }
    }

    fn scan_callee(callee: &TypedExpr, values: &mut FxHashSet<BindingId>) {
        if !matches!(callee.kind, TypedExprKind::Leaf(_)) {
            Self::scan_values(callee, values);
        }
    }
}
