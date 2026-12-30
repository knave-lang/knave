use rustc_hash::FxHashSet;

use super::rust_words::RustWords;
use crate::core::{BindingId, RustTemplate, TextOrigin};
use crate::emit::callee_definitions::{CalleeDefinition, CalleeDefinitions};
use crate::emit::plan::EmitPlan;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

pub struct Mentions<'a> {
    definitions: CalleeDefinitions<'a>,
    locals: FxHashSet<BindingId>,
    rust_words: RustWords<'a>,
}

impl<'a> Mentions<'a> {
    pub fn within(definition: &'a TypedExpr, plan: &'a EmitPlan<'a>) -> Self {
        let mut mentions = Self {
            definitions: CalleeDefinitions::new(plan),
            locals: FxHashSet::default(),
            rust_words: RustWords::default(),
        };
        mentions.collect(definition);
        mentions
    }

    pub fn include(&self, local: BindingId, name: &str) -> bool {
        self.locals.contains(&local) || self.rust_words.may_name(name)
    }

    fn collect(&mut self, expr: &'a TypedExpr) {
        if let TypedExprKind::Leaf(TypedLeaf::Local(local)) = expr.kind {
            self.locals.insert(local);
        } else if let CalleeDefinition::Template { template, .. } = self.definitions.of(expr) {
            self.read(template);
        } else {
            (expr.children().into_iter()).for_each(|child| self.collect(child));
        }
    }

    fn read(&mut self, template: &'a RustTemplate) {
        if template.origin == TextOrigin::Written {
            (template.texts()).for_each(|text| self.rust_words.read(text));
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
            (defn run (f) (f))
            (defn read-by-code () (local kept 1) (println kept))
            (defn read-by-an-inner-function () (local kept 1) (fn () kept))
            (defn written-inline () (local kept 1) (println (rust \"kept + 1\" i64)))
            (defn called () (local kept 1) (println (read-kept)))
            (defn nested () (local kept 1) (println (shown (read-kept))))
            (defn passed () (local kept 1) (println (run read-kept)))
            (defn read-as-a-value () (local kept 1) (println kept-now))
            (defn written-in-a-clause () (local kept 1) (println (shown \"a\")))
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
            let definition = self.definition(function);
            let local = Self::local_of(definition);
            let name = self.program.program().bindings.get(local.binding).name();
            Mentions::within(definition, &plan).include(local.binding, name)
        }

        fn definition(&self, function: &str) -> &TypedExpr {
            let program = self.program.program();
            (program.modules.iter())
                .flat_map(|module| &module.definitions)
                .find(|definition| program.bindings.get(definition.binding).name() == function)
                .map(|definition| &definition.value)
                .expect("the source defines the function")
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
        ];
        assert_eq!(
            MentionFixture::new().mentioning_among(&functions),
            functions
        );
    }

    #[test]
    fn a_text_and_a_template_of_the_prelude_mention_no_local() {
        let functions = ["unmentioned", "written-by-the-prelude"];
        let mentioning = MentionFixture::new().mentioning_among(&functions);
        assert_eq!(mentioning, Vec::<&str>::new());
    }
}
