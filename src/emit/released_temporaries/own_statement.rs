use super::hoisted_arguments::HoistedArguments;
use crate::emit::owner_rules::OwnerRules;
use crate::emit::path_step::PathStep;
use crate::emit::template_call_layouts::TemplateCallLayouts;
use crate::emit::written_type_call::WrittenTypeCall;
use crate::types::{TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedPattern};

#[derive(Clone, Copy)]
pub struct OwnStatement<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> OwnStatement<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn holds_one_of(self, path: &[&TypedExpr]) -> bool {
        (path.windows(2)).any(|step| self.holds(step[0], step[1]))
    }

    pub fn holds(self, form: &TypedExpr, item: &TypedExpr) -> bool {
        match &form.kind {
            TypedExprKind::Control(TypedControl::Match(matched))
                if std::ptr::eq(&*matched.value, item) =>
            {
                TypedPattern::sole_sure_arm(matched, self.rules.program()).is_some()
            }
            TypedExprKind::Control(_) => {
                PathStep::first_of(&[form, item]).block().is_some()
                    && !WrittenTypeCall::of_rules(self.rules).emits_alone(form)
            }
            _ => self.holds_argument(form, item),
        }
    }

    pub fn holds_argument(self, call: &TypedExpr, value: &TypedExpr) -> bool {
        let step = PathStep::first_of(&[call, value]);
        step.passed_argument().is_some_and(|(passed, position)| {
            TypedLambda::inlinable_literal(passed.callee).is_some()
                || self.template_binds_arguments(call)
                || HoistedArguments::of(self.rules, passed).contain(position)
        })
    }

    fn template_binds_arguments(self, call: &TypedExpr) -> bool {
        TemplateCallLayouts::new(self.rules.plan())
            .layout_of(call)
            .binds_arguments()
    }
}

#[cfg(test)]
mod tests {
    use super::OwnStatement;
    use crate::emit::owner_rules::OwnerRules;
    use crate::emit::test_program::TestProgram;

    struct StatementFixture;

    impl StatementFixture {
        const SOURCE: &'static str = "
            (type make (fn () int))
            (defn make () 1)
            (defn plain (a b) b)
            (defn note! (log a text) (push! log text) (println a) text)
            (def bound (rust \"{0} + {0}\" (fn (int) int)))
            (defn call-argument () (local x (plain (make) 2)) x)
            (defn hoisted-argument ()
              (local logs (vec))
              (local x (note! logs (make) (note! logs 2 3)))
              (+ x (len logs)))
            (defn bound-argument () (local x (bound (make))) x)
            (defn closure-argument () (local x ((fn (a) a) (make))) x)
            (defn block-item () (local x (do (println 1) (make))) x)
            (defn typed-block () (local x (the int (make))) x)
            (defn only-arm () (local x (match (make) (n (+ n 1)))) x)
            (defn first-arm () (local x (match (make) (1 2) (_ 3))) x)
            (defn tested () (local x (if (= (make) 1) 2 3)) x)
            (defn branch (flag) (local x (if flag (make) 3)) x)
            (defn main ()
              (println (call-argument) (hoisted-argument) (bound-argument) (closure-argument)
                (block-item) (typed-block) (only-arm) (first-arm) (tested) (branch true)))";

        fn holds(function: &str) -> bool {
            let program = TestProgram::with_inferred_modes(Self::SOURCE);
            let plan = program.plan();
            let rules = OwnerRules::new(program.program(), &plan, program.definition(function));
            let path = program.path_to(program.last_let_value(function), "(make)");
            OwnStatement::new(&rules).holds_one_of(&path)
        }
    }

    #[test]
    fn an_argument_that_the_emitter_binds_is_a_statement() {
        assert!(StatementFixture::holds("hoisted-argument"));
        assert!(StatementFixture::holds("bound-argument"));
        assert!(StatementFixture::holds("closure-argument"));
    }

    #[test]
    fn an_argument_in_place_is_no_statement() {
        assert!(!StatementFixture::holds("call-argument"));
    }

    #[test]
    fn an_item_of_a_block_is_a_statement() {
        assert!(StatementFixture::holds("block-item"));
    }

    #[test]
    fn a_block_that_only_writes_a_type_is_no_statement() {
        assert!(!StatementFixture::holds("typed-block"));
    }

    #[test]
    fn only_a_match_of_one_sure_arm_binds_its_value() {
        assert!(StatementFixture::holds("only-arm"));
        assert!(!StatementFixture::holds("first-arm"));
    }

    #[test]
    fn a_test_and_a_branch_are_no_statements() {
        assert!(!StatementFixture::holds("tested"));
        assert!(!StatementFixture::holds("branch"));
    }
}
