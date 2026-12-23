use std::rc::Rc;

use super::{CompiledCode, Need, PassedType};
use crate::types::passing::PassedCall;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

#[derive(Default)]
pub(super) struct FoundNeeds {
    code: Rc<CompiledCode>,
    needs: Vec<Need>,
}

impl FoundNeeds {
    pub(super) fn within(code: Rc<CompiledCode>) -> Self {
        Self {
            code,
            needs: Vec::new(),
        }
    }

    pub(super) fn into_needs(self) -> Vec<Need> {
        self.needs
    }

    pub(super) fn add_call(&mut self, call: &PassedCall<'_>, used: &TypedExpr) -> Option<usize> {
        if !self.code.surely_uses(used) {
            return None;
        }
        let arguments = call.arguments.iter();
        let argument_sites = arguments.map(|argument| argument.value.span).collect();
        Some(self.push(Need::of(call.callee, used.span, argument_sites)?))
    }

    pub(super) fn add_held(&mut self, function: &TypedExpr, held: Type) -> Option<usize> {
        let need = self.add(function);
        self.give_type(need, held);
        need
    }

    pub(super) fn add(&mut self, used: &TypedExpr) -> Option<usize> {
        if !self.code.surely_uses(used) {
            return None;
        }
        Some(self.push(Need::of(used, used.span, Rc::default())?))
    }

    fn push(&mut self, need: Need) -> usize {
        self.needs.push(need);
        self.needs.len() - 1
    }

    pub(super) fn finish_named_functions(&mut self, passed: &[PassedType], called: &Type) {
        let parameters = called.parameters().unwrap_or_default();
        for (passed, parameter) in passed.iter().zip(parameters) {
            if let PassedType::OfUnfinishedNeed { need, .. } = passed {
                self.give_type(*need, parameter.clone());
            }
        }
    }

    pub(super) fn give_type(&mut self, position: Option<usize>, ty: Type) {
        if let Some(position) = position {
            self.needs[position].give_type(ty);
        }
    }
}
