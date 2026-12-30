use rustc_hash::FxHashSet;

use super::rust_words::RustWords;
use crate::core::{BindingId, RustTemplate};
use crate::emit::lift_plan::LiftPlan;
use crate::emit::plan::{CalleeDefinition, CalleeDefinitions, EmitPlan};
use crate::types::{TypedBinder, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub struct Mentions<'a> {
    program: &'a TypedProgram,
    definitions: CalleeDefinitions<'a>,
    local_words: FxHashSet<String>,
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
            local_words: FxHashSet::default(),
            read_locals: FxHashSet::default(),
            rust_words: RustWords::default(),
        };
        mentions.collect(definition);
        mentions
    }

    pub fn include(&self, local: &TypedBinder) -> bool {
        self.read_locals.contains(&local.binding) || self.rust_words.include(&self.rust_word(local))
    }

    pub fn include_an_owner(&self) -> bool {
        self.rust_words.include(LiftPlan::OWNER)
    }

    pub fn bind_a_name_in(&self, template: &RustTemplate) -> bool {
        let mut words = RustWords::default();
        words.read_template(template);
        words.include_any_of(&self.local_words)
    }

    fn rust_word(&self, local: &TypedBinder) -> String {
        RustWords::naming(self.program.bindings.get(local.binding).name())
    }

    fn collect(&mut self, expr: &'a TypedExpr) {
        for local in expr.binders() {
            self.local_words.insert(self.rust_word(local));
        }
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
    use crate::types::{TypedBinder, TypedExpr, TypedExprKind, TypedLeaf};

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
            (defn owner-bound () (local owner 1) (println owner))
            (defn unmentioned () (local kept 1) (println \"kept\"))
            (defn written-by-the-prelude () (local length 1) (println (len \"kept\")))
            (def stash (rust \"kept.push({0})\" (fn (int) unit)))
            (def lent-stash (rust \"vec![{0}]\" (fn (int) (vec int)) (lent (ref (slice int)) \"&[{0}, kept + 1]\")))
            (def escaped-stash (rust \"println!(\\\"{{\\\\x6bept}}{{}}\\\", {0})\" (fn (int) unit)))
            (defn binds-a-parameter (kept) (stash 1))
            (defn binds-a-local () (local kept 1) (stash 1))
            (defn binds-in-a-pattern (n) (match n ((some kept) (stash 1)) (none (stash 2))))
            (defn binds-in-an-inner-function () (local f (fn (kept) (+ kept 1))) (stash (f 1)))
            (defn binds-another-name (other) (stash other))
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
            let local = Self::local_of(definition);
            Mentions::within(definition, self.program.program(), &plan).include(local)
        }

        fn mentions_an_owner(&self, function: &str) -> bool {
            let plan = self.program.plan();
            let definition = self.program.definition_value(function);
            Mentions::within(definition, self.program.program(), &plan).include_an_owner()
        }

        fn binding_a_name_of<'f>(&self, template: &str, functions: &[&'f str]) -> Vec<&'f str> {
            let plan = self.program.plan();
            let TypedExprKind::Leaf(TypedLeaf::Rust(template)) =
                &self.program.definition_value(template).kind
            else {
                panic!("the definition is a template");
            };
            (functions.iter().copied())
                .filter(|function| {
                    let definition = self.program.definition_value(function);
                    Mentions::within(definition, self.program.program(), &plan)
                        .bind_a_name_in(template)
                })
                .collect()
        }

        fn local_of(definition: &TypedExpr) -> &TypedBinder {
            (definition.binders().into_iter().next()).expect("the function binds a local")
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
    fn each_binding_of_a_definition_binds_a_name_in_a_template() {
        let functions = [
            "binds-a-parameter",
            "binds-a-local",
            "binds-in-a-pattern",
            "binds-in-an-inner-function",
        ];
        for template in ["stash", "lent-stash", "escaped-stash"] {
            assert_eq!(
                MentionFixture::new().binding_a_name_of(template, &functions),
                functions
            );
        }
    }

    #[test]
    fn a_definition_without_the_name_binds_none_in_a_template() {
        let binding = MentionFixture::new().binding_a_name_of("stash", &["binds-another-name"]);
        assert_eq!(binding, Vec::<&str>::new());
    }

    #[test]
    fn only_rust_text_mentions_an_owner() {
        let fixture = MentionFixture::new();
        assert!(fixture.mentions_an_owner("owner-written"));
        assert!(!fixture.mentions_an_owner("owner-bound"));
    }

    #[test]
    fn a_text_and_a_template_of_the_prelude_mention_no_local() {
        let functions = ["unmentioned", "written-by-the-prelude"];
        let mentioning = MentionFixture::new().mentioning_among(&functions);
        assert_eq!(mentioning, Vec::<&str>::new());
    }
}
