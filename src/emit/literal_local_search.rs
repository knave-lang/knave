use super::fixity::Fixity;
use super::fixity_judge::FixityJudge;
use super::generic_callees::GenericCallees;
use super::let_binder::LetBinder;
use super::literal_locals::LiteralLocals;
use super::open_literals::OpenLiterals;
use super::type_context::TypeContext;
use super::waiting_locals::WaitingLocals;
use crate::types::{
    TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedMatch,
};

pub(super) struct LiteralLocalSearch<'a> {
    judge: FixityJudge<'a>,
    binders: LetBinder<'a>,
}

impl<'a> LiteralLocalSearch<'a> {
    pub(super) fn new(callees: &'a GenericCallees<'a>, open_literals: &'a OpenLiterals) -> Self {
        Self {
            judge: FixityJudge::new(callees, open_literals, LiteralLocals::default()),
            binders: LetBinder::new(callees.program(), callees.plan()),
        }
    }

    pub(super) fn judge_of(mut self, value: &TypedExpr) -> FixityJudge<'a> {
        self.expr(value);
        self.judge
    }

    fn expr(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Fn(lambda) => self.block(&lambda.body),
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matching(matched),
            _ => (expr.children().into_iter()).for_each(|child| self.expr(child)),
        }
    }

    fn block(&mut self, block: &TypedBlock) {
        for item in &block.items {
            self.expr(item.expr());
            if let TypedBodyItem::Let(binder, value) = item
                && self.binders.context(binder, value) == TypeContext::Unknown
            {
                self.hold_what_a_literal_types(&[binder], value);
            }
        }
    }

    fn matching(&mut self, matched: &TypedMatch) {
        self.expr(&matched.value);
        for arm in &matched.arms {
            self.hold_what_a_literal_types(&arm.pattern.binders(), &matched.value);
            self.block(&arm.body);
        }
    }

    fn hold_what_a_literal_types(&mut self, binders: &[&TypedBinder], value: &TypedExpr) {
        if self.judge.all(&[value], &WaitingLocals::default()) == [Fixity::FallbackLiteral] {
            for binder in binders {
                self.judge.literal_locals_mut().hold(binder.binding);
            }
        }
    }
}
