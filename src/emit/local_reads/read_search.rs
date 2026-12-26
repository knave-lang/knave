use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::call_runs::{ArgumentVisit, CallRuns};
use super::held_past_call::{HeldPastCall, PassedArgument};
use crate::core::BindingId;
use crate::emit::held_locals::HeldReads;
use crate::types::owners::MentionedLocals;
use crate::types::{
    PassedCall, TypedArgument, TypedBinder, TypedBlock, TypedControl, TypedExpr, TypedExprKind,
    TypedLambda, TypedLeaf, WholeWrite,
};

#[derive(Clone, Copy)]
pub enum HeldFrom<'e> {
    Binding,
    After(&'e TypedExpr),
}

impl HeldFrom<'_> {
    pub fn code(self) -> Option<*const TypedExpr> {
        match self {
            Self::Binding => None,
            Self::After(code) => Some(code),
        }
    }
}

pub struct ReadSearch<'e, 'p> {
    calls: CallRuns<'p>,
    local: BindingId,
    from: HeldFrom<'e>,
    parameters: &'e [TypedBinder],
    closure_depth: usize,
    bound_at_depth: usize,
    is_held: bool,
    reads: FxHashSet<*const TypedExpr>,
    progress: Progress,
}

#[derive(Default)]
struct Progress {
    has_started: bool,
    recurs_while_held: bool,
    leaves_while_held: bool,
}

impl<'e, 'p> ReadSearch<'e, 'p> {
    pub fn new(calls: CallRuns<'p>, local: BindingId, from: HeldFrom<'e>) -> Self {
        Self {
            calls,
            local,
            from,
            parameters: &[],
            closure_depth: 0,
            bound_at_depth: 0,
            is_held: false,
            reads: FxHashSet::default(),
            progress: Progress::default(),
        }
    }

    pub fn within(mut self, definition: &'e TypedExpr) -> HeldReads {
        match &definition.kind {
            TypedExprKind::Fn(lambda) => self.body(lambda),
            _ => self.expr(definition),
        }
        if self.progress.has_started {
            HeldReads::At(Rc::new(self.reads))
        } else {
            HeldReads::Everywhere
        }
    }

    fn expr(&mut self, expr: &'e TypedExpr) {
        self.parts(expr);
        if self.from.code() == Some(std::ptr::from_ref(expr)) {
            self.start();
        }
    }

