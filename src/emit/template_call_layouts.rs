use super::callee_definitions::{CalleeDefinition, CalleeDefinitions};
use super::plan::EmitPlan;
use super::template::call_layout::TemplateCallLayout;
use crate::core::{BindingId, RustTemplate};
use crate::types::{PassedCall, TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Clone, Copy)]
pub struct TemplateCallLayouts<'p> {
    plan: &'p EmitPlan<'p>,
}

impl<'p> TemplateCallLayouts<'p> {
    pub fn new(plan: &'p EmitPlan<'p>) -> Self {
        Self { plan }
    }

    pub fn layout_of(&self, call: &TypedExpr) -> TemplateCallLayout {
        let Some(PassedCall { callee, .. }) = PassedCall::of(call) else {
            return TemplateCallLayout::default();
        };
        let known = self.plan.templates().call_layouts();
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                known.of_callee(*binding, || self.callee_layout(*binding))
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(template)) => {
                known.of_inline_template(template, || self.template_layout(template))
            }
            _ => TemplateCallLayout::default(),
        }
    }

    fn callee_layout(&self, binding: BindingId) -> TemplateCallLayout {
        match CalleeDefinitions::new(self.plan).of_definition(binding) {
            CalleeDefinition::Template { template, .. } => self.template_layout(template),
            CalleeDefinition::Function | CalleeDefinition::Unknown => TemplateCallLayout::default(),
        }
    }

    fn template_layout(&self, template: &RustTemplate) -> TemplateCallLayout {
        TemplateCallLayout::of(template, self.plan.templates().judged())
    }
}

#[cfg(test)]
mod tests {
    use super::TemplateCallLayouts;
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
            (defn inline-reordered ()
              (local t
                ((rust \"if {1}.len() > {0}.len() {{ {1} }} else {{ {0} }}\"
                   (where ('a) (fn ((ref 'a str) (ref 'a str)) (ref 'a str))))
                 \"a\" \"b\"))
              t)
            (defn inline-lent-in-order ()
              (local t
                ((rust \"vec![{0}, {1}]\" (fn (int int) (vec int))
                   (lent (ref (slice int)) \"&[{0}, {1}]\"))
                 1 2))
              t)
            (defn inline-lent-reordered ()
              (local t
                ((rust \"vec![{0}, {1}]\" (fn (int int) (vec int))
                   (lent (ref (slice int)) \"&[{1}, {0}]\"))
                 1 2))
              t)
            (defn function () (local t (first-letter \"a\")) t)
            (defn literal () (local t 1) t)
            (defn main ())";

        fn new() -> Self {
            Self {
                program: TestProgram::new(Self::SOURCE),
            }
        }

        fn binds(&self, function: &str) -> bool {
            self.each_binds([function]) == [true]
        }

        fn each_binds<const COUNT: usize>(&self, functions: [&str; COUNT]) -> [bool; COUNT] {
            let plan = self.program.plan();
            let layouts = TemplateCallLayouts::new(&plan);
            functions.map(|function| {
                (layouts.layout_of(self.program.last_let_value(function))).binds_arguments()
            })
        }
    }

    #[test]
    fn a_template_that_reorders_its_placeholders_binds_its_arguments() {
        assert!(BindingFixture::new().binds("reordered"));
    }

    #[test]
    fn an_inline_template_that_reorders_its_placeholders_binds_its_arguments() {
        assert!(BindingFixture::new().binds("inline-reordered"));
    }

    #[test]
    fn a_template_that_uses_each_placeholder_in_order_binds_nothing() {
        assert!(!BindingFixture::new().binds("in-order"));
    }

    #[test]
    fn inline_templates_of_one_text_bind_by_their_own_lent_texts() {
        let functions = ["inline-lent-in-order", "inline-lent-reordered"];
        assert_eq!(BindingFixture::new().each_binds(functions), [false, true]);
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
