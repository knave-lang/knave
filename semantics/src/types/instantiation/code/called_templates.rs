use super::RunArguments;
use crate::core::{RustTemplate, TextOrigin};
use crate::types::instantiation::Implementations;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

#[derive(Clone, Copy)]
pub(in crate::types::instantiation) struct CalledTemplates<'p> {
    program: &'p TypedProgram,
    implementations: &'p Implementations<'p>,
}

impl<'p> CalledTemplates<'p> {
    pub(in crate::types::instantiation) fn new(
        program: &'p TypedProgram,
        implementations: &'p Implementations<'p>,
    ) -> Self {
        Self {
            program,
            implementations,
        }
    }

    pub(in crate::types::instantiation) fn run_arguments(
        &self,
        function: &'p TypedExpr,
    ) -> Option<RunArguments<'p>> {
        RunArguments::of(self.program, self.filled_by(function)?)
    }

    pub(in crate::types::instantiation) fn writes_out_a_program_template(
        &self,
        function: &TypedExpr,
    ) -> bool {
        self.fills_a_program_template(function) && !self.is_method(function)
    }

    pub(in crate::types::instantiation) fn fills_a_program_template(
        &self,
        function: &TypedExpr,
    ) -> bool {
        let template = self.filled_by(function);
        template.is_some_and(|template| template.origin == TextOrigin::Written)
    }

    fn filled_by<'e>(&self, function: &'e TypedExpr) -> Option<&'e RustTemplate>
    where
        'p: 'e,
    {
        match &self.written(function).kind {
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => Some(template),
            _ => None,
        }
    }

    fn written<'e>(&self, function: &'e TypedExpr) -> &'e TypedExpr
    where
        'p: 'e,
    {
        let TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) = &function.kind else {
            return function;
        };
        let definition = self.implementations.definition(*binding);
        definition.map_or(function, |definition| &definition.value)
    }

    fn is_method(&self, function: &TypedExpr) -> bool {
        matches!(
            &function.kind,
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _))
                if self.implementations.declared_method(*binding).is_some()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::CalledTemplates;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::instantiation::Implementations;

    struct TemplateFixture;

    impl TemplateFixture {
        fn fills_a_program_template(name: &str, source: &str) -> bool {
            let typed = TypedProgramFixture::new(source);
            let implementations = Implementations::new(typed.program());
            let templates = CalledTemplates::new(typed.program(), &implementations);
            templates.fills_a_program_template(typed.definition_value(name))
        }
    }

    #[test]
    fn a_template_is_the_programs_unless_the_prelude_writes_it() {
        let template = r#"(rust "vec![{0}]" (where (a) (fn (a) (vec a))))"#;
        let written = format!("(def kept {template})");
        let expanded = format!("(defrule expanded (() {template})) (def kept (expanded))");
        assert!(TemplateFixture::fills_a_program_template("kept", &written));
        assert!(TemplateFixture::fills_a_program_template("kept", &expanded));
        assert!(!TemplateFixture::fills_a_program_template(
            "clone",
            "(defn main () (println (clone 1)))"
        ));
    }

    #[test]
    fn a_function_fills_no_template() {
        let source = "(defn kept (x) x)";
        assert!(!TemplateFixture::fills_a_program_template("kept", source));
    }
}
