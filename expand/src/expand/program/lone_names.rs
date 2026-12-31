use crate::core::{BindingId, CoreModule, Expr};
use crate::expand::Program;
use crate::source::Span;

pub struct LoneNames<'p> {
    program: &'p Program,
}

impl<'p> LoneNames<'p> {
    pub fn of(program: &'p Program) -> Self {
        Self { program }
    }

    pub fn include(&self, binding: BindingId) -> bool {
        let Some(name) = self.program.bindings.get(binding).span() else {
            return false;
        };
        !(self.program.macro_calls.expansions).program_macro_receives(name)
            && !self.names_another_binding(binding, name)
            && !self.stands_for_an_expression(name)
    }

    fn names_another_binding(&self, binding: BindingId, name: Span) -> bool {
        let bindings = &self.program.bindings;
        (bindings.ids().rev())
            .take_while(|other| !bindings.is_saved(*other))
            .any(|other| other != binding && bindings.get(other).span() == Some(name))
    }

    fn stands_for_an_expression(&self, name: Span) -> bool {
        (self.program.modules.iter())
            .flat_map(CoreModule::definitions)
            .any(|(_, value)| Self::holds(value, name))
    }

    fn holds(root: &Expr, name: Span) -> bool {
        let mut pending = vec![root];
        while let Some(expr) = pending.pop() {
            if expr.span() == name {
                return true;
            }
            pending.extend(expr.children());
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::LoneNames;
    use crate::core::{BindingInfo, BindingKind};
    use crate::expand::Program;
    use crate::expand::expanded_module::ExpandedModule;
    use crate::expand::introducing_macros::IntroducingMacros;

    struct NamesFixture {
        program: Program,
    }

    impl NamesFixture {
        const PARAMETER: &str = "lent";
        const PASSED_ON: &str = "
            (defmacro def-list (name params body)
              (template (defn (unquote name) (unquote params) (unquote body))))
            (def-list once (f lent) (f lent))";
        const USED: &str = "
            (defmacro def-used (name f x)
              (template (defn (unquote name) ((unquote f) (unquote x)) ((unquote f) (unquote x)))))
            (def-used once f lent)";
        const GIVEN_TWICE: &str = "
            (defmacro def-both (first second x)
              (template
                (do (defn (unquote first) ((unquote x)) 1)
                    (defn (unquote second) ((unquote x)) 2))))
            (def-both one two lent)";

        fn of(source: &str) -> Self {
            Self {
                program: ExpandedModule::of(source),
            }
        }

        fn without_its_macro_calls(mut self) -> Self {
            self.program.macro_calls.expansions = Rc::new(IntroducingMacros::default());
            self
        }

        fn parameter_is_lone(&self) -> bool {
            let bindings = &self.program.bindings;
            let parameter = (bindings.ids().rev())
                .find(|binding| bindings.get(*binding).name() == Self::PARAMETER)
                .expect("the program has the parameter");
            LoneNames::of(&self.program).include(parameter)
        }
    }

    #[test]
    fn the_name_of_a_written_function_is_lone_beside_its_uses() {
        let fixture = NamesFixture::of("(defn once (f lent) (f lent)) (defn other (lent) lent)");
        assert!(fixture.parameter_is_lone());
    }

    #[test]
    fn a_name_that_a_program_macro_receives_is_not_lone() {
        let fixture = NamesFixture::of(NamesFixture::PASSED_ON);
        assert!(!fixture.parameter_is_lone());
        assert!(fixture.without_its_macro_calls().parameter_is_lone());
    }

    #[test]
    fn a_name_that_stands_for_an_expression_is_not_lone() {
        let fixture = NamesFixture::of(NamesFixture::USED);
        assert!(!fixture.without_its_macro_calls().parameter_is_lone());
    }

    #[test]
    fn a_name_that_two_functions_take_is_not_lone() {
        let fixture = NamesFixture::of(NamesFixture::GIVEN_TWICE);
        assert!(!fixture.without_its_macro_calls().parameter_is_lone());
    }

    #[test]
    fn a_name_without_a_place_is_not_lone() {
        let mut fixture = NamesFixture::of("(defn once (f lent) (f lent))");
        let unplaced = BindingInfo::new(NamesFixture::PARAMETER.into(), BindingKind::Local, None);
        fixture.program.bindings.add(unplaced);
        assert!(!fixture.parameter_is_lone());
    }
}
