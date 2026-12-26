use rustc_hash::FxHashSet;

use super::argument_demands::ArgumentDemands;
use super::arrival::Arrival;
use super::call_sequences::CallSequences;
use super::composite_parts::CompositeParts;
use super::demand::Demand;
use super::fixity_judge::FixityJudge;
use super::generic_callees::GenericCallees;
use super::instantiation_ledger::InstantiationLedger;
use super::lent_references::LentReferences;
use super::let_binder::LetBinder;
use super::need::{Need, Settling};
use super::open_literals::OpenLiterals;
use super::open_locals::OpenLocals;
use super::settled_locals::SettledLocals;
use super::type_context::TypeContext;
use super::typed_part::TypedPart;
use super::typing_effect::TypingEffect;
use super::typing_schedule::TypingSchedule;
use super::untyped_local_search::UntypedLocalSearch;
use crate::ownership::DefinitionLocals;
use crate::source::Span;
use crate::types::{
    PassedCall, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLeaf, TypedMatch, TypedProgram,
};

#[derive(Default)]
pub(super) struct OpenInstantiations {
    spans: FxHashSet<Span>,
}

impl OpenInstantiations {
    pub(super) fn of(
        callees: &GenericCallees,
        open_literals: &OpenLiterals,
        value: &TypedExpr,
    ) -> Self {
        if callees.result_only().is_empty() {
            return Self::default();
        }
        let (judge, ledger) = UntypedLocalSearch::new(callees, open_literals).before(value);
        let mut search = OpenInstantiationSearch {
            program: callees.program(),
            callees,
            judge,
            ledger,
            schedule: TypingSchedule::new(),
            sequences: CallSequences::new(callees, DefinitionLocals::of(callees.program(), value)),
            lent: LentReferences::new(callees),
        };
        search.expr(value, Demand::SETTLED);
        Self {
            spans: search.ledger.into_unsettled(),
        }
    }

    pub(super) fn contains(&self, function: Span) -> bool {
        self.spans.contains(&function)
    }
}

struct OpenInstantiationSearch<'a> {
    program: &'a TypedProgram,
    callees: &'a GenericCallees<'a>,
    judge: FixityJudge<'a>,
    ledger: InstantiationLedger<'a>,
    schedule: TypingSchedule<TypingEffect<'a>>,
    sequences: CallSequences<'a>,
    lent: LentReferences<'a>,
}

impl<'a> OpenInstantiationSearch<'a> {
    fn expr(&mut self, expr: &'a TypedExpr, demand: Demand) {
        match &expr.kind {
            TypedExprKind::Leaf(leaf) => return self.leaf(leaf, expr, demand),
            TypedExprKind::Fn(lambda) => self.block(&lambda.body, demand),
            TypedExprKind::Control(control) => self.control(control, demand),
            TypedExprKind::Recur(arguments) => self.recursion(arguments),
            _ => self.composition(expr, demand),
        }
        self.computed(expr, demand);
    }

    fn leaf(&mut self, leaf: &TypedLeaf, value: &'a TypedExpr, demand: Demand) {
        if matches!(leaf, TypedLeaf::Local(_)) {
            let head = demand.need().head();
            if head.is_read() {
                let read = TypingEffect::Leaf(value, Need::of_head(head));
                self.arrive(demand.arrivals().head(), read);
            }
            self.arrive(
                demand.arrivals().settled(),
                TypingEffect::Leaf(value, demand.need()),
            );
        } else {
            (self.ledger).receive(TypingEffect::Leaf(value, demand.need()));
        }
    }

    fn computed(&mut self, value: &'a TypedExpr, demand: Demand) {
        let settling = demand.need().settling();
        if settling >= Settling::Read {
            let sources = self.ledger.sources().of(value);
            self.arrive(
                demand.arrivals().settled(),
                TypingEffect::Read(sources, settling),
            );
        } else if settling == Settling::Settled {
            self.settle(value, demand);
        }
    }

    fn settle(&mut self, value: &'a TypedExpr, demand: Demand) {
        let need = Need::of(demand.need().settling());
        if demand.arrivals().settled() != Arrival::Now {
            for local in SettledLocals::new(self.callees).of(value) {
                self.arrive(demand.arrivals().settled(), TypingEffect::Leaf(local, need));
            }
        }
    }

    fn arrive(&mut self, arrival: Arrival, effect: TypingEffect<'a>) {
        match arrival {
            Arrival::At(moment) => self.schedule.postpone(moment, effect),
            _ => self.apply(effect),
        }
    }

    fn apply(&mut self, effect: TypingEffect<'a>) {
        self.judge.receive(&effect);
        self.ledger.receive(effect);
    }

