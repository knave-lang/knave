use super::argument_demands::ArgumentDemands;
use super::arrival::Arrival;
use super::called_templates::CalledTemplates;
use super::declared_payloads::DeclaredPayloads;
use super::demand::Demand;
use super::generic_callees::GenericCallees;
use super::holder_demand::HolderDemand;
use super::part_sequence::PartSequence;
use super::signature_slot::SignatureSlot;
use super::template_reading::TemplateReading;
use super::typed_part::TypedPart;
use crate::core::{FieldLabel, PrimitiveType};
use crate::ownership::StructUpdateOrder;
use crate::source::Span;
use crate::types::{
    Borrow, Collection, PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf,
    TypedStructExpr,
};

pub(super) struct CompositeParts<'a> {
    callees: &'a GenericCallees<'a>,
    demands: ArgumentDemands<'a>,
}

impl<'a> CompositeParts<'a> {
    const FIRST_KEY: usize = 1;

    pub(super) fn new(callees: &'a GenericCallees<'a>, demands: ArgumentDemands<'a>) -> Self {
        Self { callees, demands }
    }

    pub(super) fn of<'e>(
        &self,
        composite: &'e TypedExpr,
        demand: Demand,
    ) -> Vec<(TypedPart<'e>, Demand)> {
        match &composite.kind {
            TypedExprKind::Struct(structure) => self.of_structure(structure, &composite.ty, demand),
            TypedExprKind::Variant(binding, payloads, order) => {
                let declared = DeclaredPayloads::of_variant(self.callees.program(), *binding);
                let written = (0..payloads.len()).map(|written| order.field_of(written));
                let sequence = PartSequence::passed(written.collect());
                self.of_payloads(
                    &declared,
                    &order.in_field_order(payloads),
                    (sequence, demand),
                )
            }
            TypedExprKind::Assoc(value, keys, item) => {
                self.of_association(value, (keys, item), demand)
            }
            wrapper => self.of_wrapper(wrapper, demand).into_iter().collect(),
        }
    }

    fn of_structure<'e>(
        &self,
        structure: &'e TypedStructExpr,
        ty: &Type,
        demand: Demand,
    ) -> Vec<(TypedPart<'e>, Demand)> {
        match structure {
            TypedStructExpr::New(binding, fields) => {
                let program = self.callees.program();
                let declared = DeclaredPayloads::of_struct(program, *binding, fields);
                let values: Vec<&TypedExpr> = fields.iter().map(|(_, value)| value).collect();
                let sequence = PartSequence::as_written(values.len());
                self.of_payloads(&declared, &values, (sequence, demand))
            }
            TypedStructExpr::Update(_, base, fields) => self.of_update(base, fields, demand),
            TypedStructExpr::Field(owner, label) => {
                let demand = match ty {
                    Type::Ref(_, read) | Type::Mut(_, read) => {
                        self.demand_behind_a_borrow(read, demand)
                    }
                    _ => demand,
                };
                vec![(
                    TypedPart::Value(owner),
                    self.demands.of_owner(owner, label, demand),
                )]
            }
        }
    }

    fn of_update<'e>(
        &self,
        base: &'e TypedExpr,
        fields: &'e [(FieldLabel, TypedExpr)],
        demand: Demand,
    ) -> Vec<(TypedPart<'e>, Demand)> {
        let base_position = fields.len();
        let sequence = PartSequence::passed(match StructUpdateOrder::of(base) {
            StructUpdateOrder::FieldsBeforePlace(_) => (0..=base_position).collect(),
            StructUpdateOrder::BaseFirst => std::iter::once(base_position)
                .chain(0..base_position)
                .collect(),
        });
        let joined = sequence.last();
        let stored = self.demands.of_stored(base, joined, demand);
        let updated = self.demands.of_updated(base, demand);
        let parts: Vec<_> = (fields.iter())
            .map(|(_, value)| (TypedPart::Value(value), stored))
            .chain([(
                TypedPart::Value(base),
                updated.arriving(updated.arrivals().no_earlier_than(joined)),
            )])
            .collect();
        sequence.arranged(&parts)
    }

    fn of_payloads<'e>(
        &self,
        declared: &DeclaredPayloads,
        values: &[&'e TypedExpr],
        (sequence, demand): (PartSequence, Demand),
    ) -> Vec<(TypedPart<'e>, Demand)> {
        let demands = self.demands.of_payloads(declared, values, demand);
        let parts: Vec<_> = (values.iter().copied())
            .map(TypedPart::Value)
            .zip(sequence.ranked(demands))
            .collect();
        sequence.arranged(&parts)
    }

    fn of_association<'e>(
        &self,
        value: &'e TypedExpr,
        (keys, item): (&'e [TypedExpr], &'e TypedExpr),
        demand: Demand,
    ) -> Vec<(TypedPart<'e>, Demand)> {
        let last = Arrival::Beside(keys.len() + 1);
        let demand = demand.arriving(demand.arrivals().no_earlier_than(last));
        let stored = self.demands.of_stored(value, Arrival::Now, demand);
        let is_map = self.is_map(&value.ty);
        let key = if is_map { stored } else { Demand::READ };
        let head_read = if is_map {
            Arrival::Completed
        } else {
            Arrival::Beside(Self::FIRST_KEY)
        };
        let updated = if keys.len() > 1 {
            Demand::READ.arriving(Arrival::Beside(Self::FIRST_KEY + 1))
        } else {
            demand
        };
        std::iter::once((
            TypedPart::Value(value),
            HolderDemand::of(updated).read_at(head_read),
        ))
        .chain(keys.iter().map(|each| (TypedPart::Value(each), key)))
        .chain([(TypedPart::Value(item), stored)])
        .collect()
    }

    fn is_map(&self, collection: &Type) -> bool {
        let rust_types = self.callees.program().declarations.types().rust_types();
        Collection::of(collection, rust_types).is_some_and(|collection| collection.is_map())
    }

    fn of_wrapper<'e>(
        &self,
        wrapper: &'e TypedExprKind,
        demand: Demand,
    ) -> Option<(TypedPart<'e>, Demand)> {
        match wrapper {
            TypedExprKind::Borrow(_, value) => Some(self.borrowed(value, demand)),
            TypedExprKind::Deref(value) => Some(self.dereferenced(value, demand)),
            TypedExprKind::Try { value, .. } => Some(self.tried(value, demand)),
            TypedExprKind::TraitObject(value, _) => Some((TypedPart::Value(value), Demand::OPEN)),
            _ => None,
        }
    }

    pub(super) fn of_call<'e>(
        &self,
        span: Span,
        call: &PassedCall<'e>,
        demands: Vec<Demand>,
    ) -> Vec<(TypedPart<'e>, Demand)> {
        let arguments = (call.arguments.iter().zip(demands))
            .map(|(argument, demand)| self.of_argument(argument, demand));
        if self.joins_operands(call.callee) {
            arguments
                .map(|(part, demand)| (part.operand_of(span), demand))
                .collect()
        } else {
            arguments.collect()
        }
    }

    fn joins_operands(&self, callee: &TypedExpr) -> bool {
        let templates = CalledTemplates::new(self.callees.program(), self.callees.plan());
        templates.reading_of(callee) == TemplateReading::Operands
            && self.callees.with_positions(callee, |positions| {
                positions.is_some_and(|each| !each.at(SignatureSlot::Result).is_empty())
            })
    }

    pub(super) fn of_argument<'e>(
        &self,
        argument: &'e TypedArgument,
        demand: Demand,
    ) -> (TypedPart<'e>, Demand) {
        let value = &argument.value;
        match argument.borrow {
            Borrow::Shared | Borrow::Mutable => self.borrowed(value, demand),
            Borrow::Deref(_) => self.dereferenced(value, demand),
            Borrow::None
            | Borrow::Passthrough
            | Borrow::Reborrow
            | Borrow::Collapse(_)
            | Borrow::Pending(_) => (TypedPart::Value(value), demand),
        }
    }

    fn borrowed<'e>(&self, value: &'e TypedExpr, demand: Demand) -> (TypedPart<'e>, Demand) {
        (
            TypedPart::Value(value),
            self.demand_behind_a_borrow(&value.ty, demand),
        )
    }

    fn demand_behind_a_borrow(&self, borrowed: &Type, demand: Demand) -> Demand {
        if self.can_be_coerced(borrowed) {
            HolderDemand::of(demand).coerced()
        } else {
            demand
        }
    }

    fn can_be_coerced(&self, borrowed: &Type) -> bool {
        let rust_types = self.callees.program().declarations.types().rust_types();
        *borrowed == Type::Primitive(PrimitiveType::String)
            || Collection::of(borrowed, rust_types).is_some()
    }

    fn dereferenced<'e>(&self, value: &'e TypedExpr, demand: Demand) -> (TypedPart<'e>, Demand) {
        match &value.kind {
            TypedExprKind::Borrow(_, borrowed) => (TypedPart::Value(borrowed), demand),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => (
                TypedPart::Value(owner),
                self.demands.of_owner(owner, label, demand),
            ),
            _ if self.is_lent_by_a_call(value) => (TypedPart::Value(value), demand),
            _ => (TypedPart::Value(value), HolderDemand::of(demand).read()),
        }
    }

    fn is_lent_by_a_call(&self, value: &TypedExpr) -> bool {
        PassedCall::of(value).is_some_and(|call| self.lends_its_result(call.callee))
    }

    fn lends_its_result(&self, callee: &TypedExpr) -> bool {
        let TypedExprKind::Leaf(TypedLeaf::Global(function)) = callee.kind else {
            return false;
        };
        (self.callees.plan().definition(function)).is_some_and(|definition| {
            matches!(&definition.scheme.body, Type::Function(_, _, result) if result.is_reference())
        })
    }

    fn tried<'e>(&self, value: &'e TypedExpr, demand: Demand) -> (TypedPart<'e>, Demand) {
        let demanded = if self.leaves_the_error_open(value) {
            Demand::READ
        } else {
            HolderDemand::of(HolderDemand::of(demand).opened()).read()
        };
        (TypedPart::Value(value), demanded)
    }

    fn leaves_the_error_open(&self, value: &TypedExpr) -> bool {
        let TypedExprKind::Call(callee, _) = &value.kind else {
            return false;
        };
        let TypedExprKind::Leaf(TypedLeaf::Global(function)) = callee.kind else {
            return false;
        };
        (self.callees.result_only().get(function))
            .is_some_and(|parameters| parameters.reach_past_the_first_argument())
    }
}
