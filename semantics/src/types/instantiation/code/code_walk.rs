use rustc_hash::{FxHashMap, FxHashSet};

use super::{CalledDefinitions, CalledTemplates, CompiledCode, RunParameters, ValuelessTypes};
use crate::core::BindingId;
use crate::types::instantiation::Implementations;
use crate::types::passing::PassedCall;
use crate::types::ty::Type;
use crate::types::typed::{
    TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
    TypedProgram,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reach {
    Compiled,
    HeldByAFunction,
    PastAPossibleEnd,
}

pub(in crate::types::instantiation) struct CodeWalk<'w, 'p> {
    valueless: ValuelessTypes<'p>,
    definitions: CalledDefinitions<'w, 'p>,
    templates: CalledTemplates<'p>,
    held: FxHashMap<BindingId, &'p TypedExpr>,
    run: FxHashSet<*const TypedLambda>,
    unfinished: FxHashSet<*const TypedExpr>,
    code: CompiledCode,
    reach: Reach,
}

impl<'w, 'p> CodeWalk<'w, 'p> {
    pub(in crate::types::instantiation) fn new(
        program: &'p TypedProgram,
        implementations: &'p Implementations<'p>,
        bodies: &'w mut dyn RunParameters<'p>,
    ) -> Self {
        Self {
            valueless: ValuelessTypes::new(program),
            definitions: CalledDefinitions::new(implementations, bodies),
            templates: CalledTemplates::new(program, implementations),
            held: FxHashMap::default(),
            run: FxHashSet::default(),
            unfinished: FxHashSet::default(),
            code: CompiledCode::default(),
            reach: Reach::Compiled,
        }
    }

    pub(in crate::types::instantiation) fn of(mut self, value: &'p TypedExpr) -> CompiledCode {
        match &value.kind {
            TypedExprKind::Fn(function) => self.enter_block(&function.body),
            _ => self.enter(value),
        }
        self.code
    }

    fn enter(&mut self, expr: &'p TypedExpr) {
        if let Some(call) = PassedCall::of(expr) {
            return self.enter_call(&call, expr);
        }
        match &expr.kind {
            TypedExprKind::Leaf(_) => self.enter_leaf(expr),
            TypedExprKind::Fn(lambda) => self.enter_held(lambda),
            TypedExprKind::Control(control) => self.enter_control(control),
            TypedExprKind::Recur(arguments) => {
                self.enter_all(arguments.iter().map(|argument| &argument.value));
                self.reach = Reach::PastAPossibleEnd;
            }
            _ => {
                self.enter_all(expr.children());
                self.record_use(expr);
            }
        }
    }

    fn enter_all(&mut self, exprs: impl IntoIterator<Item = &'p TypedExpr>) {
        for expr in exprs {
            self.enter(expr);
        }
    }

    fn enter_leaf(&mut self, leaf: &'p TypedExpr) {
        if self.templates.writes_out_a_program_template(leaf) {
            self.reach = Reach::PastAPossibleEnd;
        } else if !matches!(leaf.ty, Type::Function(..)) {
            self.record_use(leaf);
        }
    }

    fn enter_held(&mut self, lambda: &'p TypedLambda) {
        let around = self.reach;
        self.reach = Reach::HeldByAFunction;
        self.enter_block(&lambda.body);
        if self.reach != Reach::PastAPossibleEnd {
            self.reach = around;
        }
    }

    fn enter_call(&mut self, call: &PassedCall<'p>, expr: &'p TypedExpr) {
        if !matches!(call.callee.kind, TypedExprKind::Fn(_)) {
            self.enter(call.callee);
        }
        self.enter_all(call.arguments.iter().map(|argument| &argument.value));
        self.record_use(expr);
        self.run_callee(call.callee);
        for (position, argument) in call.arguments.iter().enumerate() {
            if self.runs_argument(call.callee, position) {
                self.run(&argument.value);
            }
        }
        if self.valueless.is_valueless(&expr.ty) {
            self.reach = Reach::PastAPossibleEnd;
        }
    }

    fn enter_control(&mut self, control: &'p TypedControl) {
        match control {
            TypedControl::Block(block) => self.enter_block(block),
            TypedControl::If(test, then, otherwise) => {
                self.enter(test);
                self.enter_branches([&**then, &**otherwise], Self::enter_result);
            }
            TypedControl::Match(matched) => {
                self.enter(&matched.value);
                let arms = matched.reachable_arms().map(|arm| &arm.body);
                self.enter_branches(arms, Self::enter_block);
            }
        }
    }

    fn enter_branches<B>(
        &mut self,
        branches: impl IntoIterator<Item = B>,
        enter: impl Fn(&mut Self, B),
    ) {
        let before = self.reach;
        let mut after = Reach::PastAPossibleEnd;
        for branch in branches {
            self.reach = before;
            enter(self, branch);
            if self.reach != Reach::PastAPossibleEnd {
                after = before;
            }
        }
        self.reach = after;
    }

    fn enter_block(&mut self, block: &'p TypedBlock) {
        for item in &block.items {
            match item {
                TypedBodyItem::Let(binder, value) => {
                    self.enter(value);
                    self.held.insert(binder.binding, value);
                }
                TypedBodyItem::Expr(expr) => self.enter_result(expr),
            }
        }
    }

    fn enter_result(&mut self, result: &'p TypedExpr) {
        self.enter(result);
        if self.reach == Reach::PastAPossibleEnd {
            self.unfinished.insert(result);
        }
    }

    fn run_callee(&mut self, callee: &'p TypedExpr) {
        match &callee.kind {
            TypedExprKind::Fn(lambda) => self.enter_block(&lambda.body),
            _ => self.run(callee),
        }
    }

    fn run(&mut self, function: &'p TypedExpr) {
        if self.reach == Reach::Compiled {
            self.run_in_compiled_code(function);
        }
    }

    fn run_in_compiled_code(&mut self, function: &'p TypedExpr) {
        match &function.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => self.run_local(*local),
            TypedExprKind::Leaf(_) => self.record_use(function),
            TypedExprKind::Fn(lambda) => self.run_lambda(lambda),
            TypedExprKind::Borrow(_, inner) | TypedExprKind::Deref(inner) => self.run(inner),
            TypedExprKind::Control(control) => {
                self.enter_branches(control.reachable_results(), Self::run_finished);
            }
            TypedExprKind::Call(callee, _) => self.run_lazy(callee, function),
            _ => {}
        }
    }

    fn run_finished(&mut self, result: &'p TypedExpr) {
        if !self.unfinished.contains(&std::ptr::from_ref(result)) {
            self.run(result);
        }
    }

    fn run_local(&mut self, local: BindingId) {
        if self.code.surely_runs(local) {
            return;
        }
        self.code.record_run(local);
        if let Some(held) = self.held.get(&local).copied() {
            self.run(held);
        }
    }

    fn run_lambda(&mut self, lambda: &'p TypedLambda) {
        let is_first_run = self.run.insert(lambda);
        if is_first_run {
            self.enter_block(&lambda.body);
        }
    }

    fn run_lazy(&mut self, callee: &'p TypedExpr, call: &'p TypedExpr) {
        let Some(arguments) = self.templates.run_arguments(callee) else {
            return;
        };
        let passed = PassedCall::of(call).map_or(&[][..], |call| call.arguments);
        for (position, argument) in passed.iter().enumerate() {
            if arguments.runs_with_its_result(position) {
                self.run(&argument.value);
            }
        }
    }

    fn runs_argument(&mut self, callee: &'p TypedExpr, position: usize) -> bool {
        match &callee.kind {
            TypedExprKind::Fn(lambda) => self.code.surely_runs(lambda.params[position].binding),
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => {
                let held = self.held.get(local).copied();
                held.is_some_and(|held| self.runs_argument(held, position))
            }
            _ => match self.templates.run_arguments(callee) {
                Some(arguments) => arguments.runs_at_once(position),
                None => self.definitions.surely_run(callee, position),
            },
        }
    }

    fn record_use(&mut self, used: &TypedExpr) {
        if self.reach == Reach::Compiled {
            self.code.record_use(used);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{CompiledBodies, CompiledCode};
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::instantiation::Implementations;
    use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

    struct WalkedBody;

    impl WalkedBody {
        const DEFINITIONS: &'static str = r#"
            (use kernel trait)
            (defn marked (n) (println n) (str "marked"))
            (defn drop-it (f) 1)
            (defn call-it (f) (f))
            (defn pass-on (f) (call-it f))
            (defn call-local (f) (let (g f) (g)))
            (defn call-in-a-dead-arm (f) (match 1 (n (str "end")) (_ (f))))
            (defn call-later (f) (fn () (f)))
            (defn call-after-many (f n) (if (= n 0) (f) (call-after-many f (- n 1))))
            (defn stop () (halt))
            (type stop (fn () never))
            (deftype never (rust "std::convert::Infallible"))
            (def halt (rust "std::process::exit(0)" (fn () never)))
            (def one (rust "1i64" (where (a) (fn (a) int))))
            (def limit (rust "10i64" int))
            (trait running (run-it (fn ((ref self) (fn () (own str))) (own str))))
            (impl running int (run-it (n f) (f)))
        "#;

        fn compiles_the_marked_call(body: &str) -> bool {
            let source = format!(
                "{} (defn caller (flag) {body}) (defn main () (caller true) (println 1))",
                Self::DEFINITIONS
            );
            let typed = TypedProgramFixture::new(&source);
            let program = typed.program();
            let implementations = Implementations::new(program);
            let caller = typed.definition("caller");
            let code = CompiledBodies::new(program, &implementations).of(caller);
            Self::uses_the_marked_function(program, &code, &caller.value)
        }

        fn uses_the_marked_function(
            program: &TypedProgram,
            code: &CompiledCode,
            expr: &TypedExpr,
        ) -> bool {
            let names_it = |function: &TypedExpr| {
                matches!(
                    &function.kind,
                    TypedExprKind::Leaf(TypedLeaf::Global(binding, _))
                        if program.bindings.get(*binding).name() == "marked"
                )
            };
            let is_use = match &expr.kind {
                TypedExprKind::Call(callee, _) => names_it(callee),
                _ => false,
            };
            (is_use && code.surely_uses(expr))
                || expr
                    .children()
                    .into_iter()
                    .any(|child| Self::uses_the_marked_function(program, code, child))
        }
    }

    #[test]
    fn a_function_that_is_called_is_compiled() {
        for body in [
            r#"(marked 1)"#,
            r#"((fn () (marked 1)))"#,
            r#"((fn () (marked 1) (println (one 1))))"#,
            r#"(let (f (fn () (marked 1))) (f))"#,
            r#"(let (f (fn () (marked 1)) g f) (g))"#,
            r#"((if flag (fn () (marked 1)) (fn () (str ""))))"#,
            r#"((if flag (fn () (str "")) (fn () (marked 1))))"#,
            r#"((do (println 1) (fn () (marked 1))))"#,
            r#"((match flag (true (fn () (marked 1))) (false (fn () (marked 2)))))"#,
            r#"(call-it (fn () (marked 1)))"#,
            r#"(pass-on (fn () (marked 1)))"#,
            r#"(call-local (fn () (marked 1)))"#,
            r#"(call-it (ref (fn () (marked 1))))"#,
            r#"(call-after-many (fn () (marked 1)) 2)"#,
            r#"((fn (f) (f)) (fn () (marked 1)))"#,
            r#"(let (run (fn (f) (f))) (run (fn () (marked 1))))"#,
            r#"(unwrap-or-else (some (str "")) (fn () (marked 1)))"#,
            r#"(println (count (map (iter (vec 1)) (fn (n) (marked n)))))"#,
            r#"(let (kept (map (iter (vec 1)) (fn (n) (marked n)))) (println (count kept)))"#,
        ] {
            assert!(WalkedBody::compiles_the_marked_call(body), "{body}");
        }
    }

    #[test]
    fn a_function_that_nothing_is_seen_to_call_shows_no_use() {
        for body in [
            r#"(println (drop-it (fn () (marked 1))))"#,
            r#"(let (f (fn () (marked 1))) (println 1))"#,
            r#"(let (kept (vec (fn () (marked 1)))) (println 1))"#,
            r#"(let (f (fn () (drop-it (fn () (marked 1))))) (println (f)))"#,
            r#"(let (f (fn () (let (g (fn () (marked 1))) (g)))) (println 1))"#,
            r#"(let (kept (call-later (fn () (marked 1)))) (println 1))"#,
            r#"(println (run-it 1 (fn () (marked 1))))"#,
            r#"(let (kept (map (iter (vec 1)) (fn (n) (marked n)))) (println 1))"#,
            r#"(let (kept (some (fn () (marked 1)))) (println 1))"#,
            r#"(some (call-it (try (some (fn () (marked 1))))))"#,
        ] {
            assert!(!WalkedBody::compiles_the_marked_call(body), "{body}");
        }
    }

    #[test]
    fn an_arm_that_no_value_reaches_shows_no_use() {
        for body in [
            r#"(println (match 1 (n (str "end")) (_ (marked 1))))"#,
            r#"(println (match flag (true (str "yes")) (false (str "no")) (_ (marked 1))))"#,
            r#"(let (f (fn () (marked 1))) (println (match 1 (n (str "end")) (_ (f)))))"#,
            r#"(println (call-in-a-dead-arm (fn () (marked 1))))"#,
            r#"(println ((match 1 (n (fn () (str "end"))) (_ (fn () (marked 1))))))"#,
        ] {
            assert!(!WalkedBody::compiles_the_marked_call(body), "{body}");
        }
    }

    #[test]
    fn code_past_an_arm_that_no_value_reaches_is_judged_by_the_other_arms() {
        let ends = r#"(println (match 1 (n (one 1)) (_ 2))) (println (marked 1))"#;
        assert!(!WalkedBody::compiles_the_marked_call(ends));
        let goes_on = r#"(println (match 1 (n 2) (_ (one 1)))) (println (marked 1))"#;
        assert!(WalkedBody::compiles_the_marked_call(goes_on));
    }

    #[test]
    fn a_deep_nest_of_passed_functions_is_walked_in_time() {
        const DEPTH: usize = 40;
        let nest = (0..DEPTH).fold("(marked 1)".to_string(), |inner, _| {
            format!("(call-it (fn () {inner}))")
        });
        assert!(WalkedBody::compiles_the_marked_call(&nest));
    }

    #[test]
    fn a_long_chain_of_functions_that_are_called_twice_is_walked_in_time() {
        const LENGTH: usize = 40;
        let links = (1..LENGTH).map(|link| format!("f{link} (fn () (f{0}) (f{0}))", link - 1));
        let chain = links.collect::<Vec<_>>().join(" ");
        let body = format!("(let (f0 (fn () (marked 1)) {chain}) (f{}))", LENGTH - 1);
        assert!(WalkedBody::compiles_the_marked_call(&body));
    }

    #[test]
    fn a_long_chain_of_locals_that_each_choose_the_previous_one_is_walked_in_time() {
        const LENGTH: usize = 40;
        for choice in [
            "(if flag PREVIOUS PREVIOUS)",
            "(match flag (true PREVIOUS) (false PREVIOUS))",
            "(if flag (do (println 1) PREVIOUS) (let (g PREVIOUS) g))",
        ] {
            let previous = |link| choice.replace("PREVIOUS", &format!("f{}", link - 1));
            let links = (1..LENGTH).map(|link| format!("f{link} {}", previous(link)));
            let chain = links.collect::<Vec<_>>().join(" ");
            let body = format!("(let (f0 (fn () (marked 1)) {chain}) (f{}))", LENGTH - 1);
            assert!(WalkedBody::compiles_the_marked_call(&body), "{choice}");
        }
    }

    #[test]
    fn a_local_that_first_runs_in_code_that_may_not_run_still_counts_later() {
        for body in [
            r#"(let (f (fn () (marked 1)) later (fn () (f))) (println (f)))"#,
            r#"(let (f (fn () (marked 1))) (println (if flag (do (one 1) (f)) (str ""))) (println (f)))"#,
        ] {
            assert!(WalkedBody::compiles_the_marked_call(body), "{body}");
        }
    }

    #[test]
    fn each_function_that_a_local_chooses_counts_when_another_one_may_end() {
        let chosen = r#"(if flag (fn () (str (one 1))) (fn () (marked 1)))"#;
        for run in ["(f)", "(if flag (f) (f))"] {
            let body = format!("(let (f {chosen}) (println {run}))");
            assert!(WalkedBody::compiles_the_marked_call(&body), "{body}");
        }
    }

    #[test]
    fn a_function_that_a_branch_chooses_past_a_possible_end_shows_no_use() {
        for body in [
            r#"(let (f (if flag (do (one 1) (fn () (marked 1))) (fn () (str "")))) (println (f)))"#,
            r#"(let (f (if flag (fn () (str "")) (do (one 1) (fn () (marked 1))))) (println (f)))"#,
            r#"(let (g (fn () (marked 1)) f (if flag (do (one 1) g) (fn () (str "")))) (println (f)))"#,
            r#"(let (f (if flag (let (n (one 1) g (fn () (marked 1))) g) (fn () (str "")))) (println (f)))"#,
            r#"(let (f (if flag (do (stop) (fn () (marked 1))) (fn () (str "")))) (println (f)))"#,
            r#"(let (f (match flag (true (do (one 1) (fn () (marked 1)))) (false (fn () (str ""))))) (println (f)))"#,
            r#"(println (call-it (if flag (do (one 1) (fn () (marked 1))) (fn () (str "")))))"#,
            r#"(println ((if flag (do (one 1) (fn () (marked 1))) (fn () (str "")))))"#,
            r#"(println (count (if flag (map (iter (vec (one 1))) (fn (n) (marked n))) (map (iter (vec 1)) (fn (n) (str ""))))))"#,
        ] {
            assert!(!WalkedBody::compiles_the_marked_call(body), "{body}");
        }
    }

    #[test]
    fn a_function_that_a_branch_chooses_after_code_that_goes_on_is_compiled() {
        for body in [
            r#"(let (f (if flag (do (println 1) (fn () (marked 1))) (fn () (str "")))) (println (f)))"#,
            r#"(let (f (if flag (do (one 1) (fn () (str ""))) (fn () (marked 1)))) (println (f)))"#,
            r#"(println (count (if flag (map (iter (vec 1)) (fn (n) (marked n))) (map (iter (vec 1)) (fn (n) (str ""))))))"#,
            r#"(let (g (fn () (marked 1)) f (if flag (do (one 1) g) g)) (println (f)))"#,
        ] {
            assert!(WalkedBody::compiles_the_marked_call(body), "{body}");
        }
    }

    #[test]
    fn code_past_a_possible_end_shows_no_use() {
        for body in [
            r#"(println (one 1)) (println (marked 1))"#,
            r#"(println limit) (println (marked 1))"#,
            r#"(println (one (marked 1)))"#,
            r#"(let (f one) (println (f 1)) (println (marked 1)))"#,
            r#"(let (n (stop)) (println (marked 1)))"#,
            r#"(let (n (unwrap-ok (the (result infallible int) (err 1)))) (println (marked 1)))"#,
            r#"(println (if flag (one 1) (one 2))) (println (marked 1))"#,
            r#"(let (f (fn () (one 1))) (println (marked 1)))"#,
            r#"(let (f (fn () ((fn () (one 1))))) (println (marked 1)))"#,
            r#"(println (the int (loop (n 1) (recur (+ n 1))))) (println (marked 1))"#,
        ] {
            assert!(!WalkedBody::compiles_the_marked_call(body), "{body}");
        }
    }

    #[test]
    fn code_past_a_branch_that_may_go_on_is_compiled() {
        for body in [
            r#"(println (if flag (one 1) 2)) (println (marked 1))"#,
            r#"(println (loop (n 1) (if (= n 3) n (recur (+ n 1))))) (println (marked 1))"#,
            r#"(let (f (fn () 1)) (println (marked 1)))"#,
            r#"(println (match flag (true 1) (false (one 2)))) (println (marked 1))"#,
            r#"(println (run-it 1 (fn () (str "")))) (println (marked 1))"#,
            r#"(println (len (vec (marked 1))))"#,
            r#"(println (if (= (marked 1) "") 1 2))"#,
            r#"(println (match (= (marked 1) "") (true 1) (false 2)))"#,
            r#"(println (loop (kept (str "")) (if flag kept (recur (marked 1)))))"#,
        ] {
            assert!(WalkedBody::compiles_the_marked_call(body), "{body}");
        }
    }
}