    fn sequence(&mut self, parts: Vec<(TypedPart<'a>, Demand)>) {
        self.schedule.open();
        for (position, (part, demand)) in parts.into_iter().enumerate() {
            let demand = demand.arriving(
                (demand.arrivals()).resolved(|arrival| self.schedule.arrival_at(position, arrival)),
            );
            self.part(part, demand);
            for effect in self.schedule.finish(position) {
                self.apply(effect);
            }
        }
        self.schedule.close();
    }

    fn part(&mut self, part: TypedPart<'a>, demand: Demand) {
        match part {
            TypedPart::Value(value) => self.expr(value, demand),
            TypedPart::Operand(value, operation) => {
                self.expr(value, demand);
                self.ledger.derive_operand(value, operation);
            }
            TypedPart::Body(body) => self.block(body, demand),
        }
    }

    fn values(&mut self, values: impl IntoIterator<Item = &'a TypedExpr>, demands: Vec<Demand>) {
        self.sequence(
            values
                .into_iter()
                .map(TypedPart::Value)
                .zip(demands)
                .collect(),
        );
    }

    fn recursion(&mut self, arguments: &'a [TypedArgument]) {
        let parts = (arguments.iter())
            .map(|argument| self.parts().of_argument(argument, Demand::SETTLED))
            .collect();
        self.sequence(parts);
    }

    fn composition(&mut self, expr: &'a TypedExpr, demand: Demand) {
        match PassedCall::of(expr) {
            Some(call) => self.call(expr.span, call, demand),
            None => {
                let parts = self.parts().of(expr, demand);
                self.sequence(parts);
            }
        }
    }

    fn parts(&self) -> CompositeParts<'_> {
        CompositeParts::new(self.callees, self.demands(), &self.lent)
    }

    fn call(&mut self, span: Span, call: PassedCall<'a>, demand: Demand) {
        let sequence = self.sequences.of(&call);
        let demands = sequence.ranked(self.demands().of_arguments(&call, demand));
        let mut parts = self.parts().of_call(span, &call, demands);
        parts.push((
            TypedPart::Value(call.callee),
            demand.arriving(demand.arrivals().no_earlier_than(sequence.last())),
        ));
        let links = OpenLocals::new(self.callees, &self.judge, &self.ledger).linked_by(&call);
        self.sequence(sequence.arranged(&parts));
        for (local, value) in links {
            let sources = self.ledger.sources().of(value);
            self.ledger.derive(local, sources);
        }
        self.settle_linked_arguments(&call);
    }

    fn settle_linked_arguments(&mut self, call: &PassedCall<'a>) {
        let demands = self.demands().of_arguments(call, Demand::OPEN);
        for (argument, demand) in call.arguments.iter().zip(demands) {
            if demand.need().settling() <= Settling::Literal {
                self.settle(&argument.value, demand);
            }
        }
    }

    fn control(&mut self, control: &'a TypedControl, demand: Demand) {
        match control {
            TypedControl::Block(block) => self.block(block, demand),
            TypedControl::If(test, then, otherwise) => {
                self.expr(test, Demand::SETTLED);
                let branches = [then.as_ref(), otherwise.as_ref()];
                let demands = self.demands().of_branches(&branches, demand);
                self.values(branches, demands);
            }
            TypedControl::Match(matched) => self.matching(matched, demand),
        }
    }

    fn matching(&mut self, matched: &'a TypedMatch, demand: Demand) {
        let settling = Settling::of_scrutinee(matched);
        let scrutinee = Demand::of(settling).arriving(Arrival::Completed);
        self.values([matched.value.as_ref()], vec![scrutinee]);
        let sources = self.ledger.sources().of(&matched.value).after(settling);
        for binder in (matched.arms.iter()).flat_map(|arm| arm.pattern.binders()) {
            (self.judge).type_local(binder.binding, &matched.value, &self.ledger);
            self.ledger.derive(binder.binding, sources.clone());
        }
        let tails: Vec<&TypedExpr> = (matched.arms.iter())
            .filter_map(|arm| arm.body.tail())
            .collect();
        let mut demands = self.demands().of_branches(&tails, demand).into_iter();
        let bodies = (matched.arms.iter())
            .map(|arm| {
                let demand = arm.body.tail().and_then(|_| demands.next());
                (TypedPart::Body(&arm.body), demand.unwrap_or(Demand::OPEN))
            })
            .collect();
        self.sequence(bodies);
    }

    fn block(&mut self, block: &'a TypedBlock, demand: Demand) {
        let tail = block.items.len().saturating_sub(1);
        for (position, item) in block.items.iter().enumerate() {
            match item {
                TypedBodyItem::Let(binder, value) => self.binding(binder, value),
                TypedBodyItem::Expr(value) if position == tail => self.expr(value, demand),
                TypedBodyItem::Expr(value) => self.expr(value, Demand::OPEN),
            }
        }
    }

    fn binding(&mut self, binder: &TypedBinder, value: &'a TypedExpr) {
        let binders = LetBinder::new(self.program, self.callees.plan());
        let context = binders.context(binder, value);
        let value = value.let_block_value().unwrap_or(value);
        self.lent.bind(binder.binding, value);
        if context == TypeContext::Known {
            return self.expr(value, Demand::SETTLED);
        }
        self.expr(value, Demand::of(Settling::Waits(binder.binding)));
        (self.judge).type_local(binder.binding, value, &self.ledger);
        let sources = self.ledger.sources().of(value);
        self.ledger.derive(binder.binding, sources);
    }

    fn demands(&self) -> ArgumentDemands<'_> {
        ArgumentDemands::new(self.callees, &self.judge, &self.ledger)
    }
}
