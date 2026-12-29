use rustc_hash::FxHashMap;

use super::closure_reach::ClosureReach;
use super::declared_payloads::DeclaredPayloads;
use super::declared_places::DeclaredPlaces;
use super::function_types::FunctionTypes;
use super::function_values::FunctionValues;
use super::generic_callees::GenericCallees;
use super::open_functions::OpenFunctions;
use super::open_instantiation::OpenInstantiation;
use super::place::Place;
use super::plan::EmitPlan;
use super::untyped_values::UntypedValues;
use super::written_types::WrittenTypes;
use crate::core::{BindingId, FieldLabel};
use crate::source::Span;
use crate::types::{
    Borrow, PassedCall, Type, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem, TypedControl,
    TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub(super) struct TypeArgumentSearch<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    functions: &'a OpenFunctions,
    untyped: UntypedValues<'a>,
    declared: DeclaredPlaces<'a>,
    written: WrittenTypes<'a>,
    closure_reach: ClosureReach<'a>,
    function_types: FunctionTypes,
    loop_parameters: Vec<Place>,
    open_functions: FxHashMap<Span, OpenInstantiation>,
}

impl<'a> TypeArgumentSearch<'a> {
    pub(super) fn new(program: &'a TypedProgram, callees: &'a GenericCallees<'a>) -> Self {
        let plan = callees.plan();
        Self {
            program,
            plan,
            functions: callees.open_functions(),
            untyped: UntypedValues::new(plan),
            declared: DeclaredPlaces::new(program, plan),
            written: WrittenTypes::new(program),
            closure_reach: ClosureReach::new(plan),
            function_types: FunctionTypes::Inferred,
            loop_parameters: Vec::new(),
            open_functions: FxHashMap::default(),
        }
    }

    pub(super) fn open_functions_in(
        mut self,
        value: &TypedExpr,
    ) -> FxHashMap<Span, OpenInstantiation> {
        self.definition(value);
        self.open_functions
    }

    fn definition(&mut self, value: &TypedExpr) {
        if let TypedExprKind::Fn(lambda) = &value.kind
            && !FunctionValues::new(self.plan).arise_in(lambda)
        {
            self.function_types = FunctionTypes::Spelled;
        }
        match &value.kind {
            TypedExprKind::Fn(lambda) => {
                let parameters = self.written.of_declared_parameters(lambda);
                self.lambda(lambda, parameters, Self::result_of(value));
            }
            _ => self.expr(value, Place::Stated),
        }
    }

    fn result_of(function: &TypedExpr) -> Place {
        match &function.ty {
            Type::Function(_, _, result) if result.holds_function() => Place::Opaque,
            _ => Place::Stated,
        }
    }

    fn expr(&mut self, expr: &TypedExpr, place: Place) {
        match &expr.kind {
            TypedExprKind::Leaf(_) => self.function(expr, place, &[]),
            TypedExprKind::Fn(lambda) => {
                let parameters = self.written.of_closure_parameters(lambda);
                self.lambda(lambda, parameters, place);
            }
            TypedExprKind::Control(control) => self.control(control, place),
            TypedExprKind::Struct(structure) => self.structure(structure),
            _ => self.parts(expr, place),
        }
    }

    fn parts(&mut self, expr: &TypedExpr, place: Place) {
        match &expr.kind {
            TypedExprKind::Variant(binding, payloads, order) => {
                let declared = DeclaredPayloads::of_variant(self.program, *binding);
                self.payloads(&declared, &order.in_field_order(payloads));
            }
            TypedExprKind::Borrow(_, value) => {
                let place = self.behind_a_borrow(value, place);
                self.expr(value, place);
            }
            TypedExprKind::Recur(arguments) => self.next_round(arguments),
            _ if let Some(call) = PassedCall::of(expr) => self.call(expr, &call, place),
            _ => self.open(expr.children()),
        }
    }

    fn next_round(&mut self, arguments: &[TypedArgument]) {
        let places = self.loop_parameters.clone();
        for (argument, place) in arguments.iter().zip(places) {
            self.argument(argument, place);
        }
    }

    fn open(&mut self, values: Vec<&TypedExpr>) {
        for value in values {
            self.expr(value, Place::Open);
        }
    }

