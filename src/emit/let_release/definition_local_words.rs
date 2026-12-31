use std::cell::OnceCell;

use rustc_hash::FxHashSet;

use super::rust_words::RustWords;
use crate::core::RustTemplate;
use crate::types::{TypedExpr, TypedProgram};

pub struct DefinitionLocalWords<'a> {
    definition: &'a TypedExpr,
    program: &'a TypedProgram,
    words: OnceCell<FxHashSet<String>>,
}

impl<'a> DefinitionLocalWords<'a> {
    pub fn of(definition: &'a TypedExpr, program: &'a TypedProgram) -> Self {
        Self {
            definition,
            program,
            words: OnceCell::new(),
        }
    }

    pub fn are_named_in(&self, template: &RustTemplate) -> bool {
        let mut words = RustWords::default();
        words.read_template(template);
        words.include_any_of(self.words())
    }

    fn words(&self) -> &FxHashSet<String> {
        self.words.get_or_init(|| {
            let mut words = FxHashSet::default();
            self.collect(self.definition, &mut words);
            words
        })
    }

    fn collect(&self, expr: &TypedExpr, words: &mut FxHashSet<String>) {
        let locals = expr.binders().into_iter();
        words.extend(locals.map(|local| RustWords::naming(local, self.program)));
        (expr.children().into_iter()).for_each(|child| self.collect(child, words));
    }
}

#[cfg(test)]
mod tests {
    use super::DefinitionLocalWords;
    use crate::core::RustTemplate;
    use crate::emit::test_program::TestProgram;
    use crate::types::{TypedExprKind, TypedLeaf};

    struct LocalFixture {
        program: TestProgram,
    }

    impl LocalFixture {
        const SOURCE: &str = "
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

        fn with_a_local_named_in<'f>(&self, template: &str, functions: &[&'f str]) -> Vec<&'f str> {
            let template = self.template(template);
            (functions.iter().copied())
                .filter(|function| {
                    let definition = self.program.definition_value(function);
                    DefinitionLocalWords::of(definition, self.program.program())
                        .are_named_in(template)
                })
                .collect()
        }

        fn template(&self, name: &str) -> &RustTemplate {
            match &self.program.definition_value(name).kind {
                TypedExprKind::Leaf(TypedLeaf::Rust(template)) => template,
                _ => panic!("the definition is a template"),
            }
        }
    }

    #[test]
    fn a_template_names_a_local_of_each_kind_of_binding() {
        let functions = [
            "binds-a-parameter",
            "binds-a-local",
            "binds-in-a-pattern",
            "binds-in-an-inner-function",
        ];
        for template in ["stash", "lent-stash", "escaped-stash"] {
            assert_eq!(
                LocalFixture::new().with_a_local_named_in(template, &functions),
                functions
            );
        }
    }

    #[test]
    fn a_template_names_no_local_of_a_definition_that_binds_another_name() {
        let named = LocalFixture::new().with_a_local_named_in("stash", &["binds-another-name"]);
        assert_eq!(named, Vec::<&str>::new());
    }
}
