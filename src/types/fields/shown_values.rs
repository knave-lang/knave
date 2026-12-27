use super::program_templates::ProgramTemplates;
use crate::core::RustDrop;
use crate::types::call_order::ShownDrops;
use crate::types::destructors::Destructors;
use crate::types::ty::Type;
use crate::types::typed::{TypedControl, TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr};

pub(super) struct ShownValues<'p> {
    program: &'p TypedProgram,
    drops: ShownDrops<'p>,
    templates: ProgramTemplates<'p>,
}

impl<'p> ShownValues<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            drops: ShownDrops::new(program),
            templates: ProgramTemplates::new(program),
        }
    }

    pub(super) fn first_beside<'e>(
        &self,
        call: &'e TypedExpr,
        statement: &'e TypedExpr,
    ) -> Option<&'e TypedExpr> {
        (call.children().into_iter())
            .find_map(|part| self.first_held_by(part))
            .or_else(|| self.first_around(call, statement))
            .or_else(|| self.outlived_by_its_statement(call, statement))
    }

    fn program_may_show_a_drop(&self) -> bool {
        self.implements_a_destructor() || self.declares_a_rust_type_with_an_unstated_drop()
    }

    fn implements_a_destructor(&self) -> bool {
        let destructors = Destructors::new(self.program.declarations.traits());
        destructors.implementations().next().is_some()
    }

    fn declares_a_rust_type_with_an_unstated_drop(&self) -> bool {
        let bindings = &self.program.bindings;
        let rust_types = self.program.declarations.types().rust_types();
        (bindings.ids())
            .filter(|binding| {
                (rust_types.get(*binding))
                    .is_some_and(|rust_type| rust_type.drop == RustDrop::Unstated)
            })
            .filter_map(|binding| bindings.get(binding).kind().defining_module())
            .any(|module| !self.templates.is_a_prelude_module(module))
    }

    fn first_held_by<'e>(&self, expr: &'e TypedExpr) -> Option<&'e TypedExpr> {
        if matches!(expr.kind, TypedExprKind::Fn(_)) {
            return None;
        }
        (self.makes_a_shown_value(expr).then_some(expr))
            .or_else(|| (expr.children().into_iter()).find_map(|child| self.first_held_by(child)))
    }

    fn first_around<'e>(&self, call: &TypedExpr, expr: &'e TypedExpr) -> Option<&'e TypedExpr> {
        if std::ptr::eq(call, expr) {
            return None;
        }
        (self.makes_a_shown_value(expr).then_some(expr)).or_else(|| {
            (expr.children().into_iter())
                .filter(|child| !Self::starts_a_statement(expr, child))
                .find_map(|child| self.first_around(call, child))
        })
    }

    fn outlived_by_its_statement<'e>(
        &self,
        call: &'e TypedExpr,
        statement: &TypedExpr,
    ) -> Option<&'e TypedExpr> {
        let is_an_operand = !std::ptr::eq(call, statement);
        (is_an_operand && self.templates.make_an_unnamed_value(call)).then_some(call)
    }

    pub(super) fn starts_a_statement(parent: &TypedExpr, child: &TypedExpr) -> bool {
        match &parent.kind {
            TypedExprKind::Fn(_) | TypedExprKind::Control(TypedControl::Block(_)) => true,
            TypedExprKind::Control(TypedControl::If(tested, ..)) => !std::ptr::eq(&**tested, child),
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                !std::ptr::eq(&*matched.value, child)
            }
            _ => false,
        }
    }

    fn makes_a_shown_value(&self, expr: &TypedExpr) -> bool {
        self.program_may_show_a_drop() && !Self::names_a_value(expr) && self.drops_what_shows(expr)
            || self.templates.make_an_unnamed_value(expr)
    }

    fn names_a_value(expr: &TypedExpr) -> bool {
        expr.is_place()
            || matches!(
                expr.kind,
                TypedExprKind::Fn(_)
                    | TypedExprKind::Deref(_)
                    | TypedExprKind::Struct(TypedStructExpr::Field(..))
            )
    }

    fn drops_what_shows(&self, expr: &TypedExpr) -> bool {
        match (&expr.ty, &expr.kind) {
            (Type::Function(..), kind) => !matches!(kind, TypedExprKind::Leaf(_)),
            (ty, _) => self.drops.may_show(ty),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ShownValues;
    use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};
    use crate::types::{PassedCall, TypedProgramFixture};

    struct ShownFixture;

    impl ShownFixture {
        const CHANGES: [&'static str; 5] = ["add!", "call!", "take!", "remove!", "add-hidden!"];
        const FUNCTIONS: &'static str = "(def add! (rust \"{0}.splice(0..0, [{1}, {2}]).count() as i64\" (fn ((mut (vec int)) int int) int)))\n(def call! (rust \"{0}.push({1}() + {2})\" (fn ((mut (vec int)) (fn-mut () int) int) unit)))\n(def remove! (rust \"{0}.remove({1} as usize)\" (fn ((mut (vec int)) int) int)))\n(def add-hidden! (rust \"{0}.len() as i64 + make_guard({1}).id\" (fn ((mut (vec int)) int) int)))\n(def hidden-id (rust \"make_guard(8).id\" int))\n(defn one () 1)\n(type keeper (fn (int) _))\n(defn keeper (n) (fn () n))\n";
        const DESTRUCTOR: &'static str = "(defstruct guard :id int)\n(impl destructor guard (drop (g) (println (:id g))))\n(defn made (n) (->guard n))\n(defstruct collar :tag guard)\n(defn collared (n) (->collar (made n)))\n(def id-of-a-clone (rust \"{0}.clone().id\" (fn ((ref guard)) int)))\n(def take! (rust \"{0}.remove({1} as usize)\" (fn ((mut (vec guard)) int) guard)))\n(type probe (fn ((ref guard)) unit))\n(defn probe (lent)\n  (local v (vec 1))\n  (local g (made 1))\n  (local gs (vec (made 1)))\n";
        const NO_DESTRUCTOR: &'static str = "(defn probe ()\n  (local v (vec 1))\n";
        const RUST_TYPE: &'static str = "(deftype timer (rust \"std::time::Instant\"))\n(def now (rust \"std::time::Instant::now()\" (fn () timer)))\n(def age-of (rust \"age_of({0})\" (fn ((ref timer)) int)))\n";

        fn shown_beside_a_change_in(statement: &str) -> Option<String> {
            Self::shown_in(Self::DESTRUCTOR, statement)
        }

        fn shown_in(definitions: &str, statement: &str) -> Option<String> {
            let source = format!(
                "{}{definitions}  (local r {statement})\n  (do))\n",
                Self::FUNCTIONS
            );
            let fixture = TypedProgramFixture::new(&source);
            let program = fixture.program();
            let value = fixture.last_let_value("probe");
            let (statement, call) =
                Self::change_in(program, value, value).expect("a changing call");
            ShownValues::new(program)
                .first_beside(call, statement)
                .map(|value| source[value.span.range()].to_string())
        }

        fn change_in<'e>(
            program: &TypedProgram,
            statement: &'e TypedExpr,
            expr: &'e TypedExpr,
        ) -> Option<(&'e TypedExpr, &'e TypedExpr)> {
            if PassedCall::of(expr).is_some_and(|call| Self::is_a_change(program, call.callee)) {
                return Some((statement, expr));
            }
            (expr.children().into_iter()).find_map(|child| {
                let starts_a_statement = ShownValues::starts_a_statement(expr, child);
                Self::change_in(
                    program,
                    if starts_a_statement { child } else { statement },
                    child,
                )
            })
        }

        fn is_a_change(program: &TypedProgram, callee: &TypedExpr) -> bool {
            matches!(callee.kind, TypedExprKind::Leaf(TypedLeaf::Global(binding, _))
                if Self::CHANGES.contains(&program.bindings.get(binding).name()))
        }
    }

    #[test]
    fn a_new_value_in_an_argument_shows_its_drop() {
        for argument in [
            "(:id (made 1))",
            "(do (local h (made 1)) (:id h))",
            "(+ 1 (:id (made 1)))",
        ] {
            let shown = ShownFixture::shown_beside_a_change_in(&format!("(add! v {argument} 2)"));
            assert_eq!(shown.as_deref(), Some("(made 1)"), "{argument}");
        }
    }

    #[test]
    fn a_field_of_a_new_value_shows_the_drop_of_that_value() {
        let shown = ShownFixture::shown_beside_a_change_in("(add! v (:id (:tag (collared 1))) 2)");
        assert_eq!(shown.as_deref(), Some("(collared 1)"));
    }

    #[test]
    fn a_new_value_around_the_call_shows_its_drop() {
        for statement in [
            "(+ (:id (made 1)) (add! v 1 2))",
            "(+ (add! v 1 2) (:id (made 1)))",
            "(if (= (add! v 1 2) (:id (made 1))) 1 2)",
            "(match (+ (add! v 1 2) (:id (made 1))) (1 1) (_ 2))",
        ] {
            let shown = ShownFixture::shown_beside_a_change_in(statement);
            assert_eq!(shown.as_deref(), Some("(made 1)"), "{statement}");
        }
    }

    #[test]
    fn a_new_value_of_another_statement_leaves_the_call_alone() {
        for statement in [
            "(do (println (:id (made 1))) (add! v 1 2))",
            "(if (= 1 (:id (made 1))) (add! v 1 2) 3)",
            "(match (:id (made 1)) (1 (add! v 1 2)) (_ 3))",
            "(call! v (fn () (:id (made 1))) 2)",
        ] {
            let shown = ShownFixture::shown_beside_a_change_in(statement);
            assert_eq!(shown, None, "{statement}");
        }
    }

    #[test]
    fn a_value_that_the_program_names_makes_nothing_new() {
        for statement in [
            "(add! v (:id g) 2)",
            "(add! v (:id lent) 2)",
            "(add! v (:id (deref lent)) 2)",
            "(add! v (:id (at gs 0)) 2)",
            "(call! v one 2)",
            "((fn (n) n) (remove! v 0))",
        ] {
            let shown = ShownFixture::shown_beside_a_change_in(statement);
            assert_eq!(shown, None, "{statement}");
        }
    }

    #[test]
    fn the_result_of_the_call_is_not_held_by_it() {
        assert_eq!(ShownFixture::shown_beside_a_change_in("(take! gs 0)"), None);
    }

    #[test]
    fn a_closure_that_a_call_returns_may_show_its_drop() {
        let shown = ShownFixture::shown_beside_a_change_in("(add! v ((keeper 1)) 2)");
        assert_eq!(shown.as_deref(), Some("(keeper 1)"));
    }

    #[test]
    fn a_template_that_makes_a_value_in_its_own_text_may_show_its_drop() {
        for hidden in [
            "(id-of-a-clone g)",
            "hidden-id",
            "((rust \"make_guard(8).id\" (fn () int)))",
        ] {
            let shown = ShownFixture::shown_beside_a_change_in(&format!("(add! v {hidden} 2)"));
            assert_eq!(shown.as_deref(), Some(hidden));
        }
    }

    #[test]
    fn a_change_that_makes_a_value_in_its_own_text_may_show_its_drop_as_an_operand() {
        let shown = ShownFixture::shown_beside_a_change_in("(+ (add-hidden! v 1) 3)");
        assert_eq!(shown.as_deref(), Some("(add-hidden! v 1)"));
        assert_eq!(
            ShownFixture::shown_beside_a_change_in("(add-hidden! v 1)"),
            None
        );
    }

    #[test]
    fn a_program_with_no_destructor_shows_no_drop() {
        for argument in [
            "((keeper 1))",
            "(sum (map (iter (vec 1)) (fn (n) (+ n 1))))",
        ] {
            let shown = ShownFixture::shown_in(
                ShownFixture::NO_DESTRUCTOR,
                &format!("(add! v {argument} 2)"),
            );
            assert_eq!(shown, None, "{argument}");
        }
    }

    #[test]
    fn a_template_may_hold_a_destructor_that_the_program_does_not_declare() {
        let shown = ShownFixture::shown_in(ShownFixture::NO_DESTRUCTOR, "(add! v hidden-id 2)");
        assert_eq!(shown.as_deref(), Some("hidden-id"));
    }

    #[test]
    fn a_new_value_of_a_rust_type_with_an_unstated_drop_shows_it() {
        let definitions = [ShownFixture::RUST_TYPE, ShownFixture::NO_DESTRUCTOR].concat();
        let shown = ShownFixture::shown_in(&definitions, "(add! v (age-of (now)) 2)");
        assert_eq!(shown.as_deref(), Some("(now)"));
    }
}