    fn function(&mut self, named: &TypedExpr, place: Place, arguments: &[TypedArgument]) {
        let TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) = named.kind else {
            return;
        };
        let Some(function) = self.functions.get(binding) else {
            return;
        };
        let states_result = match place {
            Place::Stated => true,
            Place::Coerced => !function.are_the_whole_result(),
            Place::Opaque => !function.hold_a_function(&named.ty),
            Place::Open => false,
        };
        let is_untyped = |value: &TypedExpr| self.untyped.include(value);
        let open = if states_result {
            function.open_beside_a_stated_result(arguments, is_untyped)
        } else {
            function.open_beside_an_open_result(arguments, is_untyped)
        };
        if !open.is_empty() {
            let open = OpenInstantiation::new(function.clone(), open, self.function_types);
            self.open_functions.insert(named.span, open);
        }
    }

    fn lambda(&mut self, lambda: &TypedLambda, parameters: Vec<Place>, result: Place) {
        self.declared.declare_parameters(lambda, &parameters);
        let outer = std::mem::replace(&mut self.loop_parameters, parameters);
        self.block(&lambda.body, result);
        self.loop_parameters = outer;
    }

    fn behind_a_borrow(&self, value: &TypedExpr, place: Place) -> Place {
        let types = self.program.declarations.types();
        place.behind_a_borrow_of(&value.ty, types.rust_types())
    }

    fn call(&mut self, expr: &TypedExpr, call: &PassedCall, place: Place) {
        match &call.callee.kind {
            TypedExprKind::Leaf(_) => self.function(call.callee, place, call.arguments),
            TypedExprKind::Fn(closure) => {
                let parameters = self.written.of_called_literal(call.callee, closure);
                self.lambda(closure, parameters, Place::Open);
            }
            _ => self.expr(call.callee, Place::Open),
        }
        let is_assignment = matches!(expr.kind, TypedExprKind::Assign(_));
        for (position, argument) in call.arguments.iter().enumerate() {
            let place = if is_assignment && position == 1 {
                self.declared.of_assigned(&call.arguments[0].value)
            } else {
                self.declared.of_parameter(call.callee, position)
            };
            self.argument(argument, place);
        }
    }

    fn argument(&mut self, argument: &TypedArgument, place: Place) {
        let place = match argument.borrow {
            Borrow::Shared | Borrow::Mutable => self.behind_a_borrow(&argument.value, place),
            _ => place,
        };
        self.expr(&argument.value, place);
    }

    fn control(&mut self, control: &TypedControl, place: Place) {
        match control {
            TypedControl::Block(block) => self.block(block, place),
            TypedControl::If(test, then, otherwise) => {
                self.expr(test, Place::Stated);
                self.expr(then, place);
                self.expr(otherwise, place);
            }
            TypedControl::Match(matched) => {
                let function_types = if self.closure_reach.misses_the_parts_of(matched) {
                    FunctionTypes::Spelled
                } else {
                    self.function_types
                };
                self.expr_with_function_types(function_types, &matched.value, Place::Open);
                for arm in &matched.arms {
                    self.block(&arm.body, place);
                }
            }
        }
    }

    fn block(&mut self, block: &TypedBlock, place: Place) {
        let tail = block.items.len().saturating_sub(1);
        for (position, item) in block.items.iter().enumerate() {
            match item {
                TypedBodyItem::Let(binder, value) => {
                    self.binding(binder, value, &block.items[position + 1..])
                }
                TypedBodyItem::Expr(value) if position == tail => self.expr(value, place),
                TypedBodyItem::Expr(value) => self.expr(value, Place::Open),
            }
        }
    }

    fn binding(&mut self, binder: &TypedBinder, value: &TypedExpr, later: &[TypedBodyItem]) {
        self.declared.declare_local(binder, value);
        let place = self.declared.of_let(binder, value);
        let spells = place == Place::Open
            && value.holds_written_type()
            && self.closure_reach.misses(binder.binding, later);
        let function_types = if spells {
            FunctionTypes::Spelled
        } else {
            self.function_types
        };
        self.expr_with_function_types(
            function_types,
            value.let_block_value().unwrap_or(value),
            place,
        );
    }

    fn expr_with_function_types(
        &mut self,
        function_types: FunctionTypes,
        expr: &TypedExpr,
        place: Place,
    ) {
        let outer = std::mem::replace(&mut self.function_types, function_types);
        self.expr(expr, place);
        self.function_types = outer;
    }

    fn structure(&mut self, structure: &TypedStructExpr) {
        match structure {
            TypedStructExpr::New(binding, fields) => self.fields(*binding, fields),
            TypedStructExpr::Update(binding, base, fields) => {
                self.expr(base, Place::Open);
                self.fields(*binding, fields);
            }
            TypedStructExpr::Field(owner, _) => self.expr(owner, Place::Open),
        }
    }

    fn fields(&mut self, structure: BindingId, fields: &[(FieldLabel, TypedExpr)]) {
        let declared = DeclaredPayloads::of_struct(self.program, structure, fields);
        let values: Vec<&TypedExpr> = fields.iter().map(|(_, value)| value).collect();
        self.payloads(&declared, &values);
    }

    fn payloads(&mut self, declared: &DeclaredPayloads, values: &[&TypedExpr]) {
        for (value, declared) in values.iter().zip(declared.types()) {
            self.expr(value, Place::of_declared(declared));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TypeArgumentSearch;
    use crate::emit::generic_callees::GenericCallees;
    use crate::emit::test_program::TestProgram;

    struct SearchFixture {
        program: TestProgram,
    }

    impl SearchFixture {
        const SOURCE: &str = "
            (type port (where ((a number)) (fn () a)))
            (defn port () 80)
            (deftrait shape (area (fn ((ref self)) float)))
            (defn change-beside-a-text ()
              (local held (fn () (fn ((s (ref string)) (x float)) (set! x (port)) (println x))))
              held)
            (defn change-beside-a-boxed-trait ()
              (local held (fn () (fn ((s (ref (box shape))) (x float)) (set! x (port)) (println x))))
              held)
            (defn function-beside-a-text ()
              (local held (fn () (fn ((s (ref string)) (show (fn (float) unit))) (show (port)))))
              held)
            (defn function-beside-a-boxed-trait ()
              (local held (fn () (fn ((s (ref (box shape))) (show (fn (float) unit))) (show (port)))))
              held)
            (defn round-beside-a-text ()
              (local held (fn () (fn ((s (ref string)) (x float)) (if (> x 1.0) x (recur s (port))))))
              held)
            (defn round-beside-a-boxed-trait ()
              (local held (fn () (fn ((s (ref (box shape))) (x float)) (if (> x 1.0) x (recur s (port))))))
              held)
            (defn call-in-place ()
              (local held (fn (b) ((fn ((s (ref (box shape))) (x float)) (println x)) (ref (the (box shape) b)) (port))))
              held)
            (defn call-in-place-with-a-try ()
              (local held
                (fn (b)
                  ((fn ((s (ref (box shape))) (x float)) (println (try (some x))) (some x))
                    (ref (the (box shape) b))
                    (port))))
              held)
            (defn main () (println (the u8 (port))))";

        fn new() -> Self {
            Self {
                program: TestProgram::new(Self::SOURCE),
            }
        }

        fn writes_an_argument(&self, function: &str) -> bool {
            let plan = self.program.plan();
            let program = self.program.program();
            let callees = GenericCallees::new(program, &plan);
            let search = TypeArgumentSearch::new(program, &callees);
            let closure = self.program.last_let_value(function);
            !search.open_functions_in(closure).is_empty()
        }

        fn assert_only_a_boxed_trait_leaves_types_out(&self, place: &str) {
            assert!(!self.writes_an_argument(&format!("{place}-beside-a-text")));
            assert!(self.writes_an_argument(&format!("{place}-beside-a-boxed-trait")));
        }
    }

    #[test]
    fn an_untyped_parameter_states_no_type_for_a_value_that_it_stores() {
        SearchFixture::new().assert_only_a_boxed_trait_leaves_types_out("change");
    }

    #[test]
    fn an_untyped_function_parameter_states_no_type_for_its_argument() {
        SearchFixture::new().assert_only_a_boxed_trait_leaves_types_out("function");
    }

    #[test]
    fn an_untyped_parameter_states_no_type_for_its_next_value() {
        SearchFixture::new().assert_only_a_boxed_trait_leaves_types_out("round");
    }

    #[test]
    fn a_closure_called_in_place_states_its_types_unless_it_holds_a_try() {
        let fixture = SearchFixture::new();
        assert!(!fixture.writes_an_argument("call-in-place"));
        assert!(fixture.writes_an_argument("call-in-place-with-a-try"));
    }
}
