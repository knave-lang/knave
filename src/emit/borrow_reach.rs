use rustc_hash::{FxHashMap, FxHashSet};

use super::owner_rules::OwnerRules;
use crate::core::BindingId;
use crate::types::{
    Borrow, PassedCall, TypedArgument, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLambda, TypedLeaf, TypedMatch,
};

pub struct BorrowReach {
    reached: FxHashSet<BindingId>,
}

impl BorrowReach {
    pub fn of(rules: &OwnerRules<'_>, block: &TypedBlock) -> Self {
        let mut flows = BorrowFlows::new(rules);
        flows.block(block);
        let mut search = ReachSearch::new(rules, &flows);
        block
            .tail()
            .into_iter()
            .chain(flows.stored.iter().copied())
            .for_each(|expr| search.expr(expr));
        search.found
    }

    pub fn reaches(&self, local: BindingId) -> bool {
        self.reached.contains(&local)
    }
}

struct BorrowFlows<'r, 'p, 'e> {
    rules: &'r OwnerRules<'p>,
    sources: FxHashMap<BindingId, &'e TypedExpr>,
    stored: Vec<&'e TypedExpr>,
}

impl<'r, 'p, 'e> BorrowFlows<'r, 'p, 'e> {
    fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self {
            rules,
            sources: FxHashMap::default(),
            stored: Vec::new(),
        }
    }

    fn block(&mut self, block: &'e TypedBlock) {
        for item in &block.items {
            match item {
                TypedBodyItem::Let(binder, value) => {
                    self.sources.insert(binder.binding, value);
                    self.expr(value);
                }
                TypedBodyItem::Expr(expr) => self.expr(expr),
            }
        }
    }

    fn expr(&mut self, expr: &'e TypedExpr) {
        match &expr.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matching(matched),
            TypedExprKind::Fn(lambda) => self.block(&lambda.body),
            TypedExprKind::Call(callee, arguments)
                if let Some(lambda) = TypedLambda::inlinable_literal(callee) =>
            {
                self.inlined_call(lambda, arguments);
            }
            TypedExprKind::Recur(arguments) => {
                self.stored
                    .extend(arguments.iter().map(|argument| &argument.value));
                self.children(expr);
            }
            _ => {
                if let Some(call) = PassedCall::of(expr) {
                    self.call(call);
                }
                self.children(expr);
            }
        }
    }

    fn children(&mut self, expr: &'e TypedExpr) {
        for child in expr.children() {
            self.expr(child);
        }
    }

    fn matching(&mut self, matched: &'e TypedMatch) {
        self.expr(&matched.value);
        for arm in &matched.arms {
            for binder in arm.pattern.binders() {
                self.sources.insert(binder.binding, &matched.value);
            }
            self.block(&arm.body);
        }
    }

    fn inlined_call(&mut self, lambda: &'e TypedLambda, arguments: &'e [TypedArgument]) {
        for (parameter, argument) in lambda.params.iter().zip(arguments) {
            self.sources.insert(parameter.binding, &argument.value);
            self.expr(&argument.value);
        }
        self.block(&lambda.body);
    }

    fn call(&mut self, call: PassedCall<'e>) {
        let PassedCall { callee, arguments } = call;
        let is_kept_by_the_callee = !matches!(
            callee.kind,
            TypedExprKind::Leaf(TypedLeaf::Global(_) | TypedLeaf::Rust(_))
        );
        for (position, argument) in arguments.iter().enumerate() {
            let is_kept_by_another = (arguments.iter().enumerate())
                .any(|(other, target)| other != position && self.may_store(target));
            if (is_kept_by_the_callee || is_kept_by_another)
                && !self.rules.is_untied(callee, position)
            {
                self.stored.push(&argument.value);
            }
        }
    }

    fn may_store(&self, target: &TypedArgument) -> bool {
        target.borrow == Borrow::Mutable || self.rules.held_borrows().may_store(&target.value.ty)
    }
}

struct ReachSearch<'f, 'r, 'p, 'e> {
    rules: &'r OwnerRules<'p>,
    flows: &'f BorrowFlows<'r, 'p, 'e>,
    found: BorrowReach,
}

impl<'f, 'r, 'p, 'e> ReachSearch<'f, 'r, 'p, 'e> {
    fn new(rules: &'r OwnerRules<'p>, flows: &'f BorrowFlows<'r, 'p, 'e>) -> Self {
        Self {
            rules,
            flows,
            found: BorrowReach {
                reached: FxHashSet::default(),
            },
        }
    }

    fn expr(&mut self, expr: &'e TypedExpr) {
        if !self.rules.held_borrows().may_hold(&expr.ty) {
            return;
        }
        match &expr.kind {
            TypedExprKind::Leaf(leaf) => self.leaf(leaf),
            TypedExprKind::Fn(_) => self.captures(expr),
            TypedExprKind::Control(control) => {
                (control.results().into_iter()).for_each(|result| self.expr(result));
            }
            _ if let Some(call) = PassedCall::of(expr) => self.call(call),
            _ => (expr.children().into_iter()).for_each(|child| self.expr(child)),
        }
    }

    fn leaf(&mut self, leaf: &TypedLeaf) {
        if let TypedLeaf::Local(binding) = leaf {
            self.local(*binding);
        }
    }

    fn captures(&mut self, expr: &'e TypedExpr) {
        if let TypedExprKind::Leaf(leaf) = &expr.kind {
            self.leaf(leaf);
        }
        for child in expr.children() {
            self.captures(child);
        }
    }

