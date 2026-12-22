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

    pub(super) fn add_call(&mut self, call: &PassedCall<'_>, site: Span) -> Option<usize> {
        let arguments = call.arguments.iter();
        let argument_sites = arguments.map(|argument| argument.value.span).collect();
        let need = Self::need_of(call.callee, site)?;
        Some(self.push(need.with_argument_sites(argument_sites)))
    }

    pub(super) fn add(&mut self, used: &TypedExpr, site: Span) -> Option<usize> {
        Some(self.push(Self::need_of(used, site)?))
    }

    fn need_of(used: &TypedExpr, site: Span) -> Option<Need> {
        Some(Need::at(site, NeedTarget::named_by(used)?, used.ty.clone()))
    }

    fn push(&mut self, need: Need) -> usize {
        self.needs.push(need);
        self.needs.len() - 1
    }

    pub(super) fn give_type(&mut self, position: Option<usize>, ty: Type) {
        if let Some(position) = position {
            self.needs[position].give_type(ty);
        }
    }
}
