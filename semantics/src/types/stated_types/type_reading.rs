use rustc_hash::FxHashMap;

use super::constructed_types::ConstructedTypes;
use super::local_source::LocalSource;
use super::operation_types::OperationTypes;
use super::pattern_names::PatternNames;
use super::sought_number::SoughtNumber;
use super::stating_rules::StatingRules;
use super::type_holes::TypeHoles;
use super::type_opening::TypeOpening;
use crate::core::{BindingId, ClosureKind, FieldLabel, Literal};
use crate::source::Span;
use crate::types::ty::Type;
use crate::types::typed::{
    TypedArgument, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind,
    TypedLambda, TypedLeaf, TypedPattern, TypedStructExpr,
};

pub(super) struct TypeReading<'r, R> {
    rules: &'r R,
    constructed: ConstructedTypes<'r>,
    holes: TypeHoles,
    locals: FxHashMap<BindingId, Type>,
    rounds: Vec<Vec<Type>>,
}

impl<'r, R: StatingRules> TypeReading<'r, R> {
    pub(super) fn new(rules: &'r R, span: Span) -> Self {
        Self {
            rules,
            constructed: ConstructedTypes::new(rules.program()),
            holes: TypeHoles::new(span),
            locals: FxHashMap::default(),
            rounds: Vec::new(),
        }
    }

    pub(super) fn states(mut self, value: &TypedExpr, sought: SoughtNumber<'_>) -> bool {
        let mut opening = TypeOpening::of_numbers();
        let parameter = opening.open(sought.parameter(), &mut self.holes);
        let number = opening.open(&sought.number(), &mut self.holes);
        let value = self.read(value);
        self.holes.meet(&parameter, &value);
        self.holes.is_filled(&number)
    }

