use std::rc::Rc;

use crate::core::TemplateFlow;
use crate::emit::template::Template;
use crate::types::{OwnedPlace, SyntheticTemplate, TypedArgument};

pub struct CalledText {
    text: Rc<str>,
    template: Template,
    flow: TemplateFlow,
}

impl CalledText {
    pub fn new(text: &Rc<str>, template: Template) -> Self {
        Self {
            text: Rc::clone(text),
            flow: TemplateFlow::of(&template.parsed),
            template,
        }
    }

    pub fn always_leaves(&self) -> bool {
        self.flow.always_leaves()
    }

    pub fn always_evaluates(&self, position: usize, arguments: &[TypedArgument]) -> bool {
        self.flow.always_evaluates(position) || self.evaluates_all_in_order(arguments)
    }

    pub fn always_precedes_later(&self, position: usize, arguments: &[TypedArgument]) -> bool {
        self.flow.always_precedes_later_arguments(position)
            || self.evaluates_all_in_order(arguments)
    }

    fn evaluates_all_in_order(&self, arguments: &[TypedArgument]) -> bool {
        self.binds(arguments) || SyntheticTemplate::MAP_UPDATE.is_written_as(&self.text)
    }

    fn binds(&self, arguments: &[TypedArgument]) -> bool {
        let places: Vec<bool> = (arguments.iter().enumerate())
            .map(|(position, argument)| {
                self.template.dereferences(position) && OwnedPlace::of(argument).is_some()
            })
            .collect();
        self.template.binds_arguments(&places)
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::CalledText;
    use crate::emit::called_templates::CalledTemplates;
    use crate::emit::template_call_layouts::TemplateCallLayouts;
    use crate::emit::test_program::TestProgram;
    use crate::types::PassedCall;

    struct TextFixture {
        program: TestProgram,
    }

    impl TextFixture {
        const SOURCE: &'static str = "
            (def in-one-branch
              (rust \"if {0} {{ {1} + {1} }} else {{ {2} }}\" (fn (bool int int) int)))
            (def changed
              (rust \"{{ if {0} {{ *{1} = {2}; }} else {{ *{1} += 1; }} 1 }}\"
                (fn (bool (mut int) int) int)))
            (def filled
              (rust \"{{ if {0} {{ {1}.push({2}); {1}.push(1); }} 1 }}\"
                (fn (bool (mut (vec int)) int) int)))
            (def leaked (rust \"Box::leak(Box::new(1))\" (fn () (mut int))))
            (defn bound () (local n 1) (local x (in-one-branch true n 2)) (+ x n))
            (defn beside-a-place () (local n 1) (local x (changed true n 2)) (+ x n))
            (defn beside-no-place () (local x (changed true (leaked) 2)) x)
            (defn beside-a-whole-value ()
              (local v (vec 1)) (local x (filled true v 2)) (+ x (len v)))
            (defn of-a-map ()
              (local x (update (hash-map \"a\" 1) \"a\" (fn (n) (+ n 1)) 0)) (len x))
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TestProgram::with_inferred_modes(Self::SOURCE),
            }
        }

        fn evaluates(&self, function: &str, position: usize) -> bool {
            let call = self.call(function);
            self.text(call).always_evaluates(position, call.arguments)
        }

        fn precedes_later(&self, function: &str, position: usize) -> bool {
            let call = self.call(function);
            self.text(call)
                .always_precedes_later(position, call.arguments)
        }

        fn call(&self, function: &str) -> PassedCall<'_> {
            PassedCall::of(self.program.last_let_value(function)).expect("a call")
        }

        fn text(&self, call: PassedCall<'_>) -> Rc<CalledText> {
            let plan = self.program.plan();
            let template = CalledTemplates::new(self.program.program(), &plan)
                .of(call.callee)
                .expect("a template");
            TemplateCallLayouts::new(&plan).called_text(&template.template)
        }
    }

    #[test]
    fn an_argument_that_the_emitter_binds_is_evaluated_before_the_text() {
        let fixture = TextFixture::new();
        assert!(fixture.evaluates("bound", 1));
        assert!(fixture.precedes_later("bound", 1));
        assert!(fixture.evaluates("beside-no-place", 2));
        assert!(fixture.evaluates("beside-a-whole-value", 2));
    }

    #[test]
    fn an_argument_beside_a_changed_place_follows_the_text() {
        let fixture = TextFixture::new();
        assert!(fixture.evaluates("beside-a-place", 0));
        assert!(fixture.precedes_later("beside-a-place", 0));
        assert!(!fixture.evaluates("beside-a-place", 2));
    }

    #[test]
    fn the_update_of_a_map_evaluates_each_argument() {
        assert!(TextFixture::new().evaluates("of-a-map", 3));
    }
}
