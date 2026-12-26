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
    use crate::emit::template_call_layouts::TemplateCallLayouts;
    use crate::emit::test_program::TestProgram;
    use crate::types::{PassedCall, TypedExprKind, TypedLeaf};

    struct TextFixture {
        program: TestProgram,
    }

    impl TextFixture {
        const SOURCE: &'static str = "
            (defn bound () (local x ((rust \"if {0} {{ {1} }} else {{ {1} }}\" (fn (bool int) int)) true 1)) x)
            (defn skipped ()
              (local n 1)
              (local x ((rust \"{{ if {0} {{ *{1} = {2}; }} else {{ *{1} += 1; }} 1 }}\"
                          (fn (bool (mut int) int) int)) true n 2))
              (+ x n))
            (defn of-a-map ()
              (local x (update (hash-map \"a\" 1) \"a\" (fn (n) (+ n 1)) 0)) (len x))
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TestProgram::with_inferred_modes(Self::SOURCE),
            }
        }

        fn evaluates(&self, function: &str, position: usize) -> bool {
            let call = PassedCall::of(self.program.last_let_value(function)).expect("a call");
            let TypedExprKind::Leaf(TypedLeaf::Rust(template)) = &call.callee.kind else {
                panic!("the call of {function} names no template");
            };
            let plan = self.program.plan();
            let text = TemplateCallLayouts::new(&plan).called_text(&template.template);
            text.always_evaluates(position, call.arguments)
        }
    }

    #[test]
    fn an_argument_that_the_emitter_binds_is_always_evaluated() {
        assert!(TextFixture::new().evaluates("bound", 1));
    }

    #[test]
    fn an_argument_beside_a_changed_place_follows_the_text() {
        let fixture = TextFixture::new();
        assert!(fixture.evaluates("skipped", 0));
        assert!(!fixture.evaluates("skipped", 2));
    }

    #[test]
    fn the_update_of_a_map_evaluates_each_argument() {
        assert!(TextFixture::new().evaluates("of-a-map", 3));
    }
}
