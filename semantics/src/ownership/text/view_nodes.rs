use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::branch_views::BranchViews;
use super::callee::Callee;
use super::elements::text_content::TextContent;
use super::meetings::compared_views::ComparedViews;
use super::meetings::meeting_views::MeetingViews;
use super::meetings::payload_views::PayloadViews;
use super::meetings::stored_views::StoredViews;
use super::text_program::TextProgram;
use super::text_program::rewritten_functions::RewrittenFunctions;
use super::text_types::TextTypes;
use super::text_view_node::TextViewNode;
use super::tied_views::TiedViews;
use super::viewed_values::ViewedValues;
use crate::core::{BindingId, ClosureKind};
use crate::types::{
    AccessStep, RustTypeTable, Scheme, TemplateBorrows, TemplateName, TextViews, Type,
    TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

#[derive(Default)]
pub struct ViewNodes {
    signatures: FxHashMap<CalleeKey, Type>,
    comparisons: FxHashSet<CalleeKey>,
    receivers: FxHashSet<BindingId>,
    payloads: PayloadViews,
}

impl ViewNodes {
    pub fn planned(program: &TypedProgram, functions: &Rc<RewrittenFunctions>) -> Self {
        let text = TextProgram::of(program, Rc::clone(functions));
        let mut signatures = Signatures {
            callee: Callee::new(&text),
            found: FxHashMap::default(),
            comparisons: FxHashSet::default(),
            types: TextTypes::new(program),
            payloads: PayloadViews::default(),
        };
        (text.definitions().rewritten()).for_each(|definition| signatures.visit(&definition.value));
        Self {
            signatures: signatures.found,
            comparisons: signatures.comparisons,
            payloads: signatures.payloads,
            receivers: text.written().methods_with_receivers().clone(),
        }
    }

    pub fn placement<'v>(
        &'v self,
        viewed: &'v FxHashSet<BindingId>,
        rows: &'v TextViews,
    ) -> ViewPlacement<'v> {
        ViewPlacement {
            signatures: &self.signatures,
            comparisons: &self.comparisons,
            receivers: &self.receivers,
            payloads: &self.payloads,
            viewed: ViewedValues::new(viewed),
            rows,
            placed: Vec::new(),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct CalleeKey(BindingId);

impl CalleeKey {
    fn of(callee: &TypedExpr) -> Option<Self> {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => Some(Self(*binding)),
            _ => None,
        }
    }
}

struct Signatures<'c, 't> {
    callee: Callee<'c, 't>,
    found: FxHashMap<CalleeKey, Type>,
    comparisons: FxHashSet<CalleeKey>,
    types: TextTypes<'t>,
    payloads: PayloadViews,
}

impl<'c, 't> Signatures<'c, 't> {
    fn visit(&mut self, expr: &'t TypedExpr) {
        if let TypedExprKind::Call(callee, _) = &expr.kind
            && let Some(key) = CalleeKey::of(callee)
            && !self.found.contains_key(&key)
        {
            self.find(callee, key);
        }
        self.payloads.plan(expr, self.types.payloads());
        for child in expr.children() {
            self.visit(child);
        }
    }

    fn find(&mut self, callee: &'t TypedExpr, key: CalleeKey) {
        if let Some(target) = self.callee.of(callee)
            && let Some((declared, result)) = target.scheme().signature()
            && declared.iter().any(|parameter| !parameter.is_concrete())
        {
            let scheme =
                Type::Function(ClosureKind::Fn, declared.to_vec(), Box::new(result.clone()));
            if ComparedViews::compares(target.scheme()) {
                self.comparisons.insert(key.clone());
            }
            self.found.insert(key, scheme);
        }
    }
}

pub struct ViewPlacement<'v> {
    signatures: &'v FxHashMap<CalleeKey, Type>,
    comparisons: &'v FxHashSet<CalleeKey>,
    receivers: &'v FxHashSet<BindingId>,
    payloads: &'v PayloadViews,
    viewed: ViewedValues<'v>,
    rows: &'v TextViews,
    placed: Vec<TextViewNode>,
}

