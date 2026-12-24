use super::borrow_holding_types::BorrowHoldingTypes;
use super::stored_references::StoredReferences;
use crate::ownership::built_temporary::BuiltTemporary;
use crate::types::{
    Borrow, PassedCall, TypedArgument, TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr,
};

pub struct LentTemporaries<'r> {
    built: BuiltTemporary<'r>,
    stored: StoredReferences<'r>,
    holding: &'r BorrowHoldingTypes<'r>,
}

impl<'r> LentTemporaries<'r> {
    pub fn new(
        program: &'r TypedProgram,
        stored: StoredReferences<'r>,
        holding: &'r BorrowHoldingTypes<'r>,
    ) -> Self {
        Self {
            built: BuiltTemporary::new(program),
            stored,
            holding,
        }
    }

    pub fn lent_by<'e>(&self, argument: &'e TypedArgument) -> Option<&'e TypedExpr> {
        let built = match argument.borrow {
            Borrow::Shared | Borrow::Mutable => self.built_by(&argument.value),
            Borrow::None => self.behind(&argument.value),
            _ => None,
        };
        built.filter(|built| !self.holding.include(built.ty.referent()) || self.is_collected(built))
    }

    pub fn collected_by<'e>(&self, argument: &'e TypedArgument) -> Option<&'e TypedExpr> {
        (self.is_collected(&argument.value))
            .then(|| self.lent_by(argument))
            .flatten()
    }

    fn is_collected(&self, built: &TypedExpr) -> bool {
        PassedCall::of(built).is_some_and(|call| {
            (call.arguments.iter()).any(|argument| self.holding.is_iterator(&argument.value.ty))
        })
    }

    fn behind<'e>(&self, reference: &'e TypedExpr) -> Option<&'e TypedExpr> {
        match &reference.kind {
            _ if !reference.ty.is_reference() => None,
            TypedExprKind::Borrow(_, lent) => self.built_by(lent),
            TypedExprKind::Control(control) => {
                (control.tails().into_iter()).find_map(|branch| self.behind(branch))
            }
            TypedExprKind::Struct(TypedStructExpr::Field(..))
                if !self.stored.parts().are_read_through(reference) =>
            {
                self.built_by(reference)
            }
            _ => None,
        }
    }

    fn built_by<'e>(&self, value: &'e TypedExpr) -> Option<&'e TypedExpr> {
        self.built.is_built_by(value).then_some(value)
    }
}