    fn parts(&mut self, expr: &'e TypedExpr) {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => self.mention(*local, expr),
            TypedExprKind::Fn(lambda) => self.closure(expr, |search| search.body(lambda)),
            TypedExprKind::Control(control) => self.control(control),
            TypedExprKind::Recur(arguments) => self.recurrence(arguments),
            _ => match PassedCall::of(expr) {
                Some(call) => self.call(expr, call),
                None => (expr.children().into_iter()).for_each(|child| self.expr(child)),
            },
        }
    }

    fn start(&mut self) {
        self.is_held = true;
        self.progress.has_started = true;
    }

    fn mention(&mut self, local: BindingId, mention: &'e TypedExpr) {
        if self.is_held && local == self.local {
            self.reads.insert(std::ptr::from_ref(mention));
        }
    }

    fn closure(&mut self, code: &'e TypedExpr, visit: impl FnOnce(&mut Self)) {
        let is_held_before = self.is_held;
        let leaves_outside = std::mem::take(&mut self.progress.leaves_while_held);
        self.closure_depth += 1;
        visit(self);
        self.closure_depth -= 1;
        self.is_held |= std::mem::replace(&mut self.progress.leaves_while_held, leaves_outside);
        let is_captured = self.bound_at_depth <= self.closure_depth;
        self.is_held = is_held_before || self.is_held && is_captured;
        if self.is_held {
            self.read_each_mention(code);
        }
    }

    fn read_each_mention(&mut self, code: &'e TypedExpr) {
        for (local, mention) in MentionedLocals::of(code) {
            self.mention(local, mention);
        }
    }

    fn body(&mut self, lambda: &'e TypedLambda) {
        let outer = std::mem::replace(&mut self.parameters, &lambda.params);
        let recurs_outside = std::mem::take(&mut self.progress.recurs_while_held);
        self.bind(&lambda.params);
        let is_held_before = self.is_held;
        self.block(&lambda.body);
        if self.progress.recurs_while_held && !is_held_before {
            self.is_held = true;
            self.block(&lambda.body);
        }
        self.progress.recurs_while_held = recurs_outside;
        self.parameters = outer;
    }

    fn bind(&mut self, binders: impl IntoIterator<Item = &'e TypedBinder>) {
        if (binders.into_iter()).any(|binder| binder.binding == self.local) {
            self.bound_at_depth = self.closure_depth;
            match self.from {
                HeldFrom::Binding => self.start(),
                HeldFrom::After(_) => self.is_held = false,
            }
        }
    }

    fn block(&mut self, block: &'e TypedBlock) {
        for item in &block.items {
            self.expr(item.expr());
            self.bind(item.as_let().map(|(binder, _)| binder));
        }
    }

    fn control(&mut self, control: &'e TypedControl) {
        match control {
            TypedControl::Block(block) => self.block(block),
            TypedControl::If(test, then, otherwise) => {
                self.expr(test);
                self.branches([then, otherwise], |search, branch| search.expr(branch));
            }
            TypedControl::Match(matched) => {
                self.expr(&matched.value);
                self.branches(&matched.arms, |search, arm| {
                    search.bind(arm.pattern.binders());
                    search.block(&arm.body);
                });
            }
        }
    }

    fn branches<Branch>(
        &mut self,
        branches: impl IntoIterator<Item = Branch>,
        visit: impl Fn(&mut Self, Branch),
    ) {
        let is_held_before = self.is_held;
        let mut is_held_after = false;
        for branch in branches {
            self.is_held = is_held_before;
            visit(self, branch);
            is_held_after |= self.is_held;
        }
        self.is_held = is_held_after;
    }

    fn recurrence(&mut self, arguments: &'e [TypedArgument]) {
        let own = (self.parameters.iter()).position(|parameter| parameter.binding == self.local);
        let passed_on = own.filter(|position| arguments[*position].passes_local(self.local));
        for (position, argument) in arguments.iter().enumerate() {
            if passed_on != Some(position) {
                self.expr(&argument.value);
            }
        }
        let is_rebound = own.is_some() && passed_on.is_none();
        self.progress.recurs_while_held |= self.is_held && !is_rebound;
        self.is_held = false;
    }

    fn call(&mut self, expr: &'e TypedExpr, call: PassedCall<'e>) {
        if let Some(lambda) = TypedLambda::inlinable_literal(call.callee) {
            self.arguments_in_order(call.arguments);
            self.body(lambda);
        } else if let Some(value) = self.replacement(expr) {
            self.expr(value);
            self.is_held = false;
        } else {
            self.expr(call.callee);
            self.passed_arguments(expr, call);
        }
    }

    fn arguments_in_order(&mut self, arguments: &'e [TypedArgument]) {
        (arguments.iter()).for_each(|argument| self.expr(&argument.value));
    }

    fn replacement(&self, expr: &'e TypedExpr) -> Option<&'e TypedExpr> {
        let TypedExprKind::Assign(assignment) = &expr.kind else {
            return None;
        };
        let replaced = WholeWrite::of(assignment)?.local()?;
        (replaced == self.local).then(|| &assignment.value().value)
    }

    fn passed_arguments(&mut self, expr: &TypedExpr, call: PassedCall<'e>) {
        let runs = self.calls.of_arguments(expr, call);
        let mut held = if self.is_held {
            HeldPastCall::of_a_held_value()
        } else {
            HeldPastCall::default()
        };
        for (argument, run) in call.arguments.iter().zip(runs) {
            let has_started_before = std::mem::take(&mut self.progress.has_started);
            self.argument(&argument.value, run.visit);
            held.pass(PassedArgument {
                run,
                is_held: self.is_held,
                starts_the_hold: self.progress.has_started,
            });
            self.progress.has_started |= has_started_before;
            self.is_held = held.is_held_by_the_next_argument();
        }
        self.is_held = held.is_held_at_the_end();
        if self.calls.always_leave(call) {
            self.leave();
        }
    }

    fn argument(&mut self, value: &'e TypedExpr, visit: ArgumentVisit) {
        match visit {
            ArgumentVisit::Once => self.expr(value),
            ArgumentVisit::Repeated => {
                self.expr(value);
                self.expr(value);
            }
            ArgumentVisit::Deferred => self.closure(value, |search| search.expr(value)),
        }
    }

    fn leave(&mut self) {
        self.progress.leaves_while_held |= self.is_held;
        self.is_held = false;
    }
}

