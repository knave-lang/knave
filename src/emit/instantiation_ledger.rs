use rustc_hash::FxHashSet;

use super::computed_sources::ComputedSources;
use super::fixity::Fixity;
use super::generic_callees::GenericCallees;
use super::instantiation::Instantiation;
use super::instantiation_progress::{InstantiationProgress, Use};
use super::need::{Head, Need, Settling};
use super::type_sources::TypeSources;
use super::typing_effect::TypingEffect;
use super::unvisited_locals::UnvisitedLocals;
use super::waiting_locals::WaitingLocals;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct InstantiationLedger<'a> {
    callees: &'a GenericCallees<'a>,
    unvisited: UnvisitedLocals,
    waiting: WaitingLocals,
    progress: InstantiationProgress,
}

impl<'a> InstantiationLedger<'a> {
    pub(super) fn new(callees: &'a GenericCallees<'a>) -> Self {
        Self {
            callees,
            unvisited: UnvisitedLocals::default(),
            waiting: WaitingLocals::default(),
            progress: InstantiationProgress::default(),
        }
    }

    pub(super) fn sources(&self) -> TypeSources<'_> {
        TypeSources::new(
            self.callees,
            &self.unvisited,
            (&self.waiting, &self.progress),
        )
    }

    pub(super) fn expect(&mut self, unvisited: BindingId, fixity: Fixity) {
        self.unvisited.expect(unvisited, fixity);
    }

    pub(super) fn derive(&mut self, local: BindingId, sources: ComputedSources) {
        self.unvisited.visit(local);
        let held = self.waiting.instantiations_of(local);
        let computed = sources.retained(|source| held.iter().all(|each| each.span != source.span));
        if computed.fixity() != Fixity::Evident {
            let earlier = self.waiting.sources_of(local).cloned().unwrap_or_default();
            self.waiting.derive(local, earlier.joined(computed));
        }
    }

    pub(super) fn derive_operand(&mut self, operand: &TypedExpr, operation: Span) {
        let sources = self.sources().of(operand);
        self.waiting.derive_operation(operation, sources);
    }

    pub(super) fn into_unsettled(self) -> FxHashSet<Span> {
        self.progress.into_unsettled()
    }

    pub(super) fn receive(&mut self, effect: TypingEffect) {
        match effect {
            TypingEffect::Leaf(value, need) => self.leaf(value, need),
            TypingEffect::Read(sources, settling) => self.read(&sources, settling),
        }
    }

    fn read(&mut self, sources: &ComputedSources, settling: Settling) {
        for source in sources.read_by(settling) {
            self.progress.receive(source, Use::Names);
        }
    }

    fn leaf(&mut self, value: &TypedExpr, need: Need) {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function, _)) => {
                self.function(*function, value, need)
            }
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => self.local(*local, need),
            _ => {}
        }
    }

    fn function(&mut self, function: BindingId, value: &TypedExpr, need: Need) {
        let Some(parameters) = self.callees.result_only().get(function) else {
            return;
        };
        let instantiation = Instantiation {
            span: value.span,
            is_whole_type: parameters.are_the_whole_result(),
            holds_function: matches!(&value.ty, Type::Function(_, _, result) if result.holds_function()),
        };
        if Self::needs_a_known_head(instantiation, need) {
            return self.progress.write(instantiation);
        }
        match need.settling() {
            Settling::Settled | Settling::Literal | Settling::Linked => {}
            Settling::Waits(_) | Settling::LiteralWaits(_) => {
                self.progress.wait(instantiation);
                self.use_waiting(instantiation, need);
            }
            _ => self.progress.write(instantiation),
        }
    }

    fn local(&mut self, local: BindingId, need: Need) {
        self.computed(local, need);
        for instantiation in self.waiting.instantiations_of(local) {
            if Self::needs_a_known_head(instantiation, need) {
                self.progress.receive(instantiation, Use::Matches);
            } else {
                self.use_waiting(instantiation, need);
            }
        }
    }

    fn computed(&mut self, local: BindingId, need: Need) {
        let Some(sources) = self.waiting.sources_of(local).cloned() else {
            return;
        };
        self.read(&sources, need.settling());
        self.waiting.derive(local, sources.after(need.settling()));
    }

    fn use_waiting(&mut self, instantiation: Instantiation, need: Need) {
        if let Some(received) = Use::of(need.settling()) {
            self.progress.receive(instantiation, received);
        }
        if let Settling::Waits(receiving) | Settling::LiteralWaits(receiving) = need.settling() {
            self.wait(receiving, instantiation, need);
        }
    }

    fn wait(&mut self, local: BindingId, instantiation: Instantiation, need: Need) {
        let is_whole_type = match need.head() {
            Head::Part | Head::ReadForPart => false,
            Head::Whole => instantiation.is_whole_type,
            Head::Opened | Head::Read => true,
        };
        let held = Instantiation {
            is_whole_type,
            ..instantiation
        };
        self.waiting.wait(local, held);
    }

    fn needs_a_known_head(instantiation: Instantiation, need: Need) -> bool {
        instantiation.is_whole_type && need.head().is_read() && need.settling() != Settling::Named
    }
}
