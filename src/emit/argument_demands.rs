use super::arrival::Arrival;
use super::called_templates::CalledTemplates;
use super::callee_definitions::{CalleeDefinition, CalleeDefinitions};
use super::callee_signature::CalleeSignature;
use super::declared_payloads::DeclaredPayloads;
use super::demand::Demand;
use super::fixity::Fixity;
use super::fixity_judge::FixityJudge;
use super::generic_callees::GenericCallees;
use super::generic_positions::GenericPositions;
use super::holder_demand::HolderDemand;
use super::indexed_place::IndexedPlace;
use super::instantiation_ledger::InstantiationLedger;
use super::need::Settling;
use super::open_locals::OpenLocals;
use super::signature_slot::SignatureSlot;
use super::template_reading::TemplateReading;
use super::type_flow::TypeFlow;
use super::whole_generics::WholeGenerics;
use crate::core::FieldLabel;
use crate::types::{PassedCall, Type, TypedExpr, TypedExprKind};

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
        if self.signature_of(call).has_a_receiver() {
            return self.method_demands(call, demand);
        }
        match CalleeDefinitions::new(self.callees.plan()).of(call.callee) {
            CalleeDefinition::Template { .. } => self.template_demands(call, demand),
            _ => self.declared_demands(call, demand),
        }
    }

    fn method_demands(&self, call: &PassedCall, demand: Demand) -> Vec<Demand> {
        let mut demands = self.declared_demands(call, demand);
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
                demands[Self::RECEIVER] = HolderDemand::of(Self::beside_the_last(&demands)).read();
                demands
            }
            TemplateReading::IndexedComponents => {
                let mut demands = self.component_demands(call, demand);
                let place = (templates.of(call.callee))
                    .and_then(|template| IndexedPlace::of_template(&template.template))
                    .expect("a template that reads indexed components holds an indexed place");
                demands[Self::RECEIVER] = Self::of_indexed(&place, Self::beside_the_last(&demands));
                demands
            }
            _ => Self::operand_demands(reading, call),
        }
    }

    fn beside_the_last(demands: &[Demand]) -> Demand {
        let receiver = demands[Self::RECEIVER];
        receiver.arriving(
            receiver
                .arrivals()
                .settled()
                .max(Arrival::Beside(demands.len() - 1)),
        )
    }

    fn of_indexed(place: &IndexedPlace, collection: Demand) -> Demand {
        let read =
            (place.element_read()).map_or(collection, |element| Demand::READ.arriving(element));
        HolderDemand::of(read).read_at(place.collection_read())
    }

    fn component_demands(&self, call: &PassedCall, demand: Demand) -> Vec<Demand> {
        let fixities = self.judge.arguments(call, self.ledger);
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
        if !self.shows_the_signature_of(call) {
            return vec![Demand::OPEN; call.arguments.len()];
        }
        self.demands_from(self.judge.arguments(call, self.ledger), call, demand)
    }

    fn shows_the_signature_of(&self, call: &PassedCall) -> bool {
        matches!(call.callee.kind, TypedExprKind::Fn(_))
            || self.signature_of(call).is_stated()
            || self.judge.judge(call.callee, self.ledger) == Fixity::Evident
    }

    fn signature_of<'c>(&'c self, call: &'c PassedCall) -> CalleeSignature<'c> {
        CalleeSignature::new(self.callees, call.callee)
    }

    fn demands_from(
        &self,
        fixities: Vec<Fixity>,
        call: &PassedCall,
        demand: Demand,
    ) -> Vec<Demand> {
        let open_locals = OpenLocals::new(self.callees, self.judge, self.ledger).among(call);
        let signature = self.signature_of(call);
        signature.with_positions(|positions| {
            TypeFlow::new(positions, fixities)
                .through(signature.whole_generics())
                .beside(open_locals)
                .demands(demand)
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

    pub(super) fn of_stored(
        &self,
        collection: &TypedExpr,
        known: Arrival,
        outer: Demand,
    ) -> Demand {
        let is_settled_outside = outer.need().settling() == Settling::Settled;
        match self.judge.judge(collection, self.ledger) {
            Fixity::Evident if is_settled_outside => {
                Demand::SETTLED.arriving(known.min(outer.arrivals().settled()))
            }
            Fixity::Evident => Demand::SETTLED.arriving(known),
            _ if is_settled_outside => Demand::SETTLED.arriving(outer.arrivals().settled()),
            Fixity::FallbackLiteral => Demand::of(Settling::Literal).arriving(known),
            _ => Demand::of(Settling::Linked),
        }
    }

    pub(super) fn of_owner(&self, owner: &TypedExpr, label: &FieldLabel, demand: Demand) -> Demand {
        let demanded = DeclaredPayloads::of_field(self.callees.program(), &owner.ty, label)
            .filter(Self::fixes_every_generic)
            .map_or(Demand::OPEN, |field| {
                if field.are_generic() {
                    HolderDemand::of(demand).opened()
                } else {
                    demand
                }
            });
        HolderDemand::of(demanded).read()
    }

    fn fixes_every_generic(field: &DeclaredPayloads) -> bool {
        let positions = field.positions();
        positions.at(SignatureSlot::Parameter(0)) == positions.at(SignatureSlot::Result)
    }

    pub(super) fn of_updated(&self, base: &TypedExpr, demand: Demand) -> Demand {
        match &base.ty {
            Type::Named(_, arguments) if arguments.is_empty() => Demand::SETTLED,
            _ => HolderDemand::of(demand).with_component(),
        }
    }

    pub(super) fn of_branches(&self, tails: &[&TypedExpr], demand: Demand) -> Vec<Demand> {
        let positions = GenericPositions::of_branches(tails.len());
        let flow = TypeFlow::new(Some(&positions), self.judge.all(tails, self.ledger))
            .through(WholeGenerics::of_branches(tails.len()));
        let demands = flow.demands(demand);
        if demand.settles_at_once() {
            return demands;
        }
        (demands.into_iter().enumerate())
            .map(|(position, branch)| {
                let joined = Arrival::Beside(position);
                branch.arriving(branch.arrivals().no_earlier_than(joined))
            })
            .collect()
    }
}
