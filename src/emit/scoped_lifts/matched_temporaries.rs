use crate::emit::lift_plan::LiftPlan;
use crate::emit::lifted_value::LiftedValue;
use crate::emit::plan::EmitPlan;
use crate::emit::temporary_search::TemporarySearch;
use crate::types::{TypedExpr, TypedExprKind, TypedMatch, TypedProgram};

pub struct MatchedTemporaries<'p, 'n> {
    program: &'p TypedProgram,
    plan: &'p EmitPlan<'p>,
    names: &'n mut dyn FnMut(&str) -> String,
}

impl<'p, 'n> MatchedTemporaries<'p, 'n> {
    pub fn new(
        program: &'p TypedProgram,
        plan: &'p EmitPlan<'p>,
        names: &'n mut dyn FnMut(&str) -> String,
    ) -> Self {
        Self {
            program,
            plan,
            names,
        }
    }

    pub fn lift<'v>(self, matched: &'v TypedMatch) -> LiftedValue<'v, TypedExpr> {
        let value = matched.value.as_ref();
        if matches!(value.kind, TypedExprKind::Leaf(_)) || !self.binds_a_borrow(matched) {
            return LiftedValue::unlifted(value);
        }
        let search = TemporarySearch::of_plain_temporaries(self.program, self.plan);
        LiftPlan::new(Vec::new(), search.bound_lifts(value).into_placements())
            .lift(value, self.names)
    }

    fn binds_a_borrow(&self, matched: &TypedMatch) -> bool {
        (matched.arms.iter())
            .flat_map(|arm| arm.pattern.binders())
            .any(|binder| self.program.type_holds_borrow(&binder.ty))
    }
}

#[cfg(test)]
mod tests {
    use super::MatchedTemporaries;
    use crate::emit::test_program::TestProgram;
    use crate::types::{TypedControl, TypedExprKind};

    struct MatchedFixture;

    impl MatchedFixture {
        const DEFINITIONS: &str = "
            (def view (rust \"std::convert::identity({0})\" (where (t) (fn ((ref t)) (ref t)))))
            (def of-length
              (rust \"{0}.iter().find(|s| s.len() == {1}.len())\"
                (where ('a) (fn ((ref 'a (vec string)) (ref str)) (option (ref 'a string))))))
            (deftype file (rust \"std::fs::File\"))
            (def open-file (rust \"std::fs::File::open({0}).unwrap()\" (fn ((ref str)) file)))
            (def shown (rust \"{0}.to_string()\" (fn (int) string)))
            (defstruct label :text (ref str))
            (type text-of (fn ((ref label)) (ref str)))
            (defn text-of (held) (:text held))";

        fn owned(form: &str) -> Vec<&'static str> {
            let source = format!(
                "{}\n(defn main ()\n (local n 1)\n (local names (vec (str \"a\")))\n (local held {form})\n (println n))",
                Self::DEFINITIONS
            );
            let program = TestProgram::new(source.leak());
            let plan = program.plan();
            let TypedExprKind::Control(TypedControl::Match(matched)) =
                &program.last_let_value("main").kind
            else {
                panic!("the form is a match");
            };
            let mut names = |base: &str| base.to_string();
            MatchedTemporaries::new(program.program(), &plan, &mut names)
                .lift(matched)
                .temporaries()
                .iter()
                .map(|temporary| {
                    temporary
                        .value()
                        .map_or("assigned in place", |owned| program.text(owned))
                })
                .collect()
        }
    }

    #[test]
    fn owns_a_text_that_a_name_borrows() {
        let form = "(match (pair (as-str (str n)) 1) ((pair text k) k))";
        assert_eq!(MatchedFixture::owned(form), ["(str n)"]);
    }

    #[test]
    fn owns_nothing_when_no_name_holds_a_borrow() {
        let form = "(match (pair (as-str (str n)) 1) ((pair _ k) k))";
        assert!(MatchedFixture::owned(form).is_empty());
    }

    #[test]
    fn owns_no_constant() {
        let form = "(match (pair (view 5) 1) ((pair five k) k))";
        assert!(MatchedFixture::owned(form).is_empty());
    }

    #[test]
    fn owns_no_value_whose_drop_may_have_an_effect() {
        let form = "(match (pair (view (open-file \"a\")) 1) ((pair opened k) k))";
        assert!(MatchedFixture::owned(form).is_empty());
    }

    #[test]
    fn owns_the_text_inside_a_value_that_holds_a_borrow() {
        let form = "(match (pair (text-of (->label :text (as-str (str n)))) 1) ((pair text k) k))";
        assert_eq!(MatchedFixture::owned(form), ["(str n)"]);
    }

    #[test]
    fn owns_no_borrow_that_another_borrow_takes() {
        let form = "(match (pair (view (ref (ref n))) 1) ((pair held k) k))";
        assert!(MatchedFixture::owned(form).is_empty());
    }

    #[test]
    fn owns_no_borrow_that_another_borrow_takes_after_code() {
        let form = "(match (pair n (view (ref (ref n)))) ((pair k held) k))";
        assert!(MatchedFixture::owned(form).is_empty());
    }

    #[test]
    fn owns_no_text_that_a_template_builds_in_a_closure() {
        let form = "(match (of-length names (as-str (str n))) (found 1))";
        assert!(MatchedFixture::owned(form).is_empty());
    }

    #[test]
    fn owns_no_text_that_a_template_of_the_program_builds() {
        let form = "(match (pair (as-str (shown n)) 1) ((pair text k) k))";
        assert!(MatchedFixture::owned(form).is_empty());
    }
}
