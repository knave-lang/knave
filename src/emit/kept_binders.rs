use rustc_hash::FxHashSet;

use super::bound_value::BoundValue;
use super::declared_locals::DeclaredLocals;
use super::kept_binder::KeptBinder;
use super::lift_placement::LiftPlacement;
use super::plan::EmitPlan;
use super::template_call_layouts::TemplateCallLayouts;
use super::temporary_search::TemporarySearch;
use super::tree_position::TreePosition;
use crate::core::BindingId;
use crate::types::{
    Type, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedMatch,
    TypedPattern, TypedProgram,
};

pub struct KeptBinders<'p> {
    program: &'p TypedProgram,
    plan: &'p EmitPlan<'p>,
}

impl<'p> KeptBinders<'p> {
    pub fn new(program: &'p TypedProgram, plan: &'p EmitPlan<'p>) -> Self {
        Self { program, plan }
    }

    pub fn any_in(&self, value: &TypedExpr) -> bool {
        !self.of(value, &DeclaredLocals::default()).is_empty()
    }

    pub fn of(&self, value: &TypedExpr, declared: &DeclaredLocals) -> Vec<KeptBinder> {
        let outlived = &self.program.ownership.lasting_lenders.arm_binders;
        if outlived.is_empty() {
            return Vec::new();
        }
        let mut search = BinderSearch {
            program: self.program,
            plan: self.plan,
            bound_values: BoundValue::new(self.program, self.plan),
            template_call_layouts: TemplateCallLayouts::new(self.plan),
            outlived,
            declared,
            path: Vec::new(),
            found: Vec::new(),
        };
        search.visit(value);
        search.found
    }
}

struct BinderSearch<'p, 'e> {
    program: &'p TypedProgram,
    plan: &'p EmitPlan<'p>,
    bound_values: BoundValue<'p>,
    template_call_layouts: TemplateCallLayouts<'p>,
    outlived: &'p FxHashSet<BindingId>,
    declared: &'p DeclaredLocals,
    path: Vec<&'e TypedExpr>,
    found: Vec<KeptBinder>,
}

impl<'e> BinderSearch<'_, 'e> {
    fn visit(&mut self, expr: &'e TypedExpr) {
        self.path.push(expr);
        match &expr.kind {
            TypedExprKind::Fn(_) => {}
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matched(matched, &expr.ty),
            TypedExprKind::Control(TypedControl::Block(block))
                if self.bound_values.emitted_alone(expr).is_none() =>
            {
                self.block(block, &expr.ty);
            }
            _ => self.children(expr),
        }
        self.path.pop();
    }

    fn matched(&mut self, matched: &'e TypedMatch, ty: &Type) {
        self.visit(&matched.value);
        self.path.push(&matched.value);
        let bound_after = TreePosition::along(&self.path);
        for binder in matched.arms.iter().flat_map(|arm| arm.pattern.binders()) {
            if self.is_undeclared(binder.binding) {
                let kept = KeptBinder::new(binder.clone(), bound_after.clone());
                let lenders = self.lenders_of(matched);
                self.found.push(kept.borrowing_from(lenders));
            }
        }
        self.path.pop();
        for arm in &matched.arms {
            self.block(&arm.body, ty);
        }
    }

    fn lenders_of(&self, matched: &TypedMatch) -> Vec<Box<dyn LiftPlacement>> {
        if TypedPattern::is_the_sole_name(matched) {
            TemporarySearch::new(self.program, self.plan).matched_lifts(&self.path)
        } else {
            Vec::new()
        }
    }

    fn is_undeclared(&self, binding: BindingId) -> bool {
        self.outlived.contains(&binding) && !self.declared.include(binding)
    }

    fn block(&mut self, block: &'e TypedBlock, ty: &Type) {
        if !self.program.type_holds_borrow(ty) {
            return;
        }
        let lets = (block.items.iter()).filter_map(TypedBodyItem::as_let);
        for value in lets.map(|(_, value)| value).chain(block.tail()) {
            self.visit(value);
        }
    }

    fn children(&mut self, expr: &'e TypedExpr) {
        let layout = self.template_call_layouts.layout_of(expr);
        for (position, child) in expr.children().into_iter().enumerate() {
            if !layout.defers_child(position) {
                self.visit(child);
            }
        }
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
            let plan = self.program.plan();
            let program = self.program.program();
            KeptBinders::new(program, &plan)
                .of(self.program.last_let_value("main"), declared)
                .into_iter()
                .filter_map(|binder| binder.declared().local())
                .map(|binding| program.bindings.get(binding).name().to_string())
                .collect()
        }

        fn lender_count(&self) -> usize {
            let plan = self.program.plan();
            KeptBinders::new(self.program.program(), &plan)
                .of(
                    self.program.last_let_value("main"),
                    &DeclaredLocals::default(),
                )
                .iter_mut()
                .map(|binder| binder.take_lenders().len())
                .sum()
        }

        fn kept(value: &'static str) -> Vec<String> {
            Self::new(value).kept_in(&DeclaredLocals::default())
        }
    }

    #[test]
    fn a_name_of_the_whole_value_needs_each_temporary_in_the_value() {
        let value =
            "(match (vec (subs (as-str (str \"a\")) 0 1) (as-str (str \"b\"))) (y (ref (at y 0))))";
        assert_eq!(KeptFixture::new(value).lender_count(), 2);
    }

    #[test]
    fn a_name_inside_a_pattern_needs_no_temporary_in_the_value() {
        let value = "(match (pair (ref (vec 1)) (str \"a\")) ((pair _ y) (as-str y)))";
        assert_eq!(KeptFixture::new(value).lender_count(), 0);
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
        for binding in &fixture
            .program
            .program()
            .ownership
            .lasting_lenders
            .arm_binders
        {
            declared.declare(*binding);
        }
        assert!(fixture.kept_in(&declared).is_empty());
    }
}
