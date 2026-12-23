use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub struct FunctionParameters {
    by_function: FxHashMap<BindingId, Vec<BindingId>>,
}

impl FunctionParameters {
    pub(super) fn of(program: &TypedProgram) -> Self {
        let by_function = (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some((
                    definition.binding,
                    lambda.params.iter().map(|param| param.binding).collect(),
                )),
                _ => None,
            })
            .collect();
        Self { by_function }
    }

    pub(super) fn all(&self) -> impl Iterator<Item = BindingId> {
        self.by_function.values().flatten().copied()
    }

    pub(super) fn called_by(&self, callee: &TypedExpr) -> Option<&[BindingId]> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function)) => {
                self.by_function.get(function).map(Vec::as_slice)
            }
            _ => None,
        }
    }

    pub(super) fn target(&self, callee: &TypedExpr, position: usize) -> Option<BindingId> {
        self.called_by(callee)?.get(position).copied()
    }
}
