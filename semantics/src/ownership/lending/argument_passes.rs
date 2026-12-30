use rustc_hash::{FxHashMap, FxHashSet};

use super::parameter_place::ParameterPlace;
use crate::core::BindingId;
use crate::ownership::named_callee::NamedCallee;
use crate::ownership::subtree::Subtree;
use crate::source::Span;
use crate::types::{PassedCall, TypedExprKind, TypedLeaf, TypedProgram};

#[derive(Default)]
pub struct ArgumentPasses {
    called: FxHashSet<BindingId>,
    takers: FxHashMap<(BindingId, Span), ParameterPlace>,
}

impl ArgumentPasses {
    pub fn of(program: &TypedProgram) -> Self {
        let mut passes = Self::default();
        (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .flat_map(|definition| Subtree::of(&definition.value))
            .filter_map(PassedCall::of)
            .for_each(|call| passes.record(call));
        passes
    }

    pub fn call(&self, function: BindingId) -> bool {
        self.called.contains(&function)
    }

    pub fn taker_of(&self, local: BindingId, read: Span) -> Option<ParameterPlace> {
        self.takers.get(&(local, read)).copied()
    }

    fn record(&mut self, call: PassedCall<'_>) {
        let Some(function) = NamedCallee::of(call.callee) else {
            return;
        };
        self.called.insert(function);
        for (position, argument) in call.arguments.iter().enumerate() {
            if let TypedExprKind::Leaf(TypedLeaf::Local(local)) = argument.value.kind {
                let taker = ParameterPlace { function, position };
                self.takers.insert((local, argument.value.span), taker);
            }
        }
    }
}