#[cfg(test)]
mod tests {
    use super::{HeldFrom, ReadSearch};
    use crate::core::BindingId;
    use crate::emit::called_templates::CalledTemplates;
    use crate::emit::held_locals::HeldReads;
    use crate::emit::local_reads::call_runs::CallRuns;
    use crate::emit::template_call_layouts::TemplateCallLayouts;
    use crate::emit::test_program::TestProgram;
    use crate::types::TypedExpr;

    struct SearchFixture {
        program: TestProgram,
    }

    impl SearchFixture {
        const STORE: &str = "(push! w 9)";
        const DECLARATIONS: &str = "
            (type run-it (where (b) (fn ((fn () b)) b)))
            (defn run-it (f) (f))
            (defn first-of (a b) (println b) a)
            (def counted (let (w (vec 1)) (println (len w)) (set! w (vec 2)) (len w)))
            (def both (rust \"{0} && {1}\" (fn (bool bool) bool)))
            (def stop (rust \"panic!()\" (fn () unit)))
            (def leave (rust \"return\" (fn () unit)))
            (def summed (rust \"{{ let first = {0}; first | {1} }}\" (fn (int int) int)))
            (def debugged (rust \"debug_assert!({0})\" (fn (bool) unit)))
            (def repeated (rust \"loop {{ if {0} > 1 {{ break 1; }} }}\" (fn (int) int)))
            (def added-each-time
              (rust \"{{ let mut sum = 0; for _ in 0..{0} {{ sum += {1}; }} sum }}\"
                (fn (int int) int)))
            (def added-in-each-branch
              (rust \"if {0} {{ {1} }} else {{ {1} }}\" (fn (bool int) int)))
            (def twice (rust \"({0}, {1}, {1}).0\" (fn (int int) int)))";

        fn new(body: &str) -> Self {
            let source = format!(
                "{}
                 (defn build (yes n) {body} 1)
                 (defn main () (println (build true 1)))",
                Self::DECLARATIONS
            );
            Self {
                program: TestProgram::with_inferred_modes(source.leak()),
            }
        }

        fn bound(body: &str) -> Option<usize> {
            let fixture = Self::new(&format!("(let (w (vec 1)) {body})"));
            fixture.count(HeldFrom::Binding)
        }

        fn stored(body: &str) -> Option<usize> {
            Self::new(&format!("(let (w (vec 1)) {body})")).count_after_the_store()
        }

        fn count_after_the_store(&self) -> Option<usize> {
            let path = (self.program).path_to(self.program.definition("build"), Self::STORE);
            self.count(HeldFrom::After(path.last().expect("the body stores")))
        }

        fn count(&self, from: HeldFrom<'_>) -> Option<usize> {
            self.count_within("build", from)
        }

        fn count_within(&self, definition: &str, from: HeldFrom<'_>) -> Option<usize> {
            let definition = self.program.definition(definition);
            let local = self.watched(definition).expect("the body binds w");
            let plan = self.program.plan();
            let layouts = TemplateCallLayouts::new(&plan);
            let templates = CalledTemplates::new(self.program.program(), &plan);
            match ReadSearch::new(CallRuns::new(layouts, templates), local, from).within(definition)
            {
                HeldReads::Everywhere => None,
                HeldReads::At(mentions) => Some(mentions.len()),
            }
        }

        fn watched(&self, expr: &TypedExpr) -> Option<BindingId> {
            let bindings = &self.program.program().bindings;
            (expr.binders().into_iter())
                .map(|binder| binder.binding)
                .find(|binding| bindings.get(*binding).name() == "w")
                .or_else(|| (expr.children().into_iter()).find_map(|child| self.watched(child)))
        }

        fn assert_bound(bodies: &[(&str, usize)]) {
            for (body, reads) in bodies {
                assert_eq!(Self::bound(body), Some(*reads), "{body}");
            }
        }
    }

    #[test]
    fn a_read_after_a_replacement_is_not_reached() {
        SearchFixture::assert_bound(&[
            ("(println (len w))", 1),
            ("(set! w (vec 2)) (println (len w))", 0),
            ("(println (len w)) (set! w (vec 2)) (println (len w))", 1),
            ("(set! w (vec (len w)))", 1),
            ("((fn (i) (set! w (vec i))) (len w)) (println (len w))", 1),
        ]);
    }

    #[test]
    fn a_replacement_counts_only_when_every_branch_makes_it() {
        SearchFixture::assert_bound(&[
            (
                "(if yes (set! w (vec 2)) (set! w (vec 3))) (println (len w))",
                0,
            ),
            ("(if yes (set! w (vec 2)) (do)) (println (len w))", 1),
            ("(if yes (do) (set! w (vec 2))) (println (len w))", 1),
            (
                "(match n (1 (set! w (vec 2))) (_ (set! w (vec 3)))) (println (len w))",
                0,
            ),
            (
                "(match n (1 (set! w (vec 2))) (_ (do))) (println (len w))",
                1,
            ),
        ]);
    }

    #[test]
    fn a_loop_may_read_the_name_before_it_replaces_it() {
        SearchFixture::assert_bound(&[
            (
                "(loop (i 0) (println (len w)) (set! w (vec 2)) (if (< i 2) (recur (+ i 1)) (do)))",
                1,
            ),
            (
                "(loop (i 0) (set! w (vec 2)) (println (len w)) (if (< i 2) (recur (+ i 1)) (do)))",
                0,
            ),
            (
                "(loop (i 0) (if (< i 2) (do (set! w (vec 2)) (recur (+ i 1))) (println (len w))))",
                1,
            ),
        ]);
    }

    #[test]
    fn a_later_round_reads_what_an_earlier_round_stored() {
        let body = "(loop (i 0)
                      (println (len w))
                      (push! w 9)
                      (if (< i 2) (recur (+ i 1)) (do)))";
        assert_eq!(SearchFixture::stored(body), Some(2));
    }

    #[test]
    fn a_closure_counts_each_mention_of_a_name_that_it_may_see() {
        SearchFixture::assert_bound(&[
            (
                "(run-it (fn () (set! w (vec 2)) (len w))) (set! w (vec 3))",
                2,
            ),
            ("(set! w (vec 2)) (println (run-it (fn () (len w))))", 0),
        ]);
    }

    #[test]
    fn a_loop_that_rebinds_the_name_ends_its_value() {
        let passed_on = "(loop (w (vec 1) i 0) (if (< i 2) (recur w (+ i 1)) (println (len w))))";
        let rebound = "(loop (w (vec 1) i 0) (if (< i 2) (recur (vec 2) (+ i 1)) (do)))";
        for (body, reads) in [(passed_on, 1), (rebound, 0)] {
            let fixture = SearchFixture::new(body);
            assert_eq!(fixture.count(HeldFrom::Binding), Some(reads), "{body}");
        }
    }

    #[test]
    fn a_round_that_rebinds_the_name_reads_nothing_stored_before() {
        let fixture = SearchFixture::new(
            "(loop (w (vec 1) i 0)
               (println (len w))
               (push! w 9)
               (if (< i 2) (recur (vec 2) (+ i 1)) (do)))",
        );
        assert_eq!(fixture.count_after_the_store(), Some(0));
    }

    #[test]
    fn a_name_bound_in_a_closure_is_gone_after_the_closure() {
        let fixture = SearchFixture::new(
            "(println (run-it (fn ()
               (let (w (vec 1))
                 (if yes (do (set! w (vec 2)) (println (len w))) (println n))
                 1))))",
        );
        assert_eq!(fixture.count(HeldFrom::Binding), Some(0));
    }

    #[test]
    fn a_definition_that_is_no_function_is_searched_too() {
        let fixture = SearchFixture::new("");
        assert_eq!(fixture.count_within("counted", HeldFrom::Binding), Some(1));
    }

    #[test]
    fn an_argument_that_a_template_may_skip_replaces_nothing() {
        SearchFixture::assert_bound(&[
            (
                "(println (both yes (do (set! w (vec 2)) true))) (println (len w))",
                1,
            ),
            (
                "(println (first-of 1 (do (set! w (vec 2)) 2))) (println (len w))",
                0,
            ),
        ]);
    }

    #[test]
    fn an_argument_that_a_template_always_evaluates_replaces_the_name() {
        SearchFixture::assert_bound(&[
            (
                "(println (summed 1 (do (set! w (vec 2)) 2))) (println (len w))",
                0,
            ),
            (
                "(println (added-in-each-branch yes (do (set! w (vec 2)) 2))) (println (len w))",
                0,
            ),
            (
                "(println (repeated (do (set! w (vec 2)) 2))) (println (len w))",
                0,
            ),
            ("(debugged (do (set! w (vec 2)) true)) (println (len w))", 1),
        ]);
    }

    #[test]
    fn an_argument_that_a_template_may_repeat_reads_what_it_stored() {
        let body = "(println (added-each-time 2 (do (println (len w)) (push! w 9) 2)))";
        assert_eq!(SearchFixture::stored(body), Some(2));
    }

    #[test]
    fn an_argument_that_a_template_repeats_reads_what_it_stored() {
        let body = "(println (repeated (do (println (len w)) (push! w 9) 2)))";
        assert_eq!(SearchFixture::stored(body), Some(2));
    }

    #[test]
    fn a_branch_that_leaves_holds_nothing_after_it() {
        for leaving in ["(stop)", "(leave)", "(do (println n) (stop))"] {
            let replaced = format!("(if yes (set! w (vec 2)) {leaving}) (println (len w))");
            assert_eq!(SearchFixture::bound(&replaced), Some(0), "{leaving}");
        }
    }

    #[test]
    fn a_closure_that_leaves_after_a_store_keeps_the_stored_value() {
        for (rest, reads) in [("(leave)", 2), ("(set! w (vec 2))", 0)] {
            let body = format!("(run-it (fn () (push! w 9) {rest})) (set! n 2) (println (len w))");
            assert_eq!(SearchFixture::stored(&body), Some(reads), "{rest}");
        }
    }

    #[test]
    fn a_store_reaches_only_the_reads_after_it() {
        for (body, reads) in [
            ("(println (len w)) (push! w 9) (println (len w))", 1),
            ("(push! w 9) (set! w (vec 2)) (println (len w))", 0),
        ] {
            assert_eq!(SearchFixture::stored(body), Some(reads), "{body}");
        }
    }

    #[test]
    fn a_name_bound_after_the_code_holds_none_of_its_value() {
        let body = "(println n) (let (w (vec 1)) (println (len w)))";
        let fixture = SearchFixture::new(body);
        let definition = fixture.program.definition("build");
        let code = fixture.program.path_to(definition, "(println n)");
        let from = HeldFrom::After(code.last().expect("the body prints"));
        assert_eq!(fixture.count(from), Some(0));
    }

    #[test]
    fn code_outside_the_definition_leaves_every_read() {
        let fixture = SearchFixture::new("(let (w (vec 1)) (set! w (vec 2)) (println (len w)))");
        let elsewhere = fixture.program.definition("main");
        assert_eq!(fixture.count(HeldFrom::After(elsewhere)), None);
    }
}
