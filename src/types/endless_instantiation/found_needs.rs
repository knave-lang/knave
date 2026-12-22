use std::rc::Rc;

use super::{Need, NeedTarget};
use crate::source::Span;
use crate::types::passing::PassedCall;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

#[derive(Default)]
pub(super) struct FoundNeeds {
    needs: Vec<Need>,
}

impl FoundNeeds {
    pub(super) fn into_needs(self) -> Vec<Need> {
        self.needs
    }

    pub(super) fn next_position(&self) -> usize {
        self.needs.len()
    }

    pub(super) fn add_call(&mut self, call: &PassedCall<'_>, site: Span) -> Option<usize> {
        let position = self.add(call.callee, site)?;
        let arguments = call.arguments.iter();
        self.needs[position].argument_sites =
            arguments.map(|argument| argument.value.span).collect();
        Some(position)
    }

    pub(super) fn add(&mut self, used: &TypedExpr, site: Span) -> Option<usize> {
        let target = NeedTarget::named_by(used)?;
        self.needs.push(Need {
            target,
            ty: used.ty.clone(),
            site,
            argument_sites: Rc::default(),
        });
        Some(self.needs.len() - 1)
    }

    pub(super) fn give_type(&mut self, position: Option<usize>, ty: Type) {
        if let Some(position) = position {
            self.needs[position].ty = ty;
        }
    }
}
