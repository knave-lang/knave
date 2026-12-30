use super::function_source::FunctionSource;
use super::held_functions::HeldFunctions;
use super::holder_constructors::HolderConstructors;
use super::type_places::TypePlaces;
use crate::core::BindingId;
use crate::emit::item_kind::ItemKind;
use crate::emit::plan::EmitPlan;
use crate::ownership::{LambdaAddress, Subtree};
use crate::types::{
    PassedCall, Type, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram,
};

pub(super) struct WrittenFunctions<'a> {
    plan: &'a EmitPlan<'a>,
    constructors: HolderConstructors<'a>,
    places: TypePlaces<'a>,
}

impl<'a> WrittenFunctions<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            plan,
            constructors: HolderConstructors::new(program, plan),
            places: TypePlaces::new(program),
        }
    }

    pub(super) fn of(&self, value: &TypedExpr) -> Option<HeldFunctions> {
        if !value.ty.holds_function() {
            return Some(HeldFunctions::default());
        }
        match &value.kind {
            TypedExprKind::Leaf(leaf) => self.of_leaf(leaf, value),
            TypedExprKind::Fn(lambda) => Self::of_closure(value, lambda),
            TypedExprKind::Variant(variant, payloads, order) => {
                self.of_payloads(*variant, &order.in_field_order(payloads))
            }
            _ => self.of_call(PassedCall::of(value)?, &value.ty),
        }
    }

    fn of_leaf(&self, leaf: &TypedLeaf, value: &TypedExpr) -> Option<HeldFunctions> {
        match (leaf, &value.ty) {
            (TypedLeaf::Global(function, _), Type::Function(..)) => self.of_named(*function),
            (_, Type::Named(..)) => self.of_holder(value),
            _ => None,
        }
    }

    fn of_holder(&self, holder: &TypedExpr) -> Option<HeldFunctions> {
        let begins_empty = self.constructors.is_prelude_template(holder);
        begins_empty.then(HeldFunctions::default)
    }

    fn of_named(&self, function: BindingId) -> Option<HeldFunctions> {
        let is_function = self.plan.item(function)?.kind == ItemKind::Function;
        let lambda = self.plan.definition(function)?.value.lambda_value()?;
        (is_function && Self::takes_no_borrow(lambda))
            .then(|| HeldFunctions::bare(FunctionSource::Named(function)))
    }

    fn of_closure(closure: &TypedExpr, lambda: &TypedLambda) -> Option<HeldFunctions> {
        let captures_nothing = Subtree::first_capture(closure).is_none();
        captures_nothing
            .then(|| HeldFunctions::bare(FunctionSource::Closure(LambdaAddress::of(lambda))))
    }

    fn takes_no_borrow(lambda: &TypedLambda) -> bool {
        !(lambda.params.iter()).any(|parameter| parameter.ty.holds_reference())
    }

    fn of_payloads(&self, variant: BindingId, payloads: &[&TypedExpr]) -> Option<HeldFunctions> {
        let declared = self.places.payloads(variant)?;
        let holder = declared.holder();
        HeldFunctions::joined(
            (declared.types().iter().zip(payloads)).map(|(part, payload)| {
                Some(TypePlaces::in_part(
                    &holder,
                    self.places.without_compiler_box(part, &payload.ty),
                    self.of(payload)?,
                ))
            }),
        )
    }

    fn of_call(&self, call: PassedCall<'_>, holder: &Type) -> Option<HeldFunctions> {
        let parts = self.constructors.parts(call, holder)?;
        HeldFunctions::joined(
            (parts.into_iter()).map(|(part, item)| Some(self.of(item)?.within(part))),
        )
        .map(HeldFunctions::with_different_items_joined)
    }
}
