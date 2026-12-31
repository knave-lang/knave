use super::cancelled_negation::CancelledNegation;
use crate::core::{BindingId, FieldLabel, TemplateExpression, TemplateValue, UnpromotedCalls};
use crate::types::{
    ClauseChoice, DefinitionTable, PassedCall, TypedArgument, TypedBlock, TypedControl, TypedExpr,
    TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub struct RuntimeValues<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
    clauses: ClauseChoice<'p>,
}

impl<'p> RuntimeValues<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            definitions,
            clauses: ClauseChoice::new(program),
        }
    }

    pub fn include_borrowed(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Borrow(..) => self.is_no_constant(value),
            _ => self.include_temporary(value),
        }
    }

    pub fn include_temporary(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            _ if let Some(operand) = CancelledNegation::operand_left_by(value, &self.clauses) => {
                self.include_owned(operand)
            }
            _ if let Some(call) = PassedCall::of(value) => {
                self.computes(call, |text| self.is_built_by_a_text(text, call.arguments))
            }
            TypedExprKind::Try { .. } => true,
            TypedExprKind::Struct(built) => self.is_built_by_a_struct(built),
            TypedExprKind::Variant(..) | TypedExprKind::Assoc(..) => value
                .children()
                .into_iter()
                .any(|part| self.is_no_constant(part)),
            TypedExprKind::Control(control) => (value.let_block_value()).map_or_else(
                || self.is_built_by_control(control),
                |only| self.is_no_constant(only),
            ),
            _ => false,
        }
    }

    fn computes(&self, call: PassedCall, by_text: impl Fn(&TemplateExpression) -> bool) -> bool {
        let PassedCall { callee, arguments } = call;
        if self.is_a_trait_method(callee) || self.is_a_function(callee) {
            return true;
        }
        match self.definitions.called_template(callee) {
            Some(template) if template.lent.is_some() => self.any_is_no_constant(arguments),
            Some(_) => (self.clauses).read_selected_template(callee, false, |template| {
                (template.operation().expression()).is_ok_and(&by_text)
            }),
            None => self.is_built_by_an_undefined_callee(call),
        }
    }

    fn is_a_function(&self, callee: &TypedExpr) -> bool {
        (self.definitions.called_definition(callee))
            .is_some_and(|definition| matches!(definition.value.kind, TypedExprKind::Fn(_)))
    }

    fn is_a_trait_method(&self, callee: &TypedExpr) -> bool {
        let methods = self.program.declarations.traits().methods();
        matches!(&callee.kind, TypedExprKind::Leaf(TypedLeaf::Global(binding, _))
            if methods.get(binding).is_some())
    }

    fn is_built_by_a_text(&self, text: &TemplateExpression, arguments: &[TypedArgument]) -> bool {
        match text.placeholder() {
            Some(position) => (arguments.get(position))
                .is_some_and(|argument| self.include_temporary(&argument.value)),
            None => TemplateValue::of(text).is_built() && self.text_is_no_constant(text, arguments),
        }
    }

    fn text_is_no_constant(&self, text: &TemplateExpression, arguments: &[TypedArgument]) -> bool {
        TemplateValue::of(text).any_part(&|part| match part.placeholder() {
            Some(position) => (arguments.get(position))
                .is_some_and(|argument| self.is_no_constant(&argument.value)),
            None => UnpromotedCalls::include(part),
        })
    }

    fn is_built_by_an_undefined_callee(&self, call: PassedCall) -> bool {
        match &call.callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(_)) => true,
            TypedExprKind::Fn(lambda) => self.block_is_no_constant(&lambda.body),
            _ => self.any_is_no_constant(call.arguments),
        }
    }

    fn is_built_by_a_struct(&self, built: &TypedStructExpr) -> bool {
        match built {
            TypedStructExpr::New(_, fields) => self.any_field_is_no_constant(fields),
            TypedStructExpr::Update(structure, base, fields) => {
                self.any_field_is_no_constant(fields)
                    || (self.leaves_a_field_to_its_base(*structure, fields)
                        && self.is_no_constant(base))
            }
            TypedStructExpr::Field(owner, _) => self.include_owned(owner),
        }
    }

    fn include_owned(&self, value: &TypedExpr) -> bool {
        !value.ty.is_reference() && self.include_temporary(value)
    }

    fn any_field_is_no_constant(&self, fields: &[(FieldLabel, TypedExpr)]) -> bool {
        fields.iter().any(|(_, value)| self.is_no_constant(value))
    }

    fn leaves_a_field_to_its_base(
        &self,
        structure: BindingId,
        written: &[(FieldLabel, TypedExpr)],
    ) -> bool {
        (self.program.declarations.types().structs().get(structure))
            .is_some_and(|definition| definition.fields.len() > written.len())
    }

    fn is_built_by_control(&self, control: &TypedControl) -> bool {
        match control {
            TypedControl::Block(block) => self.block_is_no_constant(block),
            TypedControl::If(_, then, otherwise) => {
                self.is_no_constant(then) && self.is_no_constant(otherwise)
            }
            TypedControl::Match(matched) => {
                (matched.arms.iter()).all(|arm| self.block_is_no_constant(&arm.body))
            }
        }
    }

    fn any_is_no_constant(&self, arguments: &[TypedArgument]) -> bool {
        (arguments.iter()).any(|argument| self.is_no_constant(&argument.value))
    }

    fn block_is_no_constant(&self, block: &TypedBlock) -> bool {
        block.tail().is_some_and(|tail| self.is_no_constant(tail))
    }

    fn is_no_constant(&self, part: &TypedExpr) -> bool {
        match &part.kind {
            _ if let Some(call) = PassedCall::of(part) => {
                self.computes(call, |text| self.text_is_no_constant(text, call.arguments))
            }
            TypedExprKind::Leaf(leaf) => matches!(leaf, TypedLeaf::Local(_)),
            TypedExprKind::Borrow(_, inner)
            | TypedExprKind::Deref(inner)
            | TypedExprKind::Struct(TypedStructExpr::Field(inner, _)) => self.is_no_constant(inner),
            _ => self.include_temporary(part),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RuntimeValues;
    use crate::ownership::OwnershipChecker;
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::DefinitionTable;

    struct ValueFixture;

    impl ValueFixture {
        const DEFINITIONS: &str = "
            (defstruct point :x int :y int)
            (type seven (fn () int))
            (defn seven () 7)
            (def made (rust \"make()\" (fn () int)))
            (defstruct steps :go (fn (int) int))
            (deftrait described (describe (fn ((ref self)) string)))
            (impl described int (describe (self) (str (deref self))))
            (type half (fn (int) (option int)))
            (defn half (x) (if (even? x) (some (/ x 2)) none))
            (type negated-once (fn (int) int))
            (defn negated-once (x) (- 0 x))
            (def largest (rust \"<i64>::max_value()\" (fn () int)))
            (def refused (rust \"panic!()\" (fn () int)))
            (def wrapped (rust \"Wrapping({0})\" (fn (int) int)))
            (def ignored (rust \"1 + 2\" (fn (int) int)))
            (def name-of (rust \"{0}.name\" (fn (int) string)))
            (def negated (rust \"-{0}\" (fn (int) int)))
            (def same (rust \"{0}\" (where (t) (fn (t) t))))
            (type moved (fn (int) point))
            (defn moved (x) (->point :x x :y x))
            (type seen (fn ((ref point)) (ref point)))
            (defn seen (spot) spot)
            (defstruct mark :at point :size int)
            (defstruct switch :on bool)
            (type switched (fn (int) switch))
            (defn switched (x) (->switch :on (> x 1)))
            (type looked-at (fn ((ref bool)) (ref bool)))
            (defn looked-at (lit) lit)";

        fn includes(value: &str) -> bool {
            let source = format!(
                "{}\n(defn probed ()\n (local n (seven))\n (local f (fn () 1))\n (local spot (->point :x n :y 2))\n (local mark (->mark :at (moved n) :size n))\n (local xs (vec 1 2))\n (local spots (vec (moved n)))\n (local lit (> n 1))\n (local switch (switched n))\n (local lights (vec lit))\n (local held {value})\n (some n))\n(defn main ())",
                Self::DEFINITIONS
            );
            let mut fixture = TypedProgramFixture::new(&source);
            OwnershipChecker::record_regions(fixture.program_mut());
            let definitions = DefinitionTable::of(fixture.program());
            RuntimeValues::new(fixture.program(), &definitions)
                .include_temporary(fixture.last_let_value("probed"))
        }
    }

    #[test]
    fn includes_each_value_that_code_computes() {
        for value in [
            "(seven)",
            "(f)",
            "(str \"a\")",
            "(made)",
            "(describe n)",
            "(describe 1)",
            "(try (half n))",
            "(try (half 2))",
            "(negated n)",
            "(negated (seven))",
            "(wrapped n)",
            "(+ n 1)",
            "(vec 1 n)",
            "(->point :x 1 :y n)",
            "(->point :x (seven) :y 1)",
            "(->point :x (:x spot) :y 1)",
            "(->point :x (deref (ref n)) :y 1)",
            "(assoc spot :x 1)",
            "(assoc spot :x 1 :y n)",
            "(assoc mark :size 4)",
            "(:x (->point :x 1 :y n))",
            "(:x (assoc spot :x 1))",
            "(+ 1 (at xs 0))",
            "(+ (at xs n) (at xs 1))",
            "(+ 1 (at (vec 1 2) n))",
            "(+ 1 (:x (at spots 0)))",
            "(some (at xs 0))",
            "(some (deref (at xs 0)))",
            "(same (+ n 1))",
            "(+ 1 (same n))",
            "(assoc (vec 1 n) 0 7)",
            "(assoc (vec 1 2) 0 n)",
            "(some n)",
            "(some (->point :x 1 :y n))",
            "(if (> n 1) n (seven))",
            "(match n (1 (seven)) (_ n))",
            "(the int n)",
            "((:go (->steps :go negated-once)) n)",
            "(do (println 1) (seven))",
            "((fn (x) (println x) (+ x 1)) 1)",
            "(not lit)",
            "(not (not (not lit)))",
            "(not (not (identity (not lit))))",
            "(not (deref (ref (not (not lit)))))",
            "(not (not (> n 1)))",
            "(not (not (deref (ref (> n 1)))))",
            "(not (not (odd? n)))",
            "(not (not (:on (switched n))))",
            "(some (not (not lit)))",
        ] {
            assert!(ValueFixture::includes(value), "{value}");
        }
    }

    #[test]
    fn leaves_out_each_value_that_rust_may_make_a_constant() {
        for value in [
            "7",
            "n",
            "(+ 1 2)",
            "(negated 1)",
            "(wrapped 1)",
            "(ignored n)",
            "(->point :x 1 :y 2)",
            "(some 1)",
            "(assoc spot :x 1 :y 2)",
            "(assoc (->point :x 1 :y 2) :x 1)",
            "(assoc (moved n) :x 1 :y 2)",
            "(assoc (->point :x n :y n) :x 1 :y 2)",
            "(assoc (assoc spot :x 1) :x 1 :y 2)",
            "(assoc mark :at (assoc (:at mark) :x 1 :y 2) :size 4)",
            "(some (assoc spot :x 1 :y 2))",
            "(:x (assoc spot :x 1 :y 2))",
            "(+ 1 (:x (assoc spot :x 1 :y 2)))",
            "(+ 1 (at (vec 1 2) 0))",
            "(same 7)",
            "(assoc (vec 1 2) 0 7)",
            "(do (println 1) 7)",
            "(the int 5)",
            "(+ 1 (the int 5))",
            "(some (the int 5))",
            "(let (x (let (y 5) y)) x)",
            "(match n (_ 7))",
            "(match n (1 7) (_ n))",
            "(match n (1 7) (_ (refused)))",
            "(if (> n 1) 7 n)",
            "(if (> n 1) n 7)",
            "(if (> n 1) 7 (refused))",
            "(if (> n 1) (refused) 7)",
            "(largest)",
            "(vec 1 2)",
            "((fn (x) (println x) 7) 1)",
            "(not (not true))",
        ] {
            assert!(!ValueFixture::includes(value), "{value}");
        }
    }

    #[test]
    fn leaves_out_each_place() {
        for value in [
            "(name-of n)",
            "(at xs 0)",
            "(same n)",
            "(:x spot)",
            "(:x (seen spot))",
            "(not (not lit))",
            "(not (not (not (not lit))))",
            "(not (not (:on switch)))",
            "(not (not (at lights 0)))",
            "(not (not (looked-at lit)))",
            "(not (not (deref (looked-at lit))))",
            "(identity (not (not lit)))",
            "(not (identity (not lit)))",
            "(not (not (identity lit)))",
            "(not (deref (ref (not lit))))",
        ] {
            assert!(!ValueFixture::includes(value), "{value}");
        }
    }
}
