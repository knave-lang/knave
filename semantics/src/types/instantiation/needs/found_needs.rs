use std::rc::Rc;

use super::{Need, PassedType, SitedExpr};
use crate::types::instantiation::SoughtBodyUses;
use crate::types::passing::PassedCall;
use crate::types::ty::Type;

#[derive(Default)]
pub(in crate::types::instantiation) struct FoundNeeds {
    uses: SoughtBodyUses,
    needs: Vec<Need>,
}

impl FoundNeeds {
    pub(in crate::types::instantiation) fn among(uses: SoughtBodyUses) -> Self {
        Self {
            uses,
            needs: Vec::new(),
        }
    }

    pub(in crate::types::instantiation) fn into_needs(self) -> Vec<Need> {
        self.needs
    }

    pub(in crate::types::instantiation) fn add_call(
        &mut self,
        call: &PassedCall<'_>,
        used: SitedExpr<'_>,
    ) -> Option<usize> {
        if !self.uses.include(used.expr) {
            return None;
        }
        let arguments = call.arguments.iter();
        let argument_sites = arguments.map(|argument| argument.value.span).collect();
        Some(self.push(Need::of(call.callee, used.site, argument_sites)?))
    }

    pub(in crate::types::instantiation) fn add_held(
        &mut self,
        function: SitedExpr<'_>,
        held: Type,
    ) -> Option<usize> {
        let need = self.add(function);
        self.give_type(need, held);
        need
    }

    pub(in crate::types::instantiation) fn add(&mut self, used: SitedExpr<'_>) -> Option<usize> {
        if !self.uses.include(used.expr) {
            return None;
        }
        Some(self.push(Need::of(used.expr, used.site, Rc::default())?))
    }

    fn push(&mut self, need: Need) -> usize {
        self.needs.push(need);
        self.needs.len() - 1
    }

    pub(in crate::types::instantiation) fn finish_named_functions(
        &mut self,
        passed: &[PassedType],
        called: &Type,
    ) {
        let parameters = called.parameters().unwrap_or_default();
        for (passed, parameter) in passed.iter().zip(parameters) {
            if let PassedType::OfUnfinishedNeed { need, .. } = passed {
                self.give_type(*need, parameter.clone());
            }
        }
    }

    pub(in crate::types::instantiation) fn give_type(&mut self, position: Option<usize>, ty: Type) {
        if let Some(position) = position {
            self.needs[position].give_type(ty);
        }
    }
}
