use std::rc::Rc;

use super::callee_definitions::{CalleeDefinition, CalleeDefinitions};
use super::plan::EmitPlan;
use super::template::argument_layout::ArgumentLayout;
use crate::core::RustTemplate;
use crate::types::{PassedCall, TypedExpr};

#[derive(Clone, Copy)]
pub struct TemplateBindings<'p> {
    plan: &'p EmitPlan<'p>,
}

impl<'p> TemplateBindings<'p> {
    pub fn new(plan: &'p EmitPlan<'p>) -> Self {
        Self { plan }
    }

    pub fn layout_of(&self, call: &TypedExpr) -> TemplateCallLayout {
        let Some(PassedCall { callee, .. }) = PassedCall::of(call) else {
            return TemplateCallLayout::default();
        };
        match CalleeDefinitions::new(self.plan).of(callee) {
            CalleeDefinition::Template { template, .. } => self.template_layout(template),
            CalleeDefinition::Function | CalleeDefinition::Unknown => TemplateCallLayout::default(),
        }
    }

    fn template_layout(&self, template: &RustTemplate) -> TemplateCallLayout {
        TemplateCallLayout {
            texts: Self::texts(template)
                .map(|text| self.plan.templates().argument_layout(text))
                .collect(),
        }
    }

    fn texts(template: &RustTemplate) -> impl Iterator<Item = &Rc<str>> {
        std::iter::once(&template.template)
            .chain(template.clauses.iter().map(|clause| &clause.template))
    }
}

#[derive(Default)]
pub struct TemplateCallLayout {
    texts: Vec<ArgumentLayout>,
}

impl TemplateCallLayout {
    const CALLEE_CHILDREN: usize = 1;

    pub fn binds_arguments(&self) -> bool {
        self.texts.iter().any(ArgumentLayout::binds_arguments)
    }

    pub fn defers_child(&self, child: usize) -> bool {
        child
            .checked_sub(Self::CALLEE_CHILDREN)
            .is_some_and(|argument| {
                self.texts
                    .iter()
                    .any(|text| text.deferred().contains(&argument))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::TemplateBindings;
    use crate::emit::test_program::TestProgram;

    struct BindingFixture {
        program: TestProgram,
    }

    impl BindingFixture {
        const SOURCE: &str = "
            (def longer
              (rust \"if {1}.len() > {0}.len() {{ {1} }} else {{ {0} }}\"
                (where ('a) (fn ((ref 'a str) (ref 'a str)) (ref 'a str)))))
            (def joined
              (rust \"format!(\\\"{{}}{{}}\\\", {0}, {1})\" (fn ((ref str) (ref str)) string)))
            (type first-letter (fn ((ref str)) (ref str)))
            (defn first-letter (text) (subs text 0 1))
            (defn reordered () (local t (longer \"a\" \"b\")) t)
            (defn in-order () (local t (joined \"a\" \"b\")) t)
            (defn function () (local t (first-letter \"a\")) t)
            (defn literal () (local t 1) t)
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TestProgram::new(Self::SOURCE),
            }
        }

        fn binds(&self, function: &str) -> bool {
            let plan = self.program.plan();
            TemplateBindings::new(&plan)
                .layout_of(self.program.last_let_value(function))
                .binds_arguments()
        }
    }

    #[test]
    fn a_template_that_reorders_its_placeholders_binds_its_arguments() {
        assert!(BindingFixture::new().binds("reordered"));
    }

    #[test]
    fn a_template_that_uses_each_placeholder_in_order_binds_nothing() {
        assert!(!BindingFixture::new().binds("in-order"));
    }

    #[test]
    fn a_function_call_binds_nothing() {
        assert!(!BindingFixture::new().binds("function"));
    }

    #[test]
    fn a_value_that_calls_nothing_binds_nothing() {
        assert!(!BindingFixture::new().binds("literal"));
    }
}
