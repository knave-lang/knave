mod construction_reading;
mod control_reading;
mod literal_holes;
mod value_reader;

use rustc_hash::{FxHashMap, FxHashSet};

use self::construction_reading::ConstructionReading;
use self::control_reading::ControlReading;
use self::literal_holes::LiteralHoles;
use self::value_reader::{ReadingState, ValueReader};
use super::constructed_types::ConstructedTypes;
use super::holes::{OpenTypes, TypeArgumentHoles, TypeHoles, TypeLinks};
use super::local_source::LocalSource;
use super::operations::OperationTypes;
use super::sought_number::SoughtNumber;
use super::stating_rules::StatingRules;
use crate::core::{BindingId, ClosureKind, Literal};
use crate::source::Span;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{
    TypedArgument, TypedAssignment, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
};

pub(super) struct TypeReading<'r, R> {
    state: ReadingState<'r, R>,
    literals: LiteralHoles,
}

impl<'r, R: StatingRules + 'r> ValueReader<'r> for TypeReading<'r, R> {
    type Rules = R;

    fn read(&mut self, expr: &TypedExpr) -> Type {
        match &expr.kind {
            TypedExprKind::Leaf(leaf) => self.leaf(leaf, expr),
            TypedExprKind::Fn(_) if !self.state.rules.closures_state_their_types() => {
                self.state.open.holes.hole()
            }
            TypedExprKind::Fn(closure) => {
                let stated = self.state.rules.stated_parameter_types(closure);
                self.closure(closure, stated)
            }
            TypedExprKind::Call(callee, arguments) => self.call(callee, arguments),
            TypedExprKind::Control(control) => ControlReading::new(self).read(expr, control),
            TypedExprKind::Struct(structure) => {
                ConstructionReading::new(self).structure(structure, &expr.ty)
            }
            TypedExprKind::Recur(_)
            | TypedExprKind::Try { .. }
            | TypedExprKind::Infer(_)
            | TypedExprKind::Borrow(..)
            | TypedExprKind::Deref(_)
            | TypedExprKind::Variant(..)
            | TypedExprKind::Assoc(..)
            | TypedExprKind::Assign(_)
            | TypedExprKind::TraitObject(..) => self.operation(expr),
        }
    }

    fn state(&mut self) -> &mut ReadingState<'r, R> {
        &mut self.state
    }
}

impl<'r, R: StatingRules> TypeReading<'r, R> {
    pub(super) fn new(rules: &'r R, span: Span) -> Self {
        Self {
            state: ReadingState {
                rules,
                constructed: ConstructedTypes::new(rules.program()),
                open: OpenTypes {
                    holes: TypeHoles::new(rules.program(), span),
                    links: TypeLinks::new(rules.program()),
                    type_arguments: TypeArgumentHoles::default(),
                },
                locals: FxHashMap::default(),
                rounds: Vec::new(),
            },
            literals: LiteralHoles::default(),
        }
    }

    pub(super) fn states(mut self, value: &TypedExpr, sought: SoughtNumber<'_>) -> bool {
        let number = self.state.open.holes.hole();
        let parameter = self
            .state
            .open
            .holes
            .opened(&sought.parameter_with(&number));
        let value = self.read(value);
        self.meet(&parameter, &value);
        self.state.open.links.follow(&mut self.state.open.holes);
        self.state.open.holes.is_filled(&number)
    }

    pub(super) fn states_every_part_of(mut self, value: &TypedExpr) -> bool {
        let read = self.read(value);
        self.state.open.links.follow(&mut self.state.open.holes);
        self.state.open.holes.is_filled(&read)
    }

    pub(super) fn literals_left_open(mut self, definition: &TypedExpr) -> Vec<Span> {
        self.definition(definition);
        self.literals.settle_with_defaults(&mut self.state.open)
    }

    pub(super) fn type_arguments_fixed_in(
        mut self,
        call: &TypedExpr,
    ) -> FxHashSet<(Span, GenericId)> {
        self.read(call);
        let open = &mut self.state.open;
        open.links.follow(&mut open.holes);
        open.type_arguments.filled(&open.holes)
    }

    fn definition(&mut self, definition: &TypedExpr) {
        let (TypedExprKind::Fn(function), Type::Function(_, parameters, result)) =
            (&definition.kind, &definition.ty)
        else {
            let read = self.read(definition);
            return self.meet(&definition.ty, &read);
        };
        let names = function.params.iter().map(|parameter| parameter.binding);
        self.state
            .locals
            .extend(names.zip(parameters.iter().cloned()));
        let given = ControlReading::new(self).looped_block(&function.body, parameters.clone());
        self.meet(result, &given);
    }

    fn operation(&mut self, expr: &TypedExpr) -> Type {
        match &expr.kind {
            TypedExprKind::Recur(arguments) => self.next_round(arguments),
            TypedExprKind::Try { value, .. } => self.carried_by(value),
            TypedExprKind::Borrow(_, value) | TypedExprKind::Deref(value) => self.read(value),
            TypedExprKind::Variant(..)
            | TypedExprKind::Assoc(..)
            | TypedExprKind::Assign(_)
            | TypedExprKind::TraitObject(..) => self.construction(expr),
            TypedExprKind::Infer(_)
            | TypedExprKind::Leaf(_)
            | TypedExprKind::Fn(_)
            | TypedExprKind::Call(..)
            | TypedExprKind::Control(_)
            | TypedExprKind::Struct(_) => expr.ty.clone(),
        }
    }

