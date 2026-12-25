use super::fixity::Fixity;
use super::fixity_judge::FixityJudge;
use super::generic_callees::GenericCallees;
use super::instantiation_ledger::InstantiationLedger;
use super::let_binder::LetBinder;
use super::open_literals::OpenLiterals;
use super::open_values::OpenValues;
use super::type_context::TypeContext;
use super::untyped_locals::UntypedLocals;
use crate::types::{
    TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedMatch,
};

pub(super) struct UntypedLocalSearch<'a> {
    judge: FixityJudge<'a>,
    untouched: InstantiationLedger<'a>,
    ledger: InstantiationLedger<'a>,
    binders: LetBinder<'a>,
    open_values: OpenValues<'a>,
}

impl<'a> UntypedLocalSearch<'a> {
    pub(super) fn new(callees: &'a GenericCallees<'a>, open_literals: &'a OpenLiterals) -> Self {
        Self {
            judge: FixityJudge::new(callees, open_literals, UntypedLocals::default()),
            untouched: InstantiationLedger::new(callees),
            ledger: InstantiationLedger::new(callees),
            binders: LetBinder::new(callees.program(), callees.plan()),
            open_values: OpenValues::new(callees),
        }
    }

    pub(super) fn before(
        mut self,
        value: &TypedExpr,
    ) -> (FixityJudge<'a>, InstantiationLedger<'a>) {
        self.expr(value);
        (self.judge, self.ledger)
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
                self.hold(&[binder], value);
            }
        }
    }

    fn matching(&mut self, matched: &TypedMatch) {
        self.expr(&matched.value);
        for arm in &matched.arms {
            self.hold(&arm.pattern.binders(), &matched.value);
            self.block(&arm.body);
        }
    }

    fn hold(&mut self, binders: &[&TypedBinder], value: &TypedExpr) {
        let untyped = self.untyped_fixity(value);
        let expected = self.judge.judge(value, &self.ledger);
        for binder in binders {
            match untyped {
                Some(fixity) => (self.judge.untyped_locals_mut()).hold(binder.binding, fixity),
                None => self.ledger.expect(binder.binding, expected),
            }
        }
    }

    fn untyped_fixity(&self, value: &TypedExpr) -> Option<Fixity> {
        if self.open_values.contain(value) {
            return Some(Fixity::Unfixed);
        }
        let fixity = self.judge.judge(value, &self.untouched);
        (fixity == Fixity::FallbackLiteral).then_some(fixity)
    }
}
