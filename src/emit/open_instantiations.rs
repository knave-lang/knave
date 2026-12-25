use rustc_hash::FxHashSet;

use super::argument_demands::ArgumentDemands;
use super::arrival::Arrival;
use super::declared_payloads::DeclaredPayloads;
use super::demand::Demand;
use super::fixity_judge::FixityJudge;
use super::generic_callees::GenericCallees;
use super::instantiation_ledger::InstantiationLedger;
use super::let_binder::LetBinder;
use super::need::Settling;
use super::open_literals::OpenLiterals;
use super::open_locals::OpenLocals;
use super::type_context::TypeContext;
use super::typed_part::TypedPart;
use super::typing_effect::TypingEffect;
use super::typing_schedule::TypingSchedule;
use super::untyped_local_search::UntypedLocalSearch;
use super::wrapped_parts::WrappedParts;
use crate::source::Span;
use crate::types::{
    Collection, PassedCall, Type, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem,
    TypedControl, TypedExpr, TypedExprKind, TypedLeaf, TypedMatch, TypedProgram, TypedStructExpr,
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
        let mut search = OpenInstantiationSearch {
            program: callees.program(),
            callees,
            judge: UntypedLocalSearch::new(callees, open_literals).judge_of(value),
            ledger: InstantiationLedger::new(callees),
            schedule: TypingSchedule::new(),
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
            self.ledger.leaf(value, demand.need().of_head_alone());
            self.arrive(demand.arrival(), TypingEffect::Leaf(value, demand.need()));
        } else {
            self.ledger.leaf(value, demand.need());
        }
    }

    fn computed(&mut self, value: &'a TypedExpr, demand: Demand) {
        let settling = demand.need().settling();
        if settling >= Settling::Read {
            let sources = self.ledger.sources().of(value);
            self.arrive(demand.arrival(), TypingEffect::Read(sources, settling));
        }
    }

    fn arrive(&mut self, arrival: Arrival, effect: TypingEffect<'a>) {
        match arrival {
            Arrival::At(moment) => self.schedule.postpone(moment, effect),
            _ => effect.apply(&mut self.judge, &mut self.ledger),
        }
    }

    fn sequence(&mut self, parts: Vec<(TypedPart<'a>, Demand)>) {
        self.in_order(parts.into_iter().enumerate());
    }

    fn in_order(&mut self, parts: impl Iterator<Item = (usize, (TypedPart<'a>, Demand))>) {
        self.schedule.open();
        for (position, (part, demand)) in parts {
            let arrival = self.schedule.arrival_at(position, demand.arrival());
            self.part(part, demand.arriving(arrival));
            for effect in self.schedule.finish(position) {
                effect.apply(&mut self.judge, &mut self.ledger);
            }
        }
        self.schedule.close();
    }

    fn part(&mut self, part: TypedPart<'a>, demand: Demand) {
        match part {
            TypedPart::Value(value) => self.expr(value, demand),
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
            .map(|argument| self.wrapped().of_argument(argument, Demand::SETTLED))
            .collect();
        self.sequence(parts);
    }

    fn composition(&mut self, expr: &'a TypedExpr, demand: Demand) {
        match &expr.kind {
            TypedExprKind::Struct(structure) => self.structure(structure, &expr.ty, demand),
            TypedExprKind::Variant(binding, payloads, order) => {
                let declared = DeclaredPayloads::of_variant(self.callees.program(), *binding);
                self.payloads(&declared, &order.in_field_order(payloads), demand);
            }
            TypedExprKind::Assoc(value, keys, item) => {
                self.association(value, (keys, item), demand)
            }
            _ => match PassedCall::of(expr) {
                Some(call) => {
                    self.call(call, demand);
                    self.ledger.derive_operation(expr);
                }
                None => {
                    let part = self.wrapped().of_wrapper(&expr.kind, demand);
                    self.sequence(part.into_iter().collect());
                }
            },
        }
    }

    fn wrapped(&self) -> WrappedParts<'_> {
        WrappedParts::new(self.callees, self.demands())
    }

    fn association(
        &mut self,
        value: &'a TypedExpr,
        (keys, item): (&'a [TypedExpr], &'a TypedExpr),
        demand: Demand,
    ) {
        let rust_types = self.program.declarations.types().rust_types();
        let is_map =
            Collection::of(&value.ty, rust_types).is_some_and(|collection| collection.is_map());
        let stored = self.demands().of_stored(value, demand);
        let key = if is_map { stored } else { Demand::READ };
        let demands = std::iter::once(demand.of_read_head())
            .chain(keys.iter().map(|_| key))
            .chain([stored])
            .collect();
        self.values(std::iter::once(value).chain(keys).chain([item]), demands);
    }

    fn call(&mut self, call: PassedCall<'a>, demand: Demand) {
        let PassedCall { callee, arguments } = call;
        let demands = self.demands().of_arguments(&call, demand);
        let mut parts: Vec<(TypedPart<'a>, Demand)> = (arguments.iter().zip(demands))
            .map(|(argument, demand)| self.wrapped().of_argument(argument, demand))
            .collect();
        parts.push((TypedPart::Value(callee), demand));
        let links = OpenLocals::new(self.callees, &self.judge, &self.ledger).linked_by(&call);
        self.in_order(TypedPart::with_closures_last(parts));
        for (local, value) in links {
            let sources = self.ledger.sources().of(value);
            self.ledger.derive(local, sources);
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
            self.ledger.derive(binder.binding, sources.clone());
        }
        let tails: Vec<&TypedExpr> = (matched.arms.iter())
            .filter_map(|arm| arm.body.tail())
            .collect();
        let mut demands = self.demands().of_branches(&tails, demand).into_iter();
        let bodies = (matched.arms.iter())
            .map(|arm| {
                let demand = arm.body.tail().and_then(|_| demands.next());
                (
                    TypedPart::Body(&arm.body),
                    demand.unwrap_or(Demand::SETTLED),
                )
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
        if context == TypeContext::Known {
            return self.expr(value, Demand::SETTLED);
        }
        self.expr(value, Demand::of(Settling::Waits(binder.binding)));
        let sources = self.ledger.sources().of(value);
        self.ledger.derive(binder.binding, sources);
    }

    fn structure(&mut self, structure: &'a TypedStructExpr, ty: &Type, demand: Demand) {
        match structure {
            TypedStructExpr::New(binding, fields) => {
                let declared = DeclaredPayloads::of_struct(self.program, *binding, fields);
                let values: Vec<&TypedExpr> = fields.iter().map(|(_, value)| value).collect();
                self.payloads(&declared, &values, demand);
            }
            TypedStructExpr::Update(_, base, fields) => {
                let stored = self.demands().of_stored(base, demand);
                let demands = std::iter::once(self.demands().of_updated(base, demand))
                    .chain(fields.iter().map(|_| stored))
                    .collect();
                let values = fields.iter().map(|(_, value)| value);
                self.values(std::iter::once(base.as_ref()).chain(values), demands);
            }
            TypedStructExpr::Field(owner, label) => {
                let demand = match ty {
                    Type::Ref(_, read) | Type::Mut(_, read) => {
                        self.wrapped().demand_behind_a_borrow(read, demand)
                    }
                    _ => demand,
                };
                let demanded = self.demands().of_owner(owner, label, demand);
                self.values([owner.as_ref()], vec![demanded]);
            }
        }
    }

    fn payloads(&mut self, declared: &DeclaredPayloads, values: &[&'a TypedExpr], demand: Demand) {
        let demands = self.demands().of_payloads(declared, values, demand);
        self.values(values.iter().copied(), demands);
    }

    fn demands(&self) -> ArgumentDemands<'_> {
        ArgumentDemands::new(self.callees, &self.judge, &self.ledger)
    }
}
