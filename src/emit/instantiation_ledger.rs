use rustc_hash::FxHashSet;

use super::computed_sources::ComputedSources;
use super::demand::{Demand, Head, Settling};
use super::generic_callees::GenericCallees;
use super::instantiation::Instantiation;
use super::instantiation_progress::{InstantiationProgress, Use};
use super::signature_slot::SignatureSlot;
use super::waiting_locals::WaitingLocals;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::{PassedCall, Type, TypedExpr, TypedExprKind, TypedLeaf, TypedMatch};

pub(super) struct InstantiationLedger<'a> {
    callees: &'a GenericCallees<'a>,
    waiting: WaitingLocals,
    progress: InstantiationProgress,
}

impl<'a> InstantiationLedger<'a> {
    pub(super) fn new(callees: &'a GenericCallees<'a>) -> Self {
        Self {
            callees,
            waiting: WaitingLocals::default(),
            progress: InstantiationProgress::default(),
        }
    }

    pub(super) fn waiting(&self) -> &WaitingLocals {
        &self.waiting
    }

    pub(super) fn derive(&mut self, local: BindingId, value: &TypedExpr) {
        self.waiting.derive(local, self.sources_in(value));
    }

    pub(super) fn derive_parts(&mut self, matched: &TypedMatch, settling: Settling) {
        let sources = self.sources_in(&matched.value).after(settling);
        if sources.is_empty() {
            return;
        }
        for binder in (matched.arms.iter()).flat_map(|arm| arm.pattern.binders()) {
            self.waiting.derive(binder.binding, sources.clone());
        }
    }

    fn sources_in(&self, value: &TypedExpr) -> ComputedSources {
        match value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => {
                let held = (self.progress).sources_among(self.waiting.instantiations_of(local));
                let computed = self.waiting.sources_of(local).cloned();
                computed.unwrap_or_default().joined(held)
            }
            _ if self.has_a_declared_type(value) => ComputedSources::default(),
            _ => (value.children().into_iter())
                .map(|child| self.sources_in(child))
                .fold(ComputedSources::default(), ComputedSources::joined),
        }
    }

    fn has_a_declared_type(&self, value: &TypedExpr) -> bool {
        PassedCall::of(value).is_some_and(|call| {
            matches!(call.callee.kind, TypedExprKind::Leaf(TypedLeaf::Global(_)))
                && (self.callees).with_positions(call.callee, |positions| {
                    positions.is_none_or(|positions| positions.at(SignatureSlot::Result).is_empty())
                })
        })
    }

    pub(super) fn into_unsettled(self) -> FxHashSet<Span> {
        self.progress.into_unsettled()
    }

    pub(super) fn write_what_types(&mut self, expr: &TypedExpr, demand: Demand) {
        let is_leaf = matches!(expr.kind, TypedExprKind::Leaf(_));
        if demand.settling() >= Settling::Read && !is_leaf && self.waiting.are_mentioned_in(expr) {
            self.progress.read_every_waiting();
            self.name(&self.sources_in(expr).read_by(demand.settling()));
        }
    }

    fn name(&mut self, sources: &[Instantiation]) {
        for source in sources {
            self.progress.receive(*source, Use::Names);
        }
    }

    pub(super) fn leaf(&mut self, leaf: &TypedLeaf, value: &TypedExpr, demand: Demand) {
        match leaf {
            TypedLeaf::Global(function) => self.function(*function, value, demand),
            TypedLeaf::Local(local) => self.local(*local, demand),
            _ => {}
        }
    }

    fn function(&mut self, function: BindingId, value: &TypedExpr, demand: Demand) {
        let Some(parameters) = self.callees.result_only().get(function) else {
            return;
        };
        let instantiation = Instantiation {
            span: value.span,
            is_whole_type: parameters.are_the_whole_result(),
            holds_function: matches!(&value.ty, Type::Function(_, _, result) if result.holds_function()),
        };
        if Self::needs_a_known_head(instantiation, demand) {
            return self.progress.write(instantiation);
        }
        match demand.settling() {
            Settling::Settled | Settling::Literal | Settling::Linked => {}
            Settling::Waits(_) | Settling::LiteralWaits(_) => {
                self.progress.wait(instantiation);
                self.use_waiting(instantiation, demand);
            }
            _ => self.progress.write(instantiation),
        }
    }

    fn local(&mut self, local: BindingId, demand: Demand) {
        self.computed(local, demand);
        for instantiation in self.waiting.instantiations_of(local) {
            if Self::needs_a_known_head(instantiation, demand) {
                self.progress.receive(instantiation, Use::Matches);
            } else {
                self.use_waiting(instantiation, demand);
            }
        }
    }

    fn computed(&mut self, local: BindingId, demand: Demand) {
        let Some(sources) = self.waiting.sources_of(local).cloned() else {
            return;
        };
        let settling = demand.settling().at_head(demand.head());
        if settling >= Settling::Read {
            self.progress.read_every_waiting();
        }
        self.name(&sources.read_by(settling));
        self.waiting.derive(local, sources.after(settling));
    }

    fn use_waiting(&mut self, instantiation: Instantiation, demand: Demand) {
        if let Some(received) = Use::of(demand.settling()) {
            self.progress.receive(instantiation, received);
        }
        if let Settling::Waits(receiving) | Settling::LiteralWaits(receiving) = demand.settling() {
            self.wait(receiving, instantiation, demand);
        }
    }

    fn wait(&mut self, local: BindingId, instantiation: Instantiation, demand: Demand) {
        let is_whole_type = match demand.head() {
            Head::Part => false,
            Head::Whole => instantiation.is_whole_type,
            Head::Opened | Head::Read => true,
        };
        let held = Instantiation {
            is_whole_type,
            ..instantiation
        };
        self.waiting.wait(local, held);
    }

    fn needs_a_known_head(instantiation: Instantiation, demand: Demand) -> bool {
        instantiation.is_whole_type
            && demand.head() == Head::Read
            && demand.settling() != Settling::Named
    }
}
