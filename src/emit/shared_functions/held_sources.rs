use super::function_places::FunctionPlaces;
use super::held_functions::HeldFunctions;
use crate::core::{BindingId, ParsedTemplate, RustTemplate, TextOrigin};
use crate::emit::called_templates::CalledTemplates;
use crate::emit::plan::EmitPlan;
use crate::emit::written_values::{ExpressionAddress, FunctionSource, FunctionSources};
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram};

pub(super) struct HeldSources<'a> {
    functions: FunctionSources<'a>,
    plan: &'a EmitPlan<'a>,
    templates: CalledTemplates<'a>,
}

impl<'a> HeldSources<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            functions: FunctionSources::new(plan),
            plan,
            templates: CalledTemplates::new(program, plan),
        }
    }

    pub(super) fn of_leaf(&self, leaf: &TypedLeaf, value: &TypedExpr) -> Option<HeldFunctions> {
        match (leaf, &value.ty) {
            (TypedLeaf::Global(function, _), Type::Function(..)) => {
                (self.of_named(*function, value)).or_else(|| self.of_template(*function, value))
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

    fn of_named(&self, function: BindingId, mention: &TypedExpr) -> Option<HeldFunctions> {
        let source = self.functions.written_at(mention)?;
        let lambda = self.plan.definition(function)?.value.lambda_value()?;
        Self::takes_no_borrow(lambda).then(|| HeldFunctions::from(source))
    }

    fn of_template(&self, function: BindingId, mention: &TypedExpr) -> Option<HeldFunctions> {
        let template = self.templates.of(mention)?;
        Some(HeldFunctions::from(if Self::is_path(&template) {
            FunctionSource::Named(function)
        } else {
            FunctionSource::TemplateClosure(ExpressionAddress::of(mention))
        }))
    }

    pub(super) fn emits_closure_literal(&self, value: &TypedExpr) -> bool {
        match (&value.kind, &value.ty) {
            (TypedExprKind::Fn(_), _) => true,
            (TypedExprKind::Leaf(_), Type::Function(..)) => {
                (self.templates.of(value)).is_some_and(|template| !Self::is_path(&template))
            }
            _ => false,
        }
    }

    fn is_path(template: &RustTemplate) -> bool {
        ParsedTemplate::parse(&template.template).is_ok_and(|text| text.is_path())
    }

    pub(super) fn of_closure(&self, closure: &TypedExpr) -> Option<HeldFunctions> {
        self.functions.written_at(closure).map(HeldFunctions::from)
    }

    fn takes_no_borrow(lambda: &TypedLambda) -> bool {
        !(lambda.params.iter()).any(|parameter| parameter.ty.holds_reference())
    }
}