    fn construction(&mut self, expr: &TypedExpr) -> Type {
        match &expr.kind {
            TypedExprKind::Variant(variant, payloads, order) => {
                ConstructionReading::new(self).variant(*variant, &order.in_field_order(payloads))
            }
            TypedExprKind::Assoc(owner, path, value) => {
                let path = path.map_keys(|key| key);
                ConstructionReading::new(self).changed(owner, &path, value)
            }
            TypedExprKind::Assign(assignment) => {
                self.assignment(assignment);
                expr.ty.clone()
            }
            TypedExprKind::TraitObject(value, _) => {
                self.read(value);
                expr.ty.clone()
            }
            _ => expr.ty.clone(),
        }
    }

    fn assignment(&mut self, assignment: &TypedAssignment) {
        let path = assignment
            .path
            .map_keys(|key| &assignment.arguments[*key].value);
        let (place, value) = (&assignment.place().value, &assignment.value().value);
        ConstructionReading::new(self).changed(place, &path, value);
    }

    fn leaf(&mut self, leaf: &TypedLeaf, expr: &TypedExpr) -> Type {
        match leaf {
            TypedLeaf::Literal(Literal::Number(_)) => self.number_literal(expr),
            TypedLeaf::Literal(_) | TypedLeaf::MacroCode(_) => expr.ty.clone(),
            TypedLeaf::Local(local) => self.local(*local, &expr.ty),
            TypedLeaf::Global(global, _) => OperationTypes::new(self.state.rules).of_definition(
                *global,
                expr,
                &mut self.state.open,
            ),
            TypedLeaf::Rust(template) => {
                OperationTypes::<R>::of_template((template, &expr.ty), &mut self.state.open)
            }
        }
    }

    fn number_literal(&mut self, literal: &TypedExpr) -> Type {
        if self.state.rules.number_literal_states_its_type(literal) {
            return literal.ty.clone();
        }
        self.literals.hole_for(literal, &mut self.state.open.holes)
    }

    fn local(&mut self, local: BindingId, ty: &Type) -> Type {
        if let Some(read) = self.state.locals.get(&local) {
            return read.clone();
        }
        match self.state.rules.untyped_source(local) {
            Some(LocalSource::Value(value)) => {
                let read = self.read(value);
                self.state.locals.insert(local, read);
            }
            Some(LocalSource::Matched(matched, pattern)) => {
                let read = self.read(matched);
                self.name_parts(pattern, &read);
            }
            None => {
                let known = ty.clone();
                self.state.locals.insert(local, known);
            }
        }
        self.state.locals[&local].clone()
    }

    fn closure(&mut self, closure: &TypedLambda, stated: Vec<Option<&Type>>) -> Type {
        let parameters = self.parameters(closure, stated);
        let result = ControlReading::new(self).looped_block(&closure.body, parameters.clone());
        Type::Function(ClosureKind::Fn, parameters, Box::new(result))
    }

    fn parameters(&mut self, closure: &TypedLambda, stated: Vec<Option<&Type>>) -> Vec<Type> {
        let types: Vec<Type> = (stated.into_iter())
            .map(|stated| match stated {
                Some(stated) => stated.clone(),
                None => self.state.open.holes.hole(),
            })
            .collect();
        let bindings = closure.params.iter().map(|parameter| parameter.binding);
        self.state
            .locals
            .extend(bindings.zip(types.iter().cloned()));
        types
    }

    fn call(&mut self, callee: &TypedExpr, arguments: &[TypedArgument]) -> Type {
        let callee = self.callee(callee);
        let passed = self.read_each(arguments);
        let result = self.state.open.holes.hole();
        let called = Type::Function(ClosureKind::Fn, passed, Box::new(result.clone()));
        self.meet(&callee, &called);
        result
    }

    fn callee(&mut self, callee: &TypedExpr) -> Type {
        match &callee.kind {
            TypedExprKind::Fn(closure) => {
                let stated = self.state.rules.called_parameter_types(callee, closure);
                self.closure(closure, stated)
            }
            _ => self.read(callee),
        }
    }

    fn read_each(&mut self, arguments: &[TypedArgument]) -> Vec<Type> {
        (arguments.iter())
            .map(|argument| self.read(&argument.value))
            .collect()
    }

    fn next_round(&mut self, arguments: &[TypedArgument]) -> Type {
        let next = self.read_each(arguments);
        let parameters = self.state.rounds.last().cloned().unwrap_or_default();
        for (parameter, value) in parameters.iter().zip(&next) {
            self.meet(parameter, value);
        }
        self.state.open.holes.hole()
    }

    fn carried_by(&mut self, value: &TypedExpr) -> Type {
        let carrier = self.state.open.holes.opened(&value.ty);
        let read = self.read(value);
        self.meet(&carrier, &read);
        (carrier.parts().first()).map_or_else(
            || self.state.open.holes.hole(),
            |carried| (*carried).clone(),
        )
    }
}
