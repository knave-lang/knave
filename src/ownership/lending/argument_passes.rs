use rustc_hash::FxHashMap;

use super::parameter_place::ParameterPlace;
use crate::core::BindingId;
use crate::ownership::named_callee::NamedCallee;
use crate::ownership::subtree::Subtree;
use crate::source::Span;
use crate::types::{PassedCall, TypedArgument, TypedExprKind, TypedLeaf, TypedProgram};

#[derive(Default)]
pub struct ArgumentPasses<'p> {
    calls: FxHashMap<BindingId, Vec<&'p [TypedArgument]>>,
    takers: FxHashMap<(BindingId, Span), ParameterPlace>,
}

impl<'p> ArgumentPasses<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        let mut passes = Self::default();
        (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .flat_map(|definition| Subtree::of(&definition.value))
            .filter_map(PassedCall::of)
            .for_each(|call| passes.record(call));
        passes
    }

    pub fn calls_of(&self, function: BindingId) -> &[&'p [TypedArgument]] {
        self.calls.get(&function).map_or(&[], Vec::as_slice)
    }

    pub fn taker_of(&self, local: BindingId, read: Span) -> Option<ParameterPlace> {
        self.takers.get(&(local, read)).copied()
    }

    pub fn takers_of(&self, local: BindingId) -> impl Iterator<Item = ParameterPlace> + '_ {
        (self.takers.iter())
            .filter(move |((passed, _), _)| *passed == local)
            .map(|(_, taker)| *taker)
    }

    fn record(&mut self, call: PassedCall<'p>) {
        let Some(function) = NamedCallee::of(call.callee) else {
            return;
        };
        self.calls.entry(function).or_default().push(call.arguments);
        for (position, argument) in call.arguments.iter().enumerate() {
            if let TypedExprKind::Leaf(TypedLeaf::Local(local)) = argument.value.kind {
                let taker = ParameterPlace { function, position };
                self.takers.insert((local, argument.value.span), taker);
            }
        }
    }
}
