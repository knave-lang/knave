use rustc_hash::FxHashSet;

use super::rust_words::RustWords;
use crate::core::BindingId;
use crate::emit::lift_plan::LiftPlan;
use crate::emit::plan::{CalleeDefinition, CalleeDefinitions, EmitPlan};
use crate::types::{TypedBinder, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub struct Mentions<'a> {
    program: &'a TypedProgram,
    definitions: CalleeDefinitions<'a>,
    read_locals: FxHashSet<BindingId>,
    rust_words: RustWords<'a>,
}

impl<'a> Mentions<'a> {
    pub fn within(
        definition: &'a TypedExpr,
        program: &'a TypedProgram,
        plan: &'a EmitPlan<'a>,
    ) -> Self {
        let mut mentions = Self {
            program,
            definitions: CalleeDefinitions::new(plan),
            read_locals: FxHashSet::default(),
            rust_words: RustWords::default(),
        };
        mentions.collect(definition);
        mentions
    }

    pub fn include_the_name_or_an_owner(&self, name: &TypedBinder) -> bool {
        self.read_locals.contains(&name.binding)
            || self.rust_words.include(LiftPlan::OWNER)
            || self
                .rust_words
                .include(&RustWords::naming(name, self.program))
    }

    fn collect(&mut self, expr: &'a TypedExpr) {
        if let TypedExprKind::Leaf(TypedLeaf::Local(local)) = expr.kind {
            self.read_locals.insert(local);
        } else if let CalleeDefinition::Template { template, .. } = self.definitions.of(expr) {
            self.rust_words.read_template(template);
        } else {
            (expr.children().into_iter()).for_each(|child| self.collect(child));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Mentions;
    use crate::emit::test_program::TestProgram;
    use crate::types::{TypedBinder, TypedExpr};

    struct MentionFixture {
        program: TestProgram,
    }

    impl MentionFixture {
        const SOURCE: &str = "
            (def read-kept (rust \"kept + 1\" (fn () i64)))
            (def kept-now (rust \"kept\" i64))
            (def shown (rust \"1\" (where (t) (fn (t) i64)) (string \"kept + 1\")))
            (def lending (rust \"vec![1i64]\" (fn () (vec i64)) (lent (ref (slice i64)) \"&[kept]\")))
            (type total (fn ((ref (slice i64))) i64))
            (defn total (items) (sum items))
            (def read-owner (rust \"*owner\" (fn () i64)))
            (defn run (f) (f))
            (defn read-by-code () (local kept 1) (println kept))
            (defn read-by-an-inner-function () (local kept 1) (fn () kept))
            (defn written-inline () (local kept 1) (println (rust \"kept + 1\" i64)))
            (defn called () (local kept 1) (println (read-kept)))
            (defn nested () (local kept 1) (println (shown (read-kept))))
            (defn passed () (local kept 1) (println (run read-kept)))
            (defn read-as-a-value () (local kept 1) (println kept-now))
            (defn written-in-a-clause () (local kept 1) (println (shown \"a\")))
            (defn written-in-a-lent-clause () (local kept 1) (println (total (lending))))
            (defn written-in-an-inline-lent-clause ()
              (local kept 1)
              (println (total (rust \"vec![1i64]\" (vec i64) (lent (ref (slice i64)) \"&[kept]\")))))
            (defn owner-written () (local kept 1) (println (read-owner)))
            (defn owner-bound (owner) (local kept 1) (println owner))
            (defn unmentioned () (local kept 1) (println \"kept\"))
            (defn written-by-the-prelude () (local length 1) (println (len \"kept\")))
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TestProgram::new(Self::SOURCE),
            }
        }

        fn mentioning_among<'f>(&self, functions: &[&'f str]) -> Vec<&'f str> {
            (functions.iter().copied())
                .filter(|function| self.mentions_its_local(function))
                .collect()
        }

        fn mentions_its_local(&self, function: &str) -> bool {
            let plan = self.program.plan();
            let definition = self.program.definition_value(function);
            Mentions::within(definition, self.program.program(), &plan)
                .include_the_name_or_an_owner(Self::local_of(definition))
        }

        fn local_of(definition: &TypedExpr) -> &TypedBinder {
            (definition.binders().into_iter().last()).expect("the function binds a local")
        }
    }

    #[test]
    fn code_that_reads_a_local_mentions_it() {
        let functions = ["read-by-code", "read-by-an-inner-function"];
        assert_eq!(
            MentionFixture::new().mentioning_among(&functions),
            functions
        );
    }

    #[test]
    fn a_template_of_the_program_that_writes_a_local_mentions_it() {
        let functions = [
            "written-inline",
            "called",
            "nested",
            "passed",
            "read-as-a-value",
            "written-in-a-clause",
            "written-in-a-lent-clause",
            "written-in-an-inline-lent-clause",
        ];
        assert_eq!(
            MentionFixture::new().mentioning_among(&functions),
            functions
        );
    }

    #[test]
    fn only_rust_text_mentions_an_owner() {
        let mentioning = MentionFixture::new().mentioning_among(&["owner-written", "owner-bound"]);
        assert_eq!(mentioning, ["owner-written"]);
    }

    #[test]
    fn a_text_and_a_template_of_the_prelude_mention_no_local() {
        let functions = ["unmentioned", "written-by-the-prelude"];
        let mentioning = MentionFixture::new().mentioning_among(&functions);
        assert_eq!(mentioning, Vec::<&str>::new());
    }
}
