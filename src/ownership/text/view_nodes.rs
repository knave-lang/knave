use rustc_hash::{FxHashMap, FxHashSet};

use super::call_views::CallViews;
use super::callee::Callee;
use super::text_program::TextProgram;
use super::tied_views::TiedViews;
use crate::core::{BindingId, ClosureKind};
use crate::source::Span;
use crate::types::{
    RustTypeTable, Scheme, TemplateBorrows, TemplateName, Type, TypedExpr, TypedExprKind,
    TypedProgram,
};

#[derive(Default)]
pub struct ViewNodes {
    calls: FxHashMap<(Span, Span), (Type, CallViews)>,
}

impl ViewNodes {
    pub fn planned(program: &TypedProgram, viewed: &FxHashSet<BindingId>) -> Self {
        let text = TextProgram::of(program);
        let mut planner = ViewPlanner {
            callee: Callee::new(&text),
            tied: TiedViews::new(viewed, program.declarations.types().text_views()),
            nodes: Self::default(),
        };
        (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .for_each(|definition| planner.visit(&definition.value));
        planner.nodes
    }

    pub fn register(&self, borrows: &mut TemplateBorrows, rust_types: &RustTypeTable) {
        let nodes = (self.calls.values()).flat_map(|(_, views)| views.nodes());
        for node in nodes {
            let (template, scheme) = node.template();
            let scheme = Scheme::monomorphic(scheme.clone());
            borrows.register(
                TemplateName::Inline(&template.template),
                &scheme,
                rust_types,
            );
        }
    }

    pub fn place(&self, expr: &mut TypedExpr) {
        if let TypedExprKind::Call(callee, arguments) = &mut expr.kind
            && let Some((declared, views)) = self.calls.get(&(expr.span, callee.span))
        {
            views.place(declared, callee, arguments);
            expr.ty = views.viewed_result(declared, &expr.ty);
        }
        for child in expr.children_mut() {
            self.place(child);
        }
    }
}

struct ViewPlanner<'c, 't> {
    callee: Callee<'c, 't>,
    tied: TiedViews<'c>,
    nodes: ViewNodes,
}

impl<'c, 't> ViewPlanner<'c, 't> {
    fn visit(&mut self, expr: &'t TypedExpr) {
        if let TypedExprKind::Call(callee, arguments) = &expr.kind
            && let Some(target) = self.callee.of(callee)
            && let Some((declared, result)) = target.scheme().signature()
            && let Some(views) = self.tied.planned(arguments, declared)
        {
            let scheme =
                Type::Function(ClosureKind::Fn, declared.to_vec(), Box::new(result.clone()));
            (self.nodes.calls).insert((expr.span, callee.span), (scheme, views));
        }
        for child in expr.children() {
            self.visit(child);
        }
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::ViewNodes;
    use crate::core::BindingId;
    use crate::source::Span;
    use crate::types::{Type, TypedExprKind, TypedProgram, TypedProgramFixture};

    struct ViewFixture {
        fixture: TypedProgramFixture,
    }

    impl ViewFixture {
        const VIEW: &str = "{0}.as_str()";
        const PAYLOAD_VIEW: &str = "{0}.map(String::as_str)";

        fn new(source: &str) -> Self {
            Self {
                fixture: TypedProgramFixture::new(source),
            }
        }

        fn program(&self) -> &TypedProgram {
            self.fixture.program()
        }

        fn viewed(&self, function: &str, parameters: &[&str]) -> FxHashSet<BindingId> {
            let program = self.program();
            let named = |binding: BindingId| program.bindings.get(binding).name().to_string();
            (program.modules.iter())
                .flat_map(|module| &module.definitions)
                .filter(|definition| named(definition.binding) == function)
                .filter_map(|definition| match &definition.value.kind {
                    TypedExprKind::Fn(lambda) => Some(lambda),
                    _ => None,
                })
                .flat_map(|lambda| &lambda.params)
                .filter(|parameter| parameters.contains(&named(parameter.binding).as_str()))
                .map(|parameter| parameter.binding)
                .collect()
        }

        fn templates(&self, function: &str, parameters: &[&str]) -> Vec<String> {
            let nodes = ViewNodes::planned(self.program(), &self.viewed(function, parameters));
            (nodes.calls.values())
                .flat_map(|(_, views)| views.nodes())
                .map(|node| node.template().0.template.to_string())
                .collect()
        }

        fn placed_call_type(&mut self, function: &str, parameters: &[&str]) -> Type {
            let nodes = ViewNodes::planned(self.program(), &self.viewed(function, parameters));
            let (&(span, _), _) = nodes.calls.iter().next().expect("one call takes a view");
            let definitions = (self.fixture.program_mut().modules.iter_mut())
                .flat_map(|module| &mut module.definitions);
            for definition in definitions {
                nodes.place(&mut definition.value);
            }
            Self::callee_type_at(self.program(), span).expect("the viewed call stays")
        }

        fn callee_type_at(program: &TypedProgram, span: Span) -> Option<Type> {
            let mut waiting: Vec<_> = (program.modules.iter())
                .flat_map(|module| &module.definitions)
                .map(|definition| &definition.value)
                .collect();
            while let Some(expr) = waiting.pop() {
                if let TypedExprKind::Call(callee, _) = &expr.kind
                    && expr.span == span
                {
                    return Some(callee.ty.clone());
                }
                waiting.extend(expr.children());
            }
            None
        }
    }

    const FRUIT: &str = "(defstruct fruit :name string)\n";

    #[test]
    fn a_lent_side_of_a_comparison_beside_a_viewed_parameter_takes_a_view() {
        let source = format!(
            "{FRUIT}(type before? (fn ((ref string) (ref fruit)) bool))
             (defn before? (name f) (< name (:name f)))"
        );
        let fixture = ViewFixture::new(&source);
        assert_eq!(
            fixture.templates("before?", &["name"]),
            vec![ViewFixture::VIEW]
        );
    }

    #[test]
    fn a_viewed_comparison_instantiates_its_variable_at_a_view() {
        let source = format!(
            "{FRUIT}(type before? (fn ((ref string) (ref fruit)) bool))
             (defn before? (name f) (< name (:name f)))"
        );
        let mut fixture = ViewFixture::new(&source);
        let callee = fixture.placed_call_type("before?", &["name"]);
        let Type::Function(_, parameters, _) = callee else {
            panic!("a comparison is a function")
        };
        assert_eq!(parameters, vec![Type::str_ref().referent().clone(); 2]);
    }

    #[test]
    fn a_lent_argument_beside_a_viewed_parameter_at_a_generic_takes_a_view() {
        let source = format!(
            "{FRUIT}(type same? (where ((a eq)) (fn ((ref a) (ref a)) bool)))
             (defn same? (x y) (= x y))
             (type named? (fn ((ref string) (ref fruit)) bool))
             (defn named? (name f) (same? name (:name f)))"
        );
        let fixture = ViewFixture::new(&source);
        assert_eq!(
            fixture.templates("named?", &["name"]),
            vec![ViewFixture::VIEW]
        );
    }

    #[test]
    fn an_option_of_lent_text_beside_a_viewed_parameter_takes_a_view_of_its_payload() {
        let fixture = ViewFixture::new(
            "(type pick (fn ((ref string) (ref (vec string))) int))
             (defn pick (name names) (len (unwrap-or (first names) name)))",
        );
        assert_eq!(
            fixture.templates("pick", &["name"]),
            vec![ViewFixture::PAYLOAD_VIEW]
        );
    }

    #[test]
    fn a_viewed_payload_instantiates_its_variable_at_a_view() {
        let mut fixture = ViewFixture::new(
            "(type pick (fn ((ref string) (ref (vec string))) int))
             (defn pick (name names) (len (unwrap-or (first names) name)))",
        );
        let callee = fixture.placed_call_type("pick", &["name"]);
        let Type::Function(_, parameters, result) = callee else {
            panic!("`unwrap-or` is a function")
        };
        let view = Type::str_ref();
        assert_eq!(*result, view.without_written_lifetimes());
        let Type::Named(_, payload) = &parameters[0] else {
            panic!("`unwrap-or` takes an option")
        };
        assert_eq!(payload[0], view.without_written_lifetimes());
    }

    #[test]
    fn a_vector_of_lent_text_beside_a_viewed_parameter_has_no_free_view() {
        let fixture = ViewFixture::new(
            "(type count-in (where (a) (fn ((vec a) a) int)))
             (defn count-in (items item) (len items))
             (type count-names (fn ((ref string) (ref (vec string))) int))
             (defn count-names (name names) (count-in (collect (iter names)) name))",
        );
        assert!(fixture.templates("count-names", &["name"]).is_empty());
    }

    #[test]
    fn a_viewed_parameter_at_a_view_position_takes_no_view() {
        let fixture = ViewFixture::new(
            "(type look (fn ((ref (hash-map string int)) (ref string)) int))
             (defn look (scores name) (unwrap-or (get scores name) 0))
             (type parts (fn ((ref string) (ref string)) int))
             (defn parts (line separator) (count (split line separator)))",
        );
        assert!(fixture.templates("look", &["name"]).is_empty());
        assert!(
            fixture
                .templates("parts", &["line", "separator"])
                .is_empty()
        );
    }

    #[test]
    fn a_viewed_parameter_tied_to_owned_text_leaves_its_call_unviewed() {
        let fixture = ViewFixture::new(
            "(type tagged (where ((a display)) (fn ((ref a) a) string)))
             (defn tagged (x y) (str x y))
             (type label (fn ((ref string)) string))
             (defn label (name) (tagged name (str \"x\")))",
        );
        assert!(fixture.templates("label", &["name"]).is_empty());
    }
}
