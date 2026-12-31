use std::rc::Rc;

use super::called_templates::CalledTemplates;
use super::declared_parameters::DeclaredParameters;
use super::plan::EmitPlan;
use super::standalone_text::StandaloneText;
use super::template::JudgedTemplates;
use crate::core::{ReferenceKind, RustTemplate};
use crate::types::owners::LentView;
use crate::types::{
    Borrow, PassedCall, Type, TypedArgument, TypedExpr, TypedExprKind, TypedProgram,
};

pub(super) struct LentRenderings<'p> {
    called: CalledTemplates<'p>,
    declared: DeclaredParameters<'p>,
    judged: &'p JudgedTemplates,
}

impl<'p> LentRenderings<'p> {
    pub(super) fn new(program: &'p TypedProgram, plan: &'p EmitPlan<'p>) -> Self {
        Self {
            called: CalledTemplates::new(program, plan),
            declared: DeclaredParameters::new(program, plan),
            judged: plan.templates().judged(),
        }
    }

    pub(super) fn at<'e, 't>(
        &self,
        argument: &'e TypedArgument,
        parameter: &dyn Fn(DeclaredParameters<'p>) -> Option<&'t Type>,
    ) -> Option<(Rc<RustTemplate>, &'e TypedExpr)> {
        let form = Self::lent_value(argument)?;
        let template = self.template_of(form)?;
        let lent = template.lent.as_deref()?;
        let written = LentView::new(&lent.target).is_taken_by(parameter(self.declared)?)
            && StandaloneText::new(&self.judged.parsed(&lent.template)).lends_no_argument();
        written.then(|| {
            let rendering = RustTemplate {
                template: Rc::clone(&lent.template),
                ..RustTemplate::clone(&template)
            };
            (Rc::new(rendering), form)
        })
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
}
