use std::rc::Rc;

use super::elided_ties::ElidedTies;
use super::iterated_items::IteratedItems;
use super::let_values::LetValues;
use super::template_call_ties::TemplateCallTies;
use super::variable_ties::VariableTies;
use crate::core::BindingId;
use crate::ownership::call_ties::CallTies;
use crate::ownership::emitted_signatures::KeptPart;
use crate::ownership::kept_by_result::KeptByResult;
use crate::ownership::result_ties::ResultTies;
use crate::ownership::signature_ties::SignatureTies;
use crate::types::{
    PassedCall, TemplateTies, Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct CertainTies<'p> {
    ties: Rc<ResultTies<'p>>,
    of_templates: TemplateCallTies<'p>,
    items: IteratedItems<'p>,
    program: &'p TypedProgram,
    lets: &'p LetValues<'p>,
}

impl<'p> CertainTies<'p> {
    pub fn new(
        ties: Rc<ResultTies<'p>>,
        items: IteratedItems<'p>,
        lets: &'p LetValues<'p>,
    ) -> Self {
        let program = ties.program();
        Self {
            ties,
            of_templates: TemplateCallTies::new(program, lets),
            items,
            program,
            lets,
        }
    }
}

impl CallTies for CertainTies<'_> {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies> {
        self.result_surely_holds_its_ties(call.callee)
            .then(|| self.ties.of(call))
            .flatten()
            .map(|ties| self.whole_ties(call, ties))
    }

    fn kept_until_the_call<'e>(
        &'e self,
        _call: PassedCall<'e>,
        _position: usize,
    ) -> Option<KeptPart<'e>> {
        None
    }

    fn leave_out(&self, callee: &TypedExpr, position: usize) -> bool {
        self.ties.leave_out(callee, position)
    }

    fn references_declared(&self, callee: &TypedExpr, position: usize) -> usize {
        self.ties.references_declared(callee, position)
    }

    fn lends_a_written_mut_at_the_call(&self, callee: &TypedExpr, position: usize) -> bool {
        (self.ties).lends_a_written_mut_at_the_call(callee, position)
    }

    fn is_a_written_template(&self, callee: &TypedExpr) -> bool {
        self.ties.is_a_written_template(callee)
    }

    fn emitted_order(&self, call: PassedCall<'_>) -> Vec<usize> {
        self.ties.emitted_order(call)
    }

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult {
        KeptByResult::ResultsOf(self.closures_traced_through(callee))
    }
}

impl CertainTies<'_> {
    fn result_surely_holds_its_ties(&self, callee: &TypedExpr) -> bool {
        let Type::Function(_, parameters, result) = &callee.ty else {
            return false;
        };
        let takes_a_function = parameters
            .iter()
            .any(|parameter| matches!(parameter, Type::Function(..)));
        let keeps_what_it_takes = self.items.exist_in(result)
            || parameters
                .iter()
                .all(|parameter| self.items.borrow_from_the_source(parameter));
        !takes_a_function && keeps_what_it_takes
    }

    fn whole_ties(&self, call: PassedCall<'_>, ties: TemplateTies) -> TemplateTies {
        match self.ties.signature(call.callee) {
            Some((signature, declared)) => {
                self.ties_by_lifetime(&signature, declared, ties)
                    | VariableTies::of(self.program, declared, &call.callee.ty)
            }
            None => self.of_templates.whole(call, ties),
        }
    }

    fn ties_by_lifetime(
        &self,
        signature: &SignatureTies,
        declared: &Type,
        ties: TemplateTies,
    ) -> TemplateTies {
        match signature {
            SignatureTies::Named(positions) => {
                ties.keeping(|position, _| positions.contains(&position))
            }
            SignatureTies::Elided => ties | ElidedTies::of(self.program, declared),
        }
    }

    fn closures_traced_through(&self, callee: &TypedExpr) -> Vec<BindingId> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(closure))
                if self.may_return_a_borrow(*closure, &callee.ty) =>
            {
                vec![*closure]
            }
            TypedExprKind::Control(control) => (control.results().into_iter())
                .flat_map(|tail| self.closures_traced_through(tail))
                .collect(),
            _ => Vec::new(),
        }
    }

    fn may_return_a_borrow(&self, closure: BindingId, called: &Type) -> bool {
        self.lets.value(closure).is_some() || self.program.type_holds_borrow(called)
    }
}