    fn read(&mut self, expr: &TypedExpr) -> Type {
        match &expr.kind {
            TypedExprKind::Leaf(leaf) => self.leaf(leaf, &expr.ty),
            TypedExprKind::Fn(closure) => self.closure(closure),
            TypedExprKind::Call(callee, arguments) => self.call(callee, arguments),
            TypedExprKind::Control(control) => self.control(control, &expr.ty),
            TypedExprKind::Struct(structure) => self.structure(structure, &expr.ty),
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

    fn operation(&mut self, expr: &TypedExpr) -> Type {
        match &expr.kind {
            TypedExprKind::Recur(arguments) => self.next_round(arguments),
            TypedExprKind::Try { value, .. } => self.carried_by(value),
            TypedExprKind::Borrow(_, value) | TypedExprKind::Deref(value) => self.read(value),
            TypedExprKind::Variant(variant, payloads, order) => {
                self.variant(*variant, &order.in_field_order(payloads))
            }
            TypedExprKind::Assoc(owner, _, value) => self.changed(owner, value),
            TypedExprKind::Assign(assignment) => {
                self.call(&assignment.template, &assignment.arguments)
            }
            TypedExprKind::Infer(_)
            | TypedExprKind::TraitObject(..)
            | TypedExprKind::Leaf(_)
            | TypedExprKind::Fn(_)
            | TypedExprKind::Call(..)
            | TypedExprKind::Control(_)
            | TypedExprKind::Struct(_) => expr.ty.clone(),
        }
    }

    fn leaf(&mut self, leaf: &TypedLeaf, ty: &Type) -> Type {
        match leaf {
            TypedLeaf::Literal(Literal::Number(_))
                if !self.rules.number_literals_state_their_type() =>
            {
                self.holes.hole()
            }
            TypedLeaf::Literal(_) => ty.clone(),
            TypedLeaf::Local(local) => self.local(*local, ty),
            TypedLeaf::Global(global, _) => {
                OperationTypes::new(self.rules).of_definition((*global, ty), &mut self.holes)
            }
            TypedLeaf::Rust(template) => {
                OperationTypes::<R>::of_template((template, ty), &mut self.holes)
            }
        }
    }

    fn local(&mut self, local: BindingId, ty: &Type) -> Type {
        if let Some(read) = self.locals.get(&local) {
            return read.clone();
        }
        match self.rules.untyped_source(local) {
            Some(LocalSource::Value(value)) => {
                let read = self.read(value);
                self.locals.insert(local, read);
            }
            Some(LocalSource::Matched(matched, pattern)) => {
                let read = self.read(matched);
                self.name_parts(pattern, &read);
            }
            None => {
                let known = ty.clone();
                self.locals.insert(local, known);
            }
        }
        self.locals[&local].clone()
    }

    fn closure(&mut self, closure: &TypedLambda) -> Type {
        let parameters = self.parameters(closure);
        self.rounds.push(parameters.clone());
        let result = self.block(&closure.body);
        self.rounds.pop();
        Type::Function(ClosureKind::Fn, parameters, Box::new(result))
    }

    fn parameters(&mut self, closure: &TypedLambda) -> Vec<Type> {
        let stated = self.rules.stated_parameter_types(closure);
        let types: Vec<Type> = (stated.into_iter())
            .map(|stated| match stated {
                Some(stated) => stated.clone(),
                None => self.holes.hole(),
            })
            .collect();
        let bindings = closure.params.iter().map(|parameter| parameter.binding);
        self.locals.extend(bindings.zip(types.iter().cloned()));
        types
    }

    fn call(&mut self, callee: &TypedExpr, arguments: &[TypedArgument]) -> Type {
        let callee = self.read(callee);
        let passed = self.read_each(arguments);
        let result = self.holes.hole();
        let called = Type::Function(ClosureKind::Fn, passed, Box::new(result.clone()));
        self.holes.meet(&callee, &called);
        result
    }

    fn read_each(&mut self, arguments: &[TypedArgument]) -> Vec<Type> {
        (arguments.iter())
            .map(|argument| self.read(&argument.value))
            .collect()
    }

    fn next_round(&mut self, arguments: &[TypedArgument]) -> Type {
        let next = self.read_each(arguments);
        let parameters = self.rounds.last().cloned().unwrap_or_default();
        for (parameter, value) in parameters.iter().zip(&next) {
            self.holes.meet(parameter, value);
        }
        self.holes.hole()
    }

    fn carried_by(&mut self, value: &TypedExpr) -> Type {
        let carrier = TypeOpening::of_numbers().open(&value.ty, &mut self.holes);
        let read = self.read(value);
        self.holes.meet(&carrier, &read);
        (carrier.parts().first()).map_or_else(|| self.holes.hole(), |carried| (*carried).clone())
    }

    fn control(&mut self, control: &TypedControl, ty: &Type) -> Type {
        match control {
            TypedControl::Block(block) => self.block(block),
            TypedControl::If(test, then, otherwise) => {
                self.read(test);
                let then = self.read(then);
                let otherwise = self.read(otherwise);
                self.holes.meet(&then, &otherwise);
                then
            }
            TypedControl::Match(matched) => {
                let value = self.read(&matched.value);
                let result = TypeOpening::of_numbers().open(ty, &mut self.holes);
                for arm in &matched.arms {
                    self.name_parts(&arm.pattern, &value);
                    let given = self.block(&arm.body);
                    self.holes.meet(&result, &given);
                }
                result
            }
        }
    }

    fn block(&mut self, block: &TypedBlock) -> Type {
        let mut last = Type::unit();
        for item in &block.items {
            last = match item {
                TypedBodyItem::Let(binder, value) => self.binding(binder, value),
                TypedBodyItem::Expr(value) => self.read(value),
            };
        }
        last
    }

    fn binding(&mut self, binder: &TypedBinder, value: &TypedExpr) -> Type {
        let read = self.read(value);
        let bound = if self.rules.let_states_its_type(binder, value) {
            let stated = binder.ty.clone();
            self.holes.meet(&stated, &read);
            stated
        } else {
            read
        };
        self.locals.insert(binder.binding, bound);
        Type::unit()
    }

    fn name_parts(&mut self, pattern: &TypedPattern, matched: &Type) {
        let names = PatternNames::new(&self.constructed, &mut self.holes).of(pattern, matched);
        self.locals.extend(names);
    }

    fn structure(&mut self, structure: &TypedStructExpr, ty: &Type) -> Type {
        match structure {
            TypedStructExpr::New(structure, fields) => {
                let owner = self.constructed.owner(*structure, &mut self.holes);
                self.fields(&owner, fields);
                owner
            }
            TypedStructExpr::Update(_, base, fields) => {
                let owner = self.read(base);
                self.fields(&owner, fields);
                owner
            }
            TypedStructExpr::Field(owner, label) => {
                let owner = self.read(owner);
                self.constructed
                    .field(&owner, label, &self.holes)
                    .unwrap_or_else(|| ty.clone())
            }
        }
    }

    fn fields(&mut self, owner: &Type, fields: &[(FieldLabel, TypedExpr)]) {
        for (label, value) in fields {
            let value = self.read(value);
            if let Some(declared) = self.constructed.field(owner, label, &self.holes) {
                self.holes.meet(&declared, &value);
            }
        }
    }

    fn variant(&mut self, variant: BindingId, values: &[&TypedExpr]) -> Type {
        let (owner, payloads) = self.constructed.variant(variant, &mut self.holes);
        for (payload, value) in payloads.iter().zip(values) {
            let value = self.read(value);
            self.holes.meet(payload, &value);
        }
        owner
    }

    fn changed(&mut self, owner: &TypedExpr, value: &TypedExpr) -> Type {
        let mut opening = TypeOpening::of_numbers();
        let changed = opening.open(&owner.ty, &mut self.holes);
        let stored = opening.open(&value.ty, &mut self.holes);
        let (owner, value) = (self.read(owner), self.read(value));
        self.holes.meet(&changed, &owner);
        self.holes.meet(&stored, &value);
        changed
    }
}