    fn call(&mut self, call: PassedCall<'e>) {
        let PassedCall { callee, arguments } = call;
        if let Some(lambda) = TypedLambda::inlinable_literal(callee) {
            return (lambda.body.tail().into_iter()).for_each(|tail| self.expr(tail));
        }
        self.expr(callee);
        for (position, argument) in arguments.iter().enumerate() {
            if !self.rules.is_untied(callee, position) {
                self.expr(&argument.value);
            }
        }
    }

    fn local(&mut self, binding: BindingId) {
        if !self.found.reached.insert(binding) {
            return;
        }
        if let Some(source) = self.flows.sources.get(&binding) {
            self.expr(source);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::BorrowReach;
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::test_program::TestProgram;
    use crate::types::{TypedBodyItem, TypedControl, TypedExprKind};

    struct ReachFixture {
        program: TestProgram,
    }

    impl ReachFixture {
        const DECLARATIONS: &str = "
            (deftype file (rust \"std::fs::File\"))
            (def make-file (rust \"std::fs::File::open(\\\"a\\\").unwrap()\" (fn () file)))
            (type peek (fn ((ref file)) (ref file)))
            (defn peek (f) f)
            (type size (fn ((ref file)) int))
            (defn size (f) 1)
            (type pick (where ('a 'b) (fn ((ref 'a file) (ref 'b str)) (ref 'b str))))
            (defn pick (f text) text)
            (defstruct opened :file (ref file) :count int)
            (def fill! (rust \"{0}.file = {1}\"
              (where ('a) (fn ((mut opened) (ref 'a file)) unit))))
            (def recount! (rust \"{0}.count = 2\" (fn ((mut opened)) unit)))";

        fn new(block: &str) -> Self {
            Self {
                program: TestProgram::new(
                    format!(
                        "{}
                     (defn build (flag other)
                       (local x (do (local g (peek (make-file))) {block}))
                       (println (size other))
                       1)
                     (defn main () (println (build true (make-file))))",
                        Self::DECLARATIONS
                    )
                    .leak(),
                ),
            }
        }

        fn reaches(block: &str) -> bool {
            let fixture = Self::new(block);
            let program = &fixture.program;
            let value = program.last_let_value("build");
            let TypedExprKind::Control(TypedControl::Block(block)) = &value.kind else {
                panic!("the local's value is a block");
            };
            let TypedBodyItem::Let(binder, _) = &block.items[0] else {
                panic!("the block starts with a local");
            };
            let plan = program.plan();
            let rules = OwnerRules::new(program.program(), &plan, value);
            BorrowReach::of(&rules, block).reaches(binder.binding)
        }

        fn assert_each(blocks: &[&str], expected: bool) {
            for block in blocks {
                assert_eq!(Self::reaches(block), expected, "{block}");
            }
        }
    }

    #[test]
    fn a_local_that_the_value_passes_on_reaches_it() {
        ReachFixture::assert_each(
            &[
                "g",
                "(local h g) h",
                "(if flag g (peek (ref other)))",
                "(local r (ref g)) (deref r)",
                "(->opened :file g :count 1)",
                "(match (some g) ((some h) h) (none (peek (ref other))))",
            ],
            true,
        );
    }

    #[test]
    fn a_local_that_a_call_passes_on_reaches_the_value() {
        ReachFixture::assert_each(
            &[
                "(peek g)",
                "((fn (h) h) g)",
                "((fn (n) g) 1)",
                "(loop (i 0) (if (< i 2) (recur (+ i 1)) g))",
                "(loop (h (peek (ref other)) i 0) (if (< i 2) (recur g (+ i 1)) h))",
                "(local f (fn () g)) (f)",
                "(local f (fn () (size g))) f",
            ],
            true,
        );
    }

    #[test]
    fn a_local_that_something_stores_reaches_the_value() {
        ReachFixture::assert_each(
            &[
                "(local v (vec)) (push! v g) v",
                "(local r (pair (peek (ref other)) 1)) (local h (pair g 2)) (set! r h) r",
                "(local v (vec)) (local w (vec g)) (for-each (iter w) (fn (y) (push! v (deref y)))) v",
                "(local v (vec)) (if flag (push! v g) (do)) v",
                "(local v (vec)) (local f (fn (h) (push! v h))) (f g) v",
                "(local o (->opened :file (peek (ref other)) :count 1)) (fill! o g) o",
                "(local v (vec))
                 (loop (h (peek (ref other)) i 0)
                   (push! v h)
                   (if (< i 2) (recur g (+ i 1)) (do)))
                 v",
            ],
            true,
        );
    }

    #[test]
    fn a_local_that_the_value_only_reads_does_not_reach_it() {
        ReachFixture::assert_each(
            &[
                "(size g)",
                "(println (size g)) \"s\"",
                "(if (< (size g) 2) \"s\" \"t\")",
                "(pick g \"s\")",
                "(:count (->opened :file g :count 1))",
                "(local w (vec g)) (println (len w)) \"s\"",
                "((fn (h) (println (size h))) g) \"s\"",
                "(match (size g) (1 \"s\") (_ \"t\"))",
                "(loop (i 0) (if (< i (size g)) (recur (+ i 1)) \"s\"))",
                "(local o (->opened :file g :count 1)) (recount! o) \"s\"",
            ],
            false,
        );
    }
}
