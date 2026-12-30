use super::expression_address::ExpressionAddress;
use super::function_source::FunctionSource;
use crate::core::{BindingId, ParsedTemplate, TextOrigin};
use crate::emit::called_templates::CalledTemplates;
use crate::emit::item_kind::ItemKind;
use crate::emit::plan::EmitPlan;
use crate::emit::shared_functions::function_places::FunctionPlaces;
use crate::emit::shared_functions::held_functions::HeldFunctions;
use crate::ownership::{LambdaAddress, Subtree};
use crate::types::{Type, TypedExpr, TypedLambda, TypedLeaf, TypedProgram};

pub(in crate::emit::shared_functions) struct FunctionSources<'a> {
    plan: &'a EmitPlan<'a>,
    templates: CalledTemplates<'a>,
}

impl<'a> FunctionSources<'a> {
    pub(in crate::emit::shared_functions) fn new(
        program: &'a TypedProgram,
        plan: &'a EmitPlan<'a>,
    ) -> Self {
        Self {
            plan,
            templates: CalledTemplates::new(program, plan),
        }
    }

    pub(in crate::emit::shared_functions) fn of_leaf(
        &self,
        leaf: &TypedLeaf,
        value: &TypedExpr,
    ) -> Option<HeldFunctions> {
        match (leaf, &value.ty) {
            (TypedLeaf::Global(function, _), Type::Function(..)) => {
                (self.of_named(*function)).or_else(|| self.of_template(*function, value))
            }
            (_, Type::Named(..)) => self.of_holder(value),
            _ => None,
        }
    }

    fn of_holder(&self, holder: &TypedExpr) -> Option<HeldFunctions> {
        let begins_empty = (self.templates.of(holder))
            .is_some_and(|template| template.origin == TextOrigin::Embedded);
        begins_empty.then(|| HeldFunctions::from(FunctionPlaces::of_parts_of(&holder.ty)))
    }

    fn of_named(&self, function: BindingId) -> Option<HeldFunctions> {
        let is_function = self.plan.item(function)?.kind == ItemKind::Function;
        let lambda = self.plan.definition(function)?.value.lambda_value()?;
        (is_function && Self::takes_no_borrow(lambda))
            .then(|| HeldFunctions::from(FunctionSource::Named(function)))
    }

    fn of_template(&self, function: BindingId, mention: &TypedExpr) -> Option<HeldFunctions> {
        let template = self.templates.of(mention)?;
        let is_path = ParsedTemplate::parse(&template.template).is_ok_and(|text| text.is_path());
        Some(HeldFunctions::from(if is_path {
            FunctionSource::Named(function)
        } else {
            FunctionSource::TemplateClosure(ExpressionAddress::of(mention))
        }))
    }

    pub(in crate::emit::shared_functions) fn of_closure(
        closure: &TypedExpr,
        lambda: &TypedLambda,
    ) -> Option<HeldFunctions> {
        let captures_nothing = Subtree::first_capture(closure).is_none();
        captures_nothing
            .then(|| HeldFunctions::from(FunctionSource::Closure(LambdaAddress::of(lambda))))
    }

    pub(in crate::emit::shared_functions) fn of_parameter_types(
        lambda: &TypedLambda,
    ) -> HeldFunctions {
        let mut held = HeldFunctions::default();
        for (position, parameter) in lambda.params.iter().enumerate() {
            let places = Vec::from(FunctionPlaces::of(&parameter.ty).within(position));
            let written = HeldFunctions::from(FunctionSource::ParameterType);
            held.extend(written.moved(|_| places.clone()));
        }
        held
    }

    fn takes_no_borrow(lambda: &TypedLambda) -> bool {
        !(lambda.params.iter()).any(|parameter| parameter.ty.holds_reference())
    }
}
