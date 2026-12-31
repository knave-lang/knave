use super::definition_local_words::DefinitionLocalWords;
use super::lent_temporary::LentTemporary;
use crate::emit::plan::{CalleeDefinition, CalleeDefinitions, EmitPlan};
use crate::types::owners::PossibleBorrows;
use crate::types::{
    Borrow, Type, TypedArgument, TypedControl, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
    TypedStructExpr,
};

pub struct LendingWays<'p> {
    program: &'p TypedProgram,
    plan: &'p EmitPlan<'p>,
    locals: DefinitionLocalWords<'p>,
}

impl<'p> LendingWays<'p> {
    pub fn new(
        program: &'p TypedProgram,
        plan: &'p EmitPlan<'p>,
        locals: DefinitionLocalWords<'p>,
    ) -> Self {
        Self {
            program,
            plan,
            locals,
        }
    }

    pub fn lend_only_to_the_name(&self, lent: &LentTemporary) -> bool {
        self.holds_no_borrow(&lent.temporary().ty) && self.stores_no_borrow(lent.way())
    }

    fn holds_no_borrow(&self, temporary: &Type) -> bool {
        !PossibleBorrows::in_a_temporary(self.program).occur_in(temporary)
    }

    fn stores_no_borrow(&self, way: &[&TypedExpr]) -> bool {
        let first_call = (way.iter())
            .position(|node| matches!(node.kind, TypedExprKind::Call(..)))
            .unwrap_or(way.len());
        way.windows(2).enumerate().all(|(depth, step)| {
            let is_below_a_call = depth > first_call;
            self.keeps_no_borrow(step[0], step[1])
                && (is_below_a_call || !Self::extends_a_temporary(step[0]))
        })
    }

    fn extends_a_temporary(expr: &TypedExpr) -> bool {
        matches!(
            expr.kind,
            TypedExprKind::Borrow(..) | TypedExprKind::Struct(TypedStructExpr::Field(..))
        )
    }

    fn keeps_no_borrow(&self, parent: &TypedExpr, lent: &TypedExpr) -> bool {
        match &parent.kind {
            TypedExprKind::Call(callee, arguments) => {
                self.reaches_no_local(callee)
                    && (arguments.iter())
                        .filter(|argument| !std::ptr::eq(&argument.value, lent))
                        .all(|argument| self.stores_nothing(argument))
            }
            TypedExprKind::Variant(_, values, _) => self.hold_no_borrow(values.iter(), lent),
            TypedExprKind::Struct(TypedStructExpr::New(_, fields)) => {
                self.hold_no_borrow(fields.iter().map(|(_, value)| value), lent)
            }
            TypedExprKind::Borrow(..)
            | TypedExprKind::Struct(TypedStructExpr::Field(..))
            | TypedExprKind::Try { .. }
            | TypedExprKind::Control(TypedControl::If(..)) => true,
            _ => false,
        }
    }

    fn reaches_no_local(&self, callee: &TypedExpr) -> bool {
        match CalleeDefinitions::new(self.plan).of(callee) {
            CalleeDefinition::Template { template, .. } => !self.locals.are_named_in(template),
            _ => matches!(callee.kind, TypedExprKind::Leaf(TypedLeaf::Global(..))),
        }
    }

    fn stores_nothing(&self, argument: &TypedArgument) -> bool {
        argument.borrow != Borrow::Mutable
            && !PossibleBorrows::beside_a_temporary(self.program).occur_in(&argument.value.ty)
    }

    fn hold_no_borrow<'e>(
        &self,
        parts: impl IntoIterator<Item = &'e TypedExpr>,
        lent: &TypedExpr,
    ) -> bool {
        let borrows = PossibleBorrows::beside_a_temporary(self.program);
        (parts.into_iter())
            .filter(|part| !std::ptr::eq(*part, lent))
            .all(|part| !borrows.occur_in(&part.ty))
    }
}
