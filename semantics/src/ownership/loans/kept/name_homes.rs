use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::ownership::loans::call_rules::drop_rules::DropRules;
use crate::ownership::loans::walks::body_form::BodyForm;
use crate::types::owners::{EmittedBlock, HomePlace, NameHome, OpenedTail};
use crate::types::{
    PassedCall, TailCalls, TypedArm, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLambda, TypedMatch, TypedProgram,
};

pub struct NameHomes<'n> {
    program: &'n TypedProgram,
    drops: &'n DropRules<'n>,
    kept: &'n FxHashSet<BindingId>,
    depth: usize,
    scopes: usize,
    homes: FxHashMap<BindingId, NameHome>,
}

#[derive(Clone, Copy)]
struct DeclaringStatement {
    depth: usize,
    scopes: usize,
    place: HomePlace,
}

impl<'n> NameHomes<'n> {
    pub fn of(
        (program, drops): (&'n TypedProgram, &'n DropRules<'n>),
        kept: &'n FxHashSet<BindingId>,
        form: BodyForm<'_>,
    ) -> FxHashMap<BindingId, NameHome> {
        let mut homes = Self {
            program,
            drops,
            kept,
            depth: 0,
            scopes: 0,
            homes: FxHashMap::default(),
        };
        match form {
            BodyForm::Function(definition, lambda) => homes.body(Some(definition.binding), lambda),
            BodyForm::Closure(lambda) => homes.closure(lambda),
            BodyForm::Value(_) => {}
        }
        homes.homes
    }

    fn body(&mut self, function: Option<BindingId>, lambda: &TypedLambda) {
        if TailCalls::of(function, lambda).repeat() {
            self.inside(&lambda.body, None, Self::repeated_tail);
        } else {
            self.inside(&lambda.body, None, Self::tail);
        }
    }

    fn inside(
        &mut self,
        block: &TypedBlock,
        around: Option<DeclaringStatement>,
        tail: fn(&mut Self, &TypedExpr, Option<DeclaringStatement>),
    ) {
        let depth = EmittedBlock::of(block).depth();
        self.depth += depth;
        self.scopes += 1;
        let last = block.items.len().saturating_sub(1);
        for (position, item) in block.items.iter().enumerate() {
            match item {
                TypedBodyItem::Let(_, value) => {
                    self.value(value, around.or(self.statement(HomePlace::Block)));
                }
                TypedBodyItem::Expr(value) if position == last => tail(self, value, around),
                TypedBodyItem::Expr(value) => {
                    self.value(value, self.statement(HomePlace::Statement));
                }
            }
        }
        self.depth -= depth;
        self.scopes -= 1;
    }

    fn statement(&self, place: HomePlace) -> Option<DeclaringStatement> {
        Some(DeclaringStatement {
            depth: self.depth,
            scopes: self.scopes,
            place,
        })
    }

    fn repeated_tail(&mut self, tail: &TypedExpr, around: Option<DeclaringStatement>) {
        let around = around.or(self.statement(HomePlace::Block));
        self.repeated(tail, around);
    }

    fn repeated(&mut self, tail: &TypedExpr, around: Option<DeclaringStatement>) {
        match &tail.kind {
            TypedExprKind::Control(TypedControl::If(test, then, otherwise)) => {
                self.value(test, around);
                self.repeated(then, around);
                self.repeated(otherwise, around);
            }
            TypedExprKind::Control(TypedControl::Block(block)) => {
                self.inside(block, self.reaching(tail, around), Self::repeated_tail);
            }
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                self.matched(matched, around);
                for arm in &matched.arms {
                    self.inside(&arm.body, self.reaching(tail, around), Self::repeated_tail);
                }
            }
            _ => self.value(tail, around),
        }
    }

    fn tail(&mut self, tail: &TypedExpr, around: Option<DeclaringStatement>) {
        if OpenedTail::of(tail, self.program).is_some() {
            self.value(tail, around);
        } else {
            self.value(tail, around.or(self.statement(HomePlace::Block)));
        }
    }

    fn value(&mut self, value: &TypedExpr, statement: Option<DeclaringStatement>) {
        match &value.kind {
            TypedExprKind::Fn(lambda) => self.closure(lambda),
            TypedExprKind::Control(TypedControl::Block(block)) => {
                self.inside(block, self.reaching(value, statement), Self::tail);
            }
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                self.matched(matched, statement);
                let around = self.reaching(value, statement);
                match matched.sole_sure_arm(self.program) {
                    Some(arm) => self.inside(&arm.body, around, Self::tail),
                    None => (matched.arms.iter()).for_each(|arm| self.arm(arm, around)),
                }
            }
            _ => self.children(value, statement),
        }
    }

    fn reaching(
        &self,
        value: &TypedExpr,
        statement: Option<DeclaringStatement>,
    ) -> Option<DeclaringStatement> {
        statement.filter(|_| self.program.type_holds_borrow(&value.ty))
    }

    fn matched(&mut self, matched: &TypedMatch, statement: Option<DeclaringStatement>) {
        let opened = usize::from(self.drops.binds_apart(matched));
        self.scopes += opened;
        self.value(&matched.value, statement);
        self.scopes -= opened;
        let Some(statement) = statement else {
            return;
        };
        let home = NameHome {
            blocks_out: self.depth - statement.depth,
            scopes_out: self.scopes - statement.scopes,
            place: statement.place,
        };
        for binder in matched.arms.iter().flat_map(|arm| arm.pattern.binders()) {
            if self.kept.contains(&binder.binding) {
                self.homes.insert(binder.binding, home);
            }
        }
    }

    fn arm(&mut self, arm: &TypedArm, around: Option<DeclaringStatement>) {
        match arm.body.items.as_slice() {
            [TypedBodyItem::Expr(only)] if !self.is_a_sure_match(only) => {
                self.inside(&arm.body, around, Self::only_value);
            }
            _ => self.inside(&arm.body, around, Self::tail),
        }
    }

    fn is_a_sure_match(&self, value: &TypedExpr) -> bool {
        matches!(
            OpenedTail::of(value, self.program),
            Some(OpenedTail::SureMatch(..))
        )
    }

    fn only_value(&mut self, value: &TypedExpr, around: Option<DeclaringStatement>) {
        self.value(value, around.or(self.statement(HomePlace::Block)));
    }

    fn closure(&mut self, lambda: &TypedLambda) {
        let is_one_value = matches!(lambda.body.items.as_slice(), [TypedBodyItem::Expr(_)]);
        if is_one_value && !TailCalls::of(None, lambda).repeat() {
            self.inside(&lambda.body, None, Self::only_value);
        } else {
            self.body(None, lambda);
        }
    }

    fn children(&mut self, value: &TypedExpr, statement: Option<DeclaringStatement>) {
        let Some(PassedCall { callee, arguments }) = PassedCall::of(value) else {
            for child in value.children() {
                self.value(child, statement);
            }
            return;
        };
        match TypedLambda::inlinable_literal(callee) {
            Some(lambda) => self.body(None, lambda),
            None => self.value(callee, statement),
        }
        for (position, argument) in arguments.iter().enumerate() {
            let is_deferred = self.drops.calls().defers(callee, position);
            self.value(&argument.value, statement.filter(|_| !is_deferred));
        }
    }
}
