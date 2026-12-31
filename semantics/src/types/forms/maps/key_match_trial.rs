use super::key_match::KeyMatch;
use crate::source::Span;
use crate::types::forms::{LiteralKinds, UnificationTrials};
use crate::types::literals::LiteralKind;
use crate::types::ty::Type;

pub(in crate::types::forms) struct KeyMatchTrial<'c, C> {
    context: &'c C,
    span: Span,
}

impl<'c, C: LiteralKinds + UnificationTrials> KeyMatchTrial<'c, C> {
    pub(in crate::types::forms) fn new(context: &'c C, span: Span) -> Self {
        Self { context, span }
    }

    pub(in crate::types::forms) fn accepts(&self, candidate: &KeyMatch) -> bool {
        !self.makes_an_integer_key_a_float(candidate)
            && (self.context).could_unify(&candidate.key, &candidate.query, self.span)
    }

    fn makes_an_integer_key_a_float(&self, candidate: &KeyMatch) -> bool {
        self.is_integer_literal(&candidate.key) && self.is_float(&candidate.query)
            || (candidate.parts().iter()).any(|part| self.makes_an_integer_key_a_float(part))
    }

    fn is_integer_literal(&self, value: &Type) -> bool {
        self.literal_kind_of(value) == Some(LiteralKind::Integer)
    }

    fn is_float(&self, value: &Type) -> bool {
        matches!(value, Type::Primitive(primitive) if primitive.is_float())
            || self.literal_kind_of(value) == Some(LiteralKind::Float)
    }

    fn literal_kind_of(&self, value: &Type) -> Option<LiteralKind> {
        match value {
            Type::Var(var) => self.context.literal_kind(*var),
            _ => None,
        }
    }
}