impl ViewPlacement<'_> {
    pub fn place_in(&mut self, definition: &mut TypedDefinition) {
        self.place(&mut definition.value);
        self.placed
            .extend(StoredViews::new(self.rows).place_in_result(&mut definition.value));
    }

    pub fn place(&mut self, expr: &mut TypedExpr) {
        for child in expr.children_mut() {
            self.place(child);
            let views = BranchViews::new(&self.viewed, self.rows).place_at_result(child);
            self.placed.extend(views);
            self.placed
                .extend(StoredViews::new(self.rows).place_in_result(child));
        }
        let branches = BranchViews::new(&self.viewed, self.rows).place(expr);
        self.placed.extend(branches);
        self.placed
            .extend(StoredViews::new(self.rows).place_in_locals(expr));
        self.placed.extend(self.payloads.place(expr, self.rows));
        if Self::passes_text(expr) {
            self.place_call(expr);
        }
    }

    fn passes_text(expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Call(callee, _) => !TextContent(&callee.ty).is_ruled_out(),
            _ => true,
        }
    }

    fn place_call(&mut self, expr: &mut TypedExpr) {
        let tied = TiedViews::new(&self.viewed, self.rows);
        if let TypedExprKind::Call(callee, arguments) = &mut expr.kind
            && let Some(key) = CalleeKey::of(callee)
            && let Some(declared) = self.signatures.get(&key)
            && let Type::Function(_, parameters, _) = declared
            && let Some(views) = tied.planned(arguments, parameters)
        {
            views.place(declared, callee, arguments);
            let result = views.viewed_result(declared, &expr.ty);
            self.placed
                .extend(views.nodes().iter().map(|node| node.node().clone()));
            expr.ty = result;
        }
        self.place_at_meetings(expr);
        self.place_at_comparison(expr);
        self.place_at_assignment(expr);
    }

    fn place_at_assignment(&mut self, expr: &mut TypedExpr) {
        if let TypedExprKind::Assign(assignment) = &mut expr.kind {
            let queries: Vec<usize> = (assignment.path.steps().iter())
                .filter_map(AccessStep::map_key)
                .copied()
                .collect();
            let views = MeetingViews::new(self.rows);
            for query in queries {
                let placed = views.place_query(
                    &assignment.template.ty,
                    (query, &mut assignment.arguments[query]),
                );
                self.placed.extend(placed);
            }
        }
    }

    fn place_at_comparison(&mut self, expr: &mut TypedExpr) {
        if let TypedExprKind::Call(callee, arguments) = &mut expr.kind
            && CalleeKey::of(callee).is_some_and(|key| self.comparisons.contains(&key))
        {
            self.placed
                .extend(ComparedViews::new(self.rows).place(arguments));
        }
    }

    fn place_at_meetings(&mut self, expr: &mut TypedExpr) {
        let TypedExprKind::Call(callee, arguments) = &mut expr.kind else {
            return;
        };
        if matches!(callee.kind, TypedExprKind::Fn(_)) {
            return;
        }
        let declared = CalleeKey::of(callee).and_then(|key| self.signatures.get(&key));
        let parameters = match declared {
            Some(Type::Function(_, parameters, _)) => Some(parameters.as_slice()),
            _ if CalleeKey::of(callee).is_some() => Some(&[][..]),
            _ => None,
        };
        let receivers = CalleeKey::of(callee)
            .filter(|CalleeKey(binding)| self.receivers.contains(binding))
            .map_or(0, |_| 1);
        let placed = MeetingViews::new(self.rows).place((callee, parameters), receivers, arguments);
        self.placed.extend(placed);
    }

    pub fn register(&self, borrows: &mut TemplateBorrows, rust_types: &RustTypeTable) {
        for node in &self.placed {
            let scheme = Scheme::monomorphic(node.scheme().clone());
            borrows.register(
                TemplateName::Inline(node.template(), None),
                &scheme,
                rust_types,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use rustc_hash::FxHashSet;

    use super::ViewNodes;
    use crate::core::BindingId;
    use crate::ownership::text::text_program::rewritten_functions::RewrittenFunctions;
    use crate::ownership::text::text_view_node::TextViewNode;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

    struct ViewFixture {
        fixture: TypedProgramFixture,
    }

    impl ViewFixture {
        const VIEW: &str = "{&0}.as_str()";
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

        fn placed(&mut self, function: &str, parameters: &[&str]) -> Vec<TextViewNode> {
            let viewed = self.viewed(function, parameters);
            self.retype_to_views(&viewed);
            let nodes = ViewNodes::planned(
                self.program(),
                &Rc::new(RewrittenFunctions::of(self.program())),
            );
            let program = self.fixture.program_mut();
            let mut placement = nodes.placement(&viewed, program.declarations.types().text_views());
            for definition in program
                .modules
                .iter_mut()
                .flat_map(|module| &mut module.definitions)
            {
                placement.place(&mut definition.value);
            }
            placement.placed
        }

        fn retype_to_views(&mut self, viewed: &FxHashSet<BindingId>) {
            (self.fixture.program_mut().modules.iter_mut())
                .flat_map(|module| &mut module.definitions)
                .for_each(|definition| Self::retype_reads(&mut definition.value, viewed));
        }

        fn retype_reads(expr: &mut TypedExpr, viewed: &FxHashSet<BindingId>) {
            if matches!(&expr.kind, TypedExprKind::Leaf(TypedLeaf::Local(binding)) if viewed.contains(binding))
            {
                expr.ty = Type::str_ref();
            }
            for child in expr.children_mut() {
                Self::retype_reads(child, viewed);
            }
        }

        fn retyped_calls(&mut self, function: &str, parameters: &[&str]) -> usize {
            let before = Self::callee_types(self.program());
            self.placed(function, parameters);
            let after = Self::callee_types(self.program());
            before
                .iter()
                .zip(&after)
                .filter(|(old, new)| old != new)
                .count()
        }

        fn callee_types(program: &TypedProgram) -> Vec<Type> {
            let mut types = Vec::new();
            let mut waiting: Vec<_> = (program.modules.iter())
                .flat_map(|module| &module.definitions)
                .map(|definition| &definition.value)
                .collect();
            while let Some(expr) = waiting.pop() {
                if let TypedExprKind::Call(callee, _) = &expr.kind {
                    types.push(callee.ty.clone());
                }
                waiting.extend(expr.children());
            }
            types
        }

        fn templates(&mut self, function: &str, parameters: &[&str]) -> Vec<String> {
            (self.placed(function, parameters).iter())
                .map(|node| node.template().template.to_string())
                .collect()
        }

        fn placed_call_type(&mut self, function: &str, parameters: &[&str]) -> Type {
            let placed = self.placed(function, parameters);
            let template = placed.first().expect("one call takes a view").template();
            Self::callee_type_viewing(self.program(), &template.template)
                .expect("the viewed call stays")
        }

        fn callee_type_viewing(program: &TypedProgram, view: &str) -> Option<Type> {
            let mut waiting: Vec<_> = (program.modules.iter())
                .flat_map(|module| &module.definitions)
                .map(|definition| &definition.value)
                .collect();
            while let Some(expr) = waiting.pop() {
                if let TypedExprKind::Call(callee, arguments) = &expr.kind
                    && arguments
                        .iter()
                        .any(|argument| Self::is_view(&argument.value, view))
                {
                    return Some(callee.ty.clone());
                }
                waiting.extend(expr.children());
            }
            None
        }

        fn is_view(value: &TypedExpr, view: &str) -> bool {
            matches!(&value.kind, TypedExprKind::Call(callee, _)
                if matches!(&callee.kind, TypedExprKind::Leaf(TypedLeaf::Rust(template)) if &*template.template == view))
        }
    }

    const FRUIT: &str = "(defstruct fruit :name string)\n";

    #[test]
    fn a_lent_side_of_a_comparison_beside_a_viewed_parameter_takes_a_view() {
        let source = format!(
            "{FRUIT}(type before? (fn ((ref string) (ref fruit)) bool))
             (defn before? (name f) (< name (:name f)))"
        );
        let mut fixture = ViewFixture::new(&source);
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
        let mut fixture = ViewFixture::new(&source);
        assert_eq!(
            fixture.templates("named?", &["name"]),
            vec![ViewFixture::VIEW]
        );
    }

    #[test]
    fn an_option_of_lent_text_beside_a_viewed_parameter_takes_a_view_of_its_payload() {
        let mut fixture = ViewFixture::new(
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
        let mut fixture = ViewFixture::new(
            "(type count-in (where (a) (fn ((vec a) a) int)))
             (defn count-in (items item) (len items))
             (type count-names (fn ((ref string) (ref (vec string))) int))
             (defn count-names (name names) (count-in (collect (iter names)) name))",
        );
        assert!(fixture.templates("count-names", &["name"]).is_empty());
    }

    #[test]
    fn a_viewed_parameter_at_a_view_position_takes_no_view() {
        let mut fixture = ViewFixture::new(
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
        let mut fixture = ViewFixture::new(
            "(type tagged (where ((a display)) (fn ((ref a) a) string)))
             (defn tagged (x y) (str x y))
             (type label (fn ((ref string)) string))
             (defn label (name) (tagged name (str \"x\")))",
        );
        assert_eq!(fixture.retyped_calls("label", &["name"]), 0);
    }

    #[test]
    fn an_owned_side_of_an_ordering_beside_a_viewed_parameter_takes_a_view() {
        let mut fixture = ViewFixture::new(
            "(type before? (fn ((ref string) (ref string)) bool))
             (defn before? (name other) (< (clone name) other))",
        );
        assert_eq!(
            fixture.templates("before?", &["other"]),
            vec![ViewFixture::VIEW]
        );
    }

    #[test]
    fn an_owned_side_of_an_equality_beside_a_viewed_parameter_takes_no_view() {
        let mut fixture = ViewFixture::new(
            "(type same? (fn ((ref string) (ref string)) bool))
             (defn same? (name other) (= (clone name) other))",
        );
        assert!(fixture.templates("same?", &["other"]).is_empty());
    }

    #[test]
    fn an_owned_side_at_one_variable_whose_trait_pairs_owned_text_with_a_view_takes_a_view() {
        let mut fixture = ViewFixture::new(
            "(def same? (rust \"{&0} == {&1}\" (where ((a partial-eq)) (fn (a a) bool))))
             (type matches? (fn ((ref string) (ref string)) bool))
             (defn matches? (name other) (same? (clone name) other))",
        );
        assert_eq!(
            fixture.templates("matches?", &["other"]),
            vec![ViewFixture::VIEW]
        );
    }

    #[test]
    fn an_owned_place_lent_beside_a_viewed_parameter_takes_a_view() {
        let mut fixture = ViewFixture::new(
            "(type same? (where ((a eq)) (fn ((ref a) (ref a)) bool)))
             (defn same? (x y) (= x y))
             (type named? (fn ((ref string)) bool))
             (defn named? (name) (let (fig (str \"fig\")) (same? name fig)))",
        );
        assert_eq!(
            fixture.templates("named?", &["name"]),
            vec![ViewFixture::VIEW]
        );
    }
}
