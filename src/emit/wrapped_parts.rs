use super::argument_demands::ArgumentDemands;
use super::demand::Demand;
use super::generic_callees::GenericCallees;
use super::typed_part::TypedPart;
use crate::core::PrimitiveType;
use crate::types::{
    Borrow, Collection, PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf,
    TypedStructExpr,
};

pub(super) struct WrappedParts<'a> {
    callees: &'a GenericCallees<'a>,
    demands: ArgumentDemands<'a>,
}

impl<'a> WrappedParts<'a> {
    pub(super) fn new(callees: &'a GenericCallees<'a>, demands: ArgumentDemands<'a>) -> Self {
        Self { callees, demands }
    }

    pub(super) fn of_wrapper<'e>(
        &self,
        wrapper: &'e TypedExprKind,
        demand: Demand,
    ) -> Option<(TypedPart<'e>, Demand)> {
        match wrapper {
            TypedExprKind::Borrow(_, value) => Some(self.borrowed(value, demand)),
            TypedExprKind::Deref(value) => Some(self.dereferenced(value, demand)),
            TypedExprKind::Try { value, .. } => Some(self.tried(value, demand)),
            TypedExprKind::TraitObject(value, _) => Some((TypedPart::Value(value), Demand::READ)),
            _ => None,
        }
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
            Borrow::Collapse(_) | Borrow::Pending(_) => {
                (TypedPart::Value(value), demand.of_read_head())
            }
            Borrow::None | Borrow::Passthrough | Borrow::Reborrow => {
                (TypedPart::Value(value), demand)
            }
        }
    }

    fn borrowed<'e>(&self, value: &'e TypedExpr, demand: Demand) -> (TypedPart<'e>, Demand) {
        (
            TypedPart::Value(value),
            self.demand_behind_a_borrow(&value.ty, demand),
        )
    }

    pub(super) fn demand_behind_a_borrow(&self, borrowed: &Type, demand: Demand) -> Demand {
        if self.can_be_coerced(borrowed) {
            demand.with_head(demand.need().head().read())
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
            _ => (TypedPart::Value(value), demand.of_read_head()),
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
            demand.of_opened().of_read_head()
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
