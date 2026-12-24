use rustc_hash::{FxHashMap, FxHashSet};

use super::call_stores::CallStores;
use super::owner_rules::OwnerRules;
use super::store_target::StoreTarget;
use crate::core::BindingId;
use crate::types::{
    PassedCall, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLambda, TypedLeaf, TypedMatch,
};

pub struct BorrowReach {
    bound: FxHashSet<BindingId>,
    in_the_value: FxHashSet<BindingId>,
    stored_outside: FxHashSet<BindingId>,
}

impl BorrowReach {
    pub fn of(rules: &OwnerRules<'_>, block: &TypedBlock) -> Self {
        let mut flows = BorrowFlows::new(rules);
        flows.block(block);
        let search = |starts: &[&TypedExpr]| ReachSearch::new(rules, &flows).reached_from(starts);
        Self {
            in_the_value: search(block.tail().as_slice()),
            stored_outside: search(&flows.stored_outside),
            bound: flows.sources.into_keys().collect(),
        }
    }

    pub fn reaches(&self, local: BindingId) -> bool {
        self.in_the_value.contains(&local) || self.is_stored_outside(local)
    }

    pub fn is_stored_outside(&self, local: BindingId) -> bool {
        self.stored_outside.contains(&local)
    }

    pub fn is_private(&self, local: BindingId) -> bool {
        self.bound.contains(&local) && !self.reaches(local)
    }
}

struct BorrowFlows<'r, 'p, 'e> {
    rules: &'r OwnerRules<'p>,
    sources: FxHashMap<BindingId, Vec<&'e TypedExpr>>,
    stored_outside: Vec<&'e TypedExpr>,
    parameters: &'e [TypedBinder],
}

impl<'r, 'p, 'e> BorrowFlows<'r, 'p, 'e> {
    fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self {
            rules,
            sources: FxHashMap::default(),
            stored_outside: Vec::new(),
            parameters: &[],
        }
    }

    fn block(&mut self, block: &'e TypedBlock) {
        for item in &block.items {
            match item {
                TypedBodyItem::Let(binder, value) => {
                    self.bind(binder, value);
                    self.expr(value);
                }
                TypedBodyItem::Expr(expr) => self.expr(expr),
            }
        }
    }

    fn bind(&mut self, binder: &TypedBinder, value: &'e TypedExpr) {
        self.sources.entry(binder.binding).or_default().push(value);
    }

    fn expr(&mut self, expr: &'e TypedExpr) {
        match &expr.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matching(matched),
            TypedExprKind::Fn(lambda) => self.body(lambda),
            TypedExprKind::Call(callee, arguments)
                if let Some(lambda) = TypedLambda::inlinable_literal(callee) =>
            {
                self.bind_parameters(&lambda.params, arguments);
                self.body(lambda);
            }
            TypedExprKind::Recur(arguments) => self.bind_parameters(self.parameters, arguments),
            _ => {
                self.stores(expr);
                (expr.children().into_iter()).for_each(|child| self.expr(child));
            }
        }
    }

    fn body(&mut self, lambda: &'e TypedLambda) {
        let outer = std::mem::replace(&mut self.parameters, &lambda.params);
        self.block(&lambda.body);
        self.parameters = outer;
    }

    fn matching(&mut self, matched: &'e TypedMatch) {
        self.expr(&matched.value);
        for arm in &matched.arms {
            for binder in arm.pattern.binders() {
                self.bind(binder, &matched.value);
            }
            self.block(&arm.body);
        }
    }

    fn bind_parameters(&mut self, parameters: &[TypedBinder], arguments: &'e [TypedArgument]) {
        for (parameter, argument) in parameters.iter().zip(arguments) {
            self.bind(parameter, &argument.value);
            self.expr(&argument.value);
        }
    }

    fn stores(&mut self, expr: &'e TypedExpr) {
        let Some(call) = PassedCall::of(expr) else {
            return;
        };
        for (position, argument) in call.arguments.iter().enumerate() {
            for target in CallStores::new(self.rules).targets_of(call, position) {
                self.store(&argument.value, target, expr);
            }
        }
    }

    fn store(&mut self, value: &'e TypedExpr, target: StoreTarget<'_>, call: &TypedExpr) {
        match target {
            StoreTarget::Local(local, _) if let Some(held) = self.sources.get_mut(&local) => {
                held.push(value);
            }
            _ if target.is_kept_after(self.rules, call) => self.stored_outside.push(value),
            _ => {}
        }
    }
}

struct ReachSearch<'f, 'r, 'p, 'e> {
    rules: &'r OwnerRules<'p>,
    flows: &'f BorrowFlows<'r, 'p, 'e>,
    reached: FxHashSet<BindingId>,
}

impl<'f, 'r, 'p, 'e> ReachSearch<'f, 'r, 'p, 'e> {
    fn new(rules: &'r OwnerRules<'p>, flows: &'f BorrowFlows<'r, 'p, 'e>) -> Self {
        Self {
            rules,
            flows,
            reached: FxHashSet::default(),
        }
    }

    fn reached_from(mut self, starts: &[&'e TypedExpr]) -> FxHashSet<BindingId> {
        starts.iter().for_each(|start| self.expr(start));
        self.reached
    }

    fn expr(&mut self, expr: &'e TypedExpr) {
        if !self.rules.held_borrows().may_hold(&expr.ty) {
            return;
        }
        match &expr.kind {
            TypedExprKind::Leaf(leaf) => self.leaf(leaf),
            TypedExprKind::Fn(_) => self.captures(expr),
            TypedExprKind::Recur(_) => {}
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
            if !self.rules.signatures().is_untied(callee, position) {
                self.expr(&argument.value);
            }
        }
    }

    fn local(&mut self, binding: BindingId) {
        if self.reached.insert(binding) {
            let sources = self.flows.sources.get(&binding).into_iter().flatten();
            sources.for_each(|source| self.expr(source));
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
            (defn tap! (kept item) (push! kept item) item)
            (def recount! (rust \"{0}.count = 2\" (fn ((mut opened)) unit)))";

        fn new(block: &str) -> Self {
            Self {
                program: TestProgram::with_inferred_modes(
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
                "(local v (vec)) (local h (tap! v g)) (println (len v) (size h)) v",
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
                "(local v (vec)) (push! v g) (println (len v)) \"s\"",
                "(local v (vec)) (println (size (tap! v g)) (len v)) \"s\"",
                "(for-each (iter (vec 1 2)) (fn (y) (println y (size g)))) \"s\"",
                "(loop (h g i 0) (if (< i 2) (recur g (+ i 1)) \"s\"))",
            ],
            false,
        );
    }
}
