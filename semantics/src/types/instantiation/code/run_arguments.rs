use crate::core::{RustTemplate, TextOrigin, TypeExpr, TypeExprKind};
use crate::types::instantiation::TemplateSignature;
use crate::types::typed::TypedProgram;

pub(in crate::types::instantiation) struct RunArguments<'p> {
    program: &'p TypedProgram,
    signature: TemplateSignature<'p>,
}

impl<'p> RunArguments<'p> {
    pub(in crate::types::instantiation) fn of(
        program: &'p TypedProgram,
        template: &'p RustTemplate,
    ) -> Option<Self> {
        if template.origin == TextOrigin::Written {
            return None;
        }
        let signature = TemplateSignature::of(template)?;
        Some(Self { program, signature })
    }

    pub(in crate::types::instantiation) fn runs_at_once(&self, position: usize) -> bool {
        self.can_run(position) && !self.is_lazy(self.signature.result)
    }

    pub(in crate::types::instantiation) fn runs_with_its_result(&self, position: usize) -> bool {
        self.can_run(position) && self.is_lazy(self.signature.result)
    }

    fn can_run(&self, position: usize) -> bool {
        let parameter = self.signature.parameters.get(position);
        parameter.is_some_and(|parameter| {
            matches!(parameter.kind(), TypeExprKind::Function(..)) || self.is_lazy(parameter)
        })
    }

    fn is_lazy(&self, ty: &TypeExpr) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        matches!(ty.kind(), TypeExprKind::Named(binding, _) if rust_types.is_opaque(*binding))
    }
}

#[cfg(test)]
mod tests {
    use super::RunArguments;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::typed::{TypedExprKind, TypedLeaf};

    struct TemplateFixture;

    impl TemplateFixture {
        fn runs_its_second_argument(name: &str) -> (bool, bool) {
            let typed = TypedProgramFixture::new(
                r#"(def written (rust "{0}" (where (a) (fn (a (fn () a)) a))))
                   (defn main ()
                     (println (count (map (iter (vec 1)) (fn (n) n))))
                     (println (unwrap-or-else (some 1) (fn () 2)))
                     (println (written 1 (fn () 2))))"#,
            );
            let TypedExprKind::Leaf(TypedLeaf::Rust(template)) = &typed.definition_value(name).kind
            else {
                panic!("the definition holds a template");
            };
            RunArguments::of(typed.program(), template).map_or((false, false), |arguments| {
                (arguments.runs_at_once(1), arguments.runs_with_its_result(1))
            })
        }
    }

    #[test]
    fn a_template_with_a_lazy_result_runs_its_function_with_the_result() {
        let runs = TemplateFixture::runs_its_second_argument;
        assert_eq!(runs("map"), (false, true));
        assert_eq!(runs("unwrap-or-else"), (true, false));
    }

    #[test]
    fn a_template_of_the_program_shows_no_run() {
        let runs = TemplateFixture::runs_its_second_argument;
        assert_eq!(runs("written"), (false, false));
    }
}
