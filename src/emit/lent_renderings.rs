use std::rc::Rc;

use super::called_templates::CalledTemplates;
use super::plan::EmitPlan;
use super::template::judged_templates::JudgedTemplates;
use crate::core::{
    ParsedTemplate, PlaceholderOrder, ReferenceKind, RustTemplate, TemplateExpression,
    TemplateValue, TypeExpr, TypeExprKind,
};
use crate::types::{
    Borrow, PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, TypedProgram,
};

pub(super) struct LentRenderings<'p> {
    called: CalledTemplates<'p>,
    judged: &'p JudgedTemplates,
}

impl<'p> LentRenderings<'p> {
    pub(super) fn new(program: &'p TypedProgram, plan: &'p EmitPlan<'p>) -> Self {
        Self {
            called: CalledTemplates::new(program, plan),
            judged: plan.templates().judged(),
        }
    }

    pub(super) fn at<'e>(
        &self,
        parameter: &Type,
        argument: &'e TypedArgument,
    ) -> Option<(Rc<RustTemplate>, &'e TypedExpr)> {
        let form = Self::lent_value(argument)?;
        let template = self.template_of(form)?;
        let lent = template.lent.as_deref()?;
        let written = Self::borrows(parameter, &lent.target) && self.stands_alone(&lent.template);
        written.then(|| {
            let rendering = RustTemplate {
                template: Rc::clone(&lent.template),
                ..RustTemplate::clone(&template)
            };
            (Rc::new(rendering), form)
        })
    }

    pub(super) fn may_replace(argument: &TypedArgument) -> bool {
        Self::lent_value(argument).is_some()
    }

    fn lent_value(argument: &TypedArgument) -> Option<&TypedExpr> {
        match &argument.value.kind {
            TypedExprKind::Borrow(ReferenceKind::Shared, value) => Some(value),
            _ => (argument.borrow == Borrow::Shared).then_some(&argument.value),
        }
    }

    fn template_of(&self, form: &TypedExpr) -> Option<Rc<RustTemplate>> {
        let callee = PassedCall::of(form).map_or(form, |call| call.callee);
        (self.called.of(callee)).filter(|_| !CalledTemplates::is_inline_with_clauses(callee))
    }

    fn stands_alone(&self, text: &Rc<str>) -> bool {
        let parsed = self.judged.parsed(text);
        !PlaceholderOrder::of(&parsed).repeats_or_reorders_arguments()
            && Self::builds_a_value(&parsed)
    }

    fn builds_a_value(parsed: &ParsedTemplate) -> bool {
        let operation = parsed.operation();
        (operation.expression()).is_ok_and(|expression| match expression.unwrapped() {
            TemplateExpression::Reference { value, .. } => TemplateValue::of(value).is_built(),
            TemplateExpression::Literal(_) => true,
            _ => false,
        })
    }

    fn borrows(parameter: &Type, view: &TypeExpr) -> bool {
        let (Type::Ref(_, borrowed), TypeExprKind::Reference(_, _, viewed)) =
            (parameter, view.kind())
        else {
            return false;
        };
        match (&**borrowed, viewed.kind()) {
            (Type::Primitive(borrowed), TypeExprKind::Primitive(viewed)) => borrowed == viewed,
            (Type::Named(borrowed, _), TypeExprKind::Named(viewed, _)) => borrowed == viewed,
            _ => false,
        }
    }
}
