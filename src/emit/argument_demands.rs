use super::called_templates::CalledTemplates;
use super::callee_definitions::{CalleeDefinition, CalleeDefinitions};
use super::declared_payloads::DeclaredPayloads;
use super::demand::{Demand, Head, Settling};
use super::fixity::Fixity;
use super::fixity_judge::FixityJudge;
use super::generic_callees::GenericCallees;
use super::generic_positions::GenericPositions;
use super::template_reading::TemplateReading;
use super::type_flow::TypeFlow;
use super::waiting_locals::WaitingLocals;
use crate::core::FieldLabel;
use crate::types::{PassedCall, Type, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct ArgumentDemands<'a> {
    callees: &'a GenericCallees<'a>,
    judge: &'a FixityJudge<'a>,
    waiting: &'a WaitingLocals,
}

impl<'a> ArgumentDemands<'a> {
    const RECEIVER: usize = 0;

    pub(super) fn new(
        callees: &'a GenericCallees<'a>,
        judge: &'a FixityJudge<'a>,
        waiting: &'a WaitingLocals,
    ) -> Self {
        Self {
            callees,
            judge,
            waiting,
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
        let mut fixities = self.judge.all(&values, self.waiting);
        fixities[Self::RECEIVER] = Fixity::Evident;
        let mut demands = self.demands_from(fixities, call, demand);
        demands[Self::RECEIVER] = Demand::READ;
        demands
    }

    fn template_demands(&self, call: &PassedCall, demand: Demand) -> Vec<Demand> {
        let templates = CalledTemplates::new(self.callees.program(), self.callees.plan());
        let reading = (templates.of(call.callee)).map_or(TemplateReading::Unknown, |template| {
            TemplateReading::of(&template.template)
        });
        match reading {
            TemplateReading::Components => self.component_demands(call, demand),
            TemplateReading::ReceiverAndComponents => {
                let mut demands = self.component_demands(call, demand);
                demands[Self::RECEIVER] = demands[Self::RECEIVER].with_head(Head::Read);
                demands
            }
            _ => Self::operand_demands(reading, call, demand),
        }
    }

    fn component_demands(&self, call: &PassedCall, demand: Demand) -> Vec<Demand> {
        let fixities = self.judge.template_arguments(call.arguments, self.waiting);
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

    fn operand_demands(reading: TemplateReading, call: &PassedCall, demand: Demand) -> Vec<Demand> {
        let count = call.arguments.len();
        match reading {
            TemplateReading::Element => {
                vec![Demand::of(demand.settling().of_collection()); count]
            }
            TemplateReading::Operands => vec![Demand::OPEN; count],
            TemplateReading::ResolvedReceiver(receiver) => {
                let mut demands = vec![Demand::READ; count];
                demands[receiver] =
                    Demand::of(Settling::of_receiver(&call.arguments[receiver].value.ty));
                demands
            }
            _ => vec![Demand::READ; count],
        }
    }

    fn declared_demands(&self, call: &PassedCall, demand: Demand) -> Vec<Demand> {
        let values: Vec<&TypedExpr> = call.arguments.iter().map(|each| &each.value).collect();
        self.demands_from(self.judge.all(&values, self.waiting), call, demand)
    }

    fn demands_from(
        &self,
        fixities: Vec<Fixity>,
        call: &PassedCall,
        demand: Demand,
    ) -> Vec<Demand> {
        (self.callees).with_positions(call.callee, |positions| {
            TypeFlow::new(positions, fixities).demands(demand)
        })
    }

    pub(super) fn of_payloads(
        &self,
        declared: &DeclaredPayloads,
        values: &[&TypedExpr],
        demand: Demand,
    ) -> Vec<Demand> {
        let positions = GenericPositions::of_fields(declared.generics(), declared.types());
        TypeFlow::new(Some(&positions), self.judge.all(values, self.waiting)).demands(demand)
    }

    pub(super) fn of_stored(&self, collection: &TypedExpr, demand: Demand) -> Demand {
        let collection_is_open = self.judge.all(&[collection], self.waiting)[0] != Fixity::Evident;
        match collection_is_open && demand.settling() != Settling::Settled {
            true => Demand::of(Settling::Linked),
            false => Demand::SETTLED,
        }
    }

    pub(super) fn of_owner(&self, owner: &TypedExpr, label: &FieldLabel, demand: Demand) -> Demand {
        let demanded = DeclaredPayloads::of_field(self.callees.program(), &owner.ty, label)
            .filter(DeclaredPayloads::fix_every_generic)
            .map_or(Demand::OPEN, |field| {
                if field.are_generic() {
                    demand.of_opened()
                } else {
                    demand
                }
            });
        demanded.with_head(Head::Read)
    }

    pub(super) fn of_updated(&self, base: &TypedExpr, demand: Demand) -> Demand {
        match &base.ty {
            Type::Named(_, arguments) if arguments.is_empty() => Demand::SETTLED,
            _ => demand.with_head(demand.head().of_component()),
        }
    }

    pub(super) fn of_branches(&self, tails: &[&TypedExpr], demand: Demand) -> Vec<Demand> {
        let positions = GenericPositions::of_branches(tails.len());
        TypeFlow::new(Some(&positions), self.judge.all(tails, self.waiting)).demands(demand)
    }
}
