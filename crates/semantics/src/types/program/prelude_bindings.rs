use crate::core::BindingId;
use crate::modules::ModuleSources;
use crate::types::TypedProgram;

#[derive(Clone, Copy)]
pub struct PreludeBindings<'p> {
    program: &'p TypedProgram,
}

impl<'p> PreludeBindings<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn include(&self, binding: BindingId) -> bool {
        let defining = self.program.bindings.get(binding).kind().defining_module();
        (self.program.modules.iter())
            .any(|module| Some(module.id) == defining && ModuleSources::is_prelude(&module.path))
    }
}

#[cfg(test)]
mod tests {
    use super::PreludeBindings;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::TypedExprKind;

    #[test]
    fn a_trait_of_the_prelude_is_included() {
        let typed = TypedProgramFixture::new(
            "(type same (where ((a ord)) (fn (a) a)))\n(defn same (value) value)\n(defn main ())",
        );
        let ord = typed.definition("same").scheme.params[0].bounds[0].binding;
        assert!(PreludeBindings::new(typed.program()).include(ord));
    }

    #[test]
    fn a_function_of_the_program_is_not_included() {
        let typed = TypedProgramFixture::new("(defn main ())");
        let main = typed.definition("main").binding;
        assert!(!PreludeBindings::new(typed.program()).include(main));
    }

    #[test]
    fn a_local_that_no_module_defines_is_not_included() {
        let typed = TypedProgramFixture::new("(defn same (value) value)\n(defn main ())");
        let TypedExprKind::Fn(same) = &typed.definition_value("same").kind else {
            panic!("the definition is a function");
        };
        assert!(!PreludeBindings::new(typed.program()).include(same.params[0].binding));
    }
}
