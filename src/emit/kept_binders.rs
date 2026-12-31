use rustc_hash::FxHashMap;

use super::declared_locals::DeclaredLocals;
use super::kept_binder::KeptBinder;
use super::tree_position::TreePosition;
use crate::core::BindingId;
use crate::types::owners::{EmittedBlock, NameHome};
use crate::types::{
    TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedMatch, TypedProgram,
};

pub struct KeptBinders<'p> {
    program: &'p TypedProgram,
}

impl<'p> KeptBinders<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn any_in(&self, value: &TypedExpr) -> bool {
        !self.of(value, &DeclaredLocals::default()).is_empty()
    }

    pub fn of(&self, value: &TypedExpr, declared: &DeclaredLocals) -> Vec<KeptBinder> {
        let kept_arm_binders = &self.program.ownership.lasting_lenders.arm_binders;
        if kept_arm_binders.is_empty() {
            return Vec::new();
        }
        let mut search = BinderSearch {
            homes: kept_arm_binders,
            blocks: 0,
            declared,
            path: Vec::new(),
            found: Vec::new(),
        };
        search.visit(value);
        search.found
    }
}

struct BinderSearch<'p, 'e> {
    homes: &'p FxHashMap<BindingId, NameHome>,
    blocks: usize,
    declared: &'p DeclaredLocals,
    path: Vec<&'e TypedExpr>,
    found: Vec<KeptBinder>,
}

impl<'e> BinderSearch<'_, 'e> {
    fn visit(&mut self, expr: &'e TypedExpr) {
        self.path.push(expr);
        match &expr.kind {
            TypedExprKind::Fn(_) => {}
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matched(matched),
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            _ => {
                for child in expr.children() {
                    self.visit(child);
                }
            }
        }
        self.path.pop();
    }

    fn matched(&mut self, matched: &'e TypedMatch) {
        self.visit(&matched.value);
        self.path.push(&matched.value);
        let bound_after = TreePosition::along(&self.path);
        for binder in matched.arms.iter().flat_map(|arm| arm.pattern.binders()) {
            if self.is_declared_here(binder.binding) {
                self.found
                    .push(KeptBinder::new(binder.clone(), bound_after.clone()));
            }
        }
        self.path.pop();
        for arm in &matched.arms {
            self.block(&arm.body);
        }
    }

    fn is_declared_here(&self, binding: BindingId) -> bool {
        (self.homes.get(&binding)).is_some_and(|home| home.blocks_out == self.blocks)
            && !self.declared.include(binding)
    }

    fn block(&mut self, block: &'e TypedBlock) {
        let blocks = EmittedBlock::of(block).depth();
        self.blocks += blocks;
        for item in &block.items {
            match item {
                TypedBodyItem::Let(_, value) | TypedBodyItem::Expr(value) => self.visit(value),
            }
        }
        self.blocks -= blocks;
    }
}

#[cfg(test)]
mod tests {
    use super::KeptBinders;
    use crate::emit::declared_locals::DeclaredLocals;
    use crate::emit::test_program::TestProgram;

    struct KeptFixture {
        program: TestProgram,
    }

    impl KeptFixture {
        const REPEATED_SUM: &str = "(def repeated-sum (rust \"{{ let mut sum = 0; for _ in 0..2 {{ sum += {0}; }} sum }}\" (fn (int) int)))";

        fn new(value: &'static str) -> Self {
            let source = format!(
                "{}\n(defn main ()\n (local shown {value})\n (println shown))",
                Self::REPEATED_SUM
            );
            Self {
                program: TestProgram::checked(source.leak()),
            }
        }

        fn kept_in(&self, declared: &DeclaredLocals) -> Vec<String> {
            let program = self.program.program();
            KeptBinders::new(program)
                .of(self.program.last_let_value("main"), declared)
                .into_iter()
                .filter_map(|binder| binder.declared().local())
                .map(|binding| program.bindings.get(binding).name().to_string())
                .collect()
        }

        fn kept(value: &'static str) -> Vec<String> {
            Self::new(value).kept_in(&DeclaredLocals::default())
        }
    }

    #[test]
    fn keeps_a_matched_value_that_its_arm_lends_out() {
        assert_eq!(
            KeptFixture::kept("(match (str \"a\") (y (as-str y)))"),
            ["y"]
        );
    }

    #[test]
    fn keeps_only_the_part_that_an_arm_lends_out() {
        let value = "(match (pair (str \"a\") (str \"b\")) ((pair a b) (println a) (as-str b)))";
        assert_eq!(KeptFixture::kept(value), ["b"]);
    }

    #[test]
    fn keeps_no_value_whose_borrow_ends_in_its_arm() {
        assert!(KeptFixture::kept("(match (str \"a\") (y (len (as-str y))))").is_empty());
    }

    #[test]
    fn keeps_no_reference_that_an_arm_passes_through() {
        let value = "(match (subs \"ab\" 0 1) (y (subs y 0 1)))";
        assert!(KeptFixture::kept(value).is_empty());
    }

    #[test]
    fn keeps_no_value_whose_arm_passes_on_a_reference_it_holds() {
        let value = "(match (pair \"a\" (str \"b\")) ((pair a _) (subs a 0 1)))";
        assert!(KeptFixture::kept(value).is_empty());
    }

    #[test]
    fn keeps_a_reference_that_an_arm_borrows() {
        assert_eq!(KeptFixture::kept("(match \"a\" (y (ref y)))"), ["y"]);
    }

    #[test]
    fn keeps_the_binder_of_a_match_inside_an_argument() {
        let value = "(+ 1 (len (match (str \"a\") (y (as-str y)))))";
        assert_eq!(KeptFixture::kept(value), ["y"]);
    }

    #[test]
    fn keeps_the_scrutinee_binder_before_the_arm_binder() {
        let value = "(match (str (match (str \"a\") (y (as-str y)))) (z (as-str z)))";
        assert_eq!(KeptFixture::kept(value), ["y", "z"]);
    }

    #[test]
    fn leaves_a_binder_to_the_statement_of_a_block_that_holds_no_borrow() {
        let value = "(do (println 1) (len (match (str \"a\") (y (as-str y)))))";
        assert!(KeptFixture::kept(value).is_empty());
    }

    #[test]
    fn leaves_a_binder_to_the_closure_that_holds_it() {
        let value = "((fn (n) (len (match (str n) (y (as-str y))))) 1)";
        assert!(KeptFixture::kept(value).is_empty());
    }

    #[test]
    fn leaves_a_binder_to_the_loop_of_a_template_that_holds_it() {
        let value = "(repeated-sum (len (match (str \"a\") (y (as-str y)))))";
        assert!(KeptFixture::kept(value).is_empty());
    }

    #[test]
    fn keeps_no_binder_that_is_already_declared() {
        let fixture = KeptFixture::new("(match (str \"a\") (y (as-str y)))");
        let mut declared = DeclaredLocals::default();
        for binding in fixture
            .program
            .program()
            .ownership
            .lasting_lenders
            .arm_binders
            .keys()
        {
            declared.declare(*binding);
        }
        assert!(fixture.kept_in(&declared).is_empty());
    }
}
