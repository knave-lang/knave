use std::rc::Rc;

use super::callee_definitions::{CalleeDefinition, CalleeDefinitions};
use super::template::Template;
use crate::core::{DeferredPlaceholders, ParsedTemplate, RustTemplate};
use crate::types::{PassedCall, TypedExpr};

#[derive(Clone, Copy)]
pub struct TemplateBindings<'p> {
    callees: CalleeDefinitions<'p>,
}

impl<'p> TemplateBindings<'p> {
    const CALLEE_CHILDREN: usize = 1;

    pub fn new(callees: CalleeDefinitions<'p>) -> Self {
        Self { callees }
    }

    pub fn binds_arguments(&self, call: &TypedExpr) -> bool {
        let Some(PassedCall { callee, arguments }) = PassedCall::of(call) else {
            return false;
        };
        match self.callees.of(callee) {
            CalleeDefinition::Template { template, .. } => {
                Self::any_text_binds(template, arguments.len())
            }
            CalleeDefinition::Function | CalleeDefinition::Unknown => false,
        }
    }

    pub fn deferred_children(&self, call: &TypedExpr) -> Vec<usize> {
        let Some(PassedCall { callee, .. }) = PassedCall::of(call) else {
            return Vec::new();
        };
        match self.callees.of(callee) {
            CalleeDefinition::Template { template, .. } => Self::texts(template)
                .filter_map(|text| ParsedTemplate::parse(text).ok())
                .flat_map(|parsed| DeferredPlaceholders::of(parsed.pieces()))
                .map(|argument| argument + Self::CALLEE_CHILDREN)
                .collect(),
            CalleeDefinition::Function | CalleeDefinition::Unknown => Vec::new(),
        }
    }

    fn texts(template: &RustTemplate) -> impl Iterator<Item = &Rc<str>> {
        std::iter::once(&template.template)
            .chain(template.clauses.iter().map(|clause| &clause.template))
    }

    fn any_text_binds(template: &RustTemplate, arguments: usize) -> bool {
        let no_places = vec![false; arguments];
        Self::texts(template).any(|text| Template::new(text).binds_arguments(&no_places))
    }
}

#[cfg(test)]
mod tests {
    use super::TemplateBindings;
    use crate::emit::callee_definitions::CalleeDefinitions;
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
            TemplateBindings::new(CalleeDefinitions::new(&plan))
                .binds_arguments(self.program.last_let_value(function))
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
