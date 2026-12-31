use super::literal_context::LiteralContext;
use super::typed_values::TypedValues;
use crate::emit::type_anchor::TypeAnchor;
use crate::types::TypedExpr;

pub(in crate::emit) struct BranchContexts<'s, 'a> {
    anchor: &'s TypeAnchor<'a>,
    typed: &'s TypedValues<'a>,
}

impl<'s, 'a> BranchContexts<'s, 'a> {
    pub(in crate::emit) fn new(anchor: &'s TypeAnchor<'a>, typed: &'s TypedValues<'a>) -> Self {
        Self { anchor, typed }
    }

    pub(in crate::emit) fn contexts(
        &self,
        tails: &[Option<&TypedExpr>],
        outer: LiteralContext,
    ) -> Vec<LiteralContext> {
        let reads_a_context = (tails.iter().flatten()).any(|tail| LiteralContext::is_read_by(tail));
        if outer == LiteralContext::Known || !reads_a_context {
            return vec![outer; tails.len()];
        }
        let mut contexts = vec![outer.min(self.beside_the_anchor(tails)); tails.len()];
        if let Some(anchor) = self.anchor_of(tails) {
            contexts[anchor] = outer;
        }
        contexts
    }

    fn beside_the_anchor(&self, tails: &[Option<&TypedExpr>]) -> LiteralContext {
        (tails.iter().flatten())
            .map(|tail| self.typed.beside(tail))
            .min()
            .unwrap_or(LiteralContext::Presumed)
    }

    fn anchor_of(&self, tails: &[Option<&TypedExpr>]) -> Option<usize> {
        let certainties = (tails.iter().enumerate())
            .filter_map(|(branch, tail)| Some((branch, self.anchor.certainty((*tail)?))));
        TypeAnchor::among(certainties)
    }
}
