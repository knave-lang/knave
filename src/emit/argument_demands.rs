use super::arrival::Arrival;
use super::called_templates::CalledTemplates;
use super::callee_definitions::{CalleeDefinition, CalleeDefinitions};
use super::declared_payloads::DeclaredPayloads;
use super::demand::Demand;
use super::fixity::Fixity;
use super::fixity_judge::FixityJudge;
use super::generic_callees::GenericCallees;
use super::generic_positions::GenericPositions;
use super::instantiation_ledger::InstantiationLedger;
use super::need::Settling;
use super::open_locals::OpenLocals;
use super::signature_slot::SignatureSlot;
use super::template_reading::TemplateReading;
use super::type_flow::TypeFlow;
use crate::core::FieldLabel;
use crate::types::{PassedCall, Type, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct ArgumentDemands<'a> {
    callees: &'a GenericCallees<'a>,
    judge: &'a FixityJudge<'a>,
    ledger: &'a InstantiationLedger<'a>,
}

impl<'a> ArgumentDemands<'a> {
    const RECEIVER: usize = 0;

    pub(super) fn new(
        callees: &'a GenericCallees<'a>,
        judge: &'a FixityJudge<'a>,
        ledger: &'a InstantiationLedger<'a>,
    ) -> Self {
        Self {
            callees,
            judge,
            ledger,
        }
    }

    pub(super) fn of_arguments(&self, call: &PassedCall, demand: Demand) -> Vec<Demand> {
        if self.calls_on_a_receiver(call.callee) {
            return self.method_demands(call, demand);
        }
        match CalleeDefinitions::new(self.callees.plan()).of(call.callee) {
            CalleeDefinition::Template { .. } => self.template_demands(call, demand),
            _ => self.declared_demands(call, demand),
        }
    }

    fn calls_on_a_receiver(&self, callee: &TypedExpr) -> bool {
        let methods = self.callees.program().declarations.traits().methods();
        matches!(&callee.kind, TypedExprKind::Leaf(TypedLeaf::Global(binding))
            if methods.get(binding).is_some_and(|method| method.receiver.is_some()))
    }

    fn method_demands(&self, call: &PassedCall, demand: Demand) -> Vec<Demand> {
        let values: Vec<&TypedExpr> = call.arguments.iter().map(|each| &each.value).collect();
        let mut fixities = self.judge.all(&values, self.ledger);
        fixities[Self::RECEIVER] = Fixity::Evident;
        let mut demands = self.demands_from(fixities, call, demand);
        demands[Self::RECEIVER] = Demand::READ;
        demands
    }

    fn template_demands(&self, call: &PassedCall, demand: Demand) -> Vec<Demand> {
        let templates = CalledTemplates::new(self.callees.program(), self.callees.plan());
        let reading = templates.reading_of(call.callee);
        match reading {
            TemplateReading::Components => self.component_demands(call, demand),
            TemplateReading::ReceiverAndComponents => {
                let mut demands = self.component_demands(call, demand);
                let last = Arrival::Beside(demands.len() - 1);
                let receiver = demands[Self::RECEIVER].of_read_head();
                demands[Self::RECEIVER] = receiver.arriving(receiver.arrival().max(last));
                demands
            }
            _ => Self::operand_demands(reading, call),
        }
    }

    fn component_demands(&self, call: &PassedCall, demand: Demand) -> Vec<Demand> {
        let fixities = self.judge.template_arguments(call.arguments, self.ledger);
        let mut demands = self.demands_from(fixities, call, demand);
        let conversions = self
            .callees
            .program()
            .template_borrows
            .conversions(call.callee);
        for (position, _) in conversions.iter().flat_map(|each| each.iter()) {
            demands[*position] = Demand::READ;
        }
        demands
    }

    fn operand_demands(reading: TemplateReading, call: &PassedCall) -> Vec<Demand> {
        let count = call.arguments.len();
        match reading {
            TemplateReading::Operands => vec![Demand::OPEN; count],
            TemplateReading::ResolvedReceiver(receiver) => {
                let mut demands = vec![Demand::READ; count];
                demands[receiver] =
                    Demand::of(Settling::of_receiver(&call.arguments[receiver].value.ty))
                        .arriving(Arrival::Completed);
                demands
            }
            _ => vec![Demand::READ; count],
        }
    }

    fn declared_demands(&self, call: &PassedCall, demand: Demand) -> Vec<Demand> {
        let values: Vec<&TypedExpr> = call.arguments.iter().map(|each| &each.value).collect();
        self.demands_from(self.judge.all(&values, self.ledger), call, demand)
    }

    fn demands_from(
        &self,
        fixities: Vec<Fixity>,
        call: &PassedCall,
        demand: Demand,
    ) -> Vec<Demand> {
        let open_locals = OpenLocals::new(self.callees, self.judge, self.ledger).among(call);
        (self.callees).with_positions(call.callee, |positions| {
            (TypeFlow::new(positions, fixities).beside(open_locals)).demands(demand)
        })
    }

    pub(super) fn of_payloads(
        &self,
        declared: &DeclaredPayloads,
        values: &[&TypedExpr],
        demand: Demand,
    ) -> Vec<Demand> {
        TypeFlow::new(
            Some(&declared.positions()),
            self.judge.all(values, self.ledger),
        )
        .demands(demand)
    }

    pub(super) fn of_stored(&self, collection: &TypedExpr, demand: Demand) -> Demand {
        if demand.need().settling() == Settling::Settled {
            return Demand::SETTLED;
        }
        match self.judge.judge(collection, self.ledger) {
            Fixity::Evident => Demand::SETTLED,
            Fixity::FallbackLiteral => Demand::of(Settling::Literal),
            _ => Demand::of(Settling::Linked),
        }
    }

    pub(super) fn of_owner(&self, owner: &TypedExpr, label: &FieldLabel, demand: Demand) -> Demand {
        let demanded = DeclaredPayloads::of_field(self.callees.program(), &owner.ty, label)
            .filter(Self::fixes_every_generic)
            .map_or(Demand::OPEN, |field| {
                if field.are_generic() {
                    demand.of_opened()
                } else {
                    demand
                }
            });
        demanded.of_read_head()
    }

    fn fixes_every_generic(field: &DeclaredPayloads) -> bool {
        let positions = field.positions();
        positions.at(SignatureSlot::Parameter(0)) == positions.at(SignatureSlot::Result)
    }

    pub(super) fn of_updated(&self, base: &TypedExpr, demand: Demand) -> Demand {
        match &base.ty {
            Type::Named(_, arguments) if arguments.is_empty() => Demand::SETTLED,
            _ => demand.with_head(demand.need().head().of_component()),
        }
    }

    pub(super) fn of_branches(&self, tails: &[&TypedExpr], demand: Demand) -> Vec<Demand> {
        let positions = GenericPositions::of_branches(tails.len());
        TypeFlow::new(Some(&positions), self.judge.all(tails, self.ledger)).demands(demand)
    }
}
