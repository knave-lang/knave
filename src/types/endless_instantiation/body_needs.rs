use super::{
    AggregateTypes, Constructed, EmittedArgument, EmittedCalls, EmittedLocals, FoundNeeds, Need,
    NeedTarget, PassedType, TypeShape,
};
use crate::core::ReferenceKind;
use crate::source::Span;
use crate::types::lent_places::LentPlaces;
use crate::types::passing::PassedCall;
use crate::types::ty::Type;
use crate::types::typed::{
    TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
    TypedStructExpr,
};
use crate::types::unborrowed::Unborrowed;

pub(super) struct BodyNeeds<'p> {
    types: AggregateTypes<'p>,
    places: LentPlaces<'p>,
    calls: EmittedCalls<'p>,
    locals: EmittedLocals<'p>,
    found: FoundNeeds,
}

impl<'p> BodyNeeds<'p> {
    pub(super) fn new(
        types: AggregateTypes<'p>,
        places: LentPlaces<'p>,
        calls: EmittedCalls<'p>,
    ) -> Self {
        Self {
            types,
            places,
            calls,
            locals: EmittedLocals::new(types),
            found: FoundNeeds::default(),
        }
    }

    pub(super) fn of(mut self, body: &TypedExpr) -> Vec<Need> {
        self.visit(body);
        self.found.into_needs()
    }

    fn visit(&mut self, expr: &TypedExpr) -> Type {
        if let Some(call) = PassedCall::of(expr) {
            return self.visit_call(&call, expr.span);
        }
        match &expr.kind {
            TypedExprKind::Leaf(leaf) => self.visit_leaf(leaf, expr),
            TypedExprKind::Fn(lambda) => self.visit_lambda(lambda, &expr.ty),
            TypedExprKind::Struct(structure) => self.visit_structure(structure, expr),
            TypedExprKind::Variant(binding, arguments, order) => {
                let arguments = self.visit_all(arguments);
                let new = Constructed {
                    binding: *binding,
                    checked: &expr.ty,
                };
                self.types.variant(&new, order, &arguments)
            }
            _ => self.visit_around_a_value(expr),
        }
    }

    fn visit_around_a_value(&mut self, expr: &TypedExpr) -> Type {
        match &expr.kind {
            TypedExprKind::Borrow(kind, lent) => self.visit_borrow(*kind, lent),
            TypedExprKind::Deref(reference) => self.visit_dereferenced(reference),
            TypedExprKind::Try { value, .. } => self.visit_tried(value),
            TypedExprKind::Control(control) => self.visit_control(control),
            TypedExprKind::TraitObject(boxed, _) => self.visit_trait_object(expr, boxed),
            TypedExprKind::Assoc(collection, keys, item) => {
                let collection = self.visit(collection);
                self.visit_all(keys.iter().chain([item.as_ref()]));
                Unborrowed::of(&collection).clone()
            }
            _ => {
                self.visit_all(expr.children());
                expr.ty.clone()
            }
        }
    }

    fn visit_trait_object(&mut self, object: &TypedExpr, boxed: &TypedExpr) -> Type {
        let need = self.found.add(object, object.span);
        let boxed = self.visit(boxed);
        self.found.give_type(need, boxed);
        object.ty.clone()
    }

    fn visit_all<'e>(&mut self, exprs: impl IntoIterator<Item = &'e TypedExpr>) -> Vec<Type> {
        exprs.into_iter().map(|expr| self.visit(expr)).collect()
    }

    fn visit_leaf(&mut self, leaf: &TypedLeaf, expr: &TypedExpr) -> Type {
        if let TypedLeaf::Local(local) = leaf {
            return self.locals.get(*local).unwrap_or(&expr.ty).clone();
        }
        self.add_leaf(expr);
        expr.ty.clone()
    }

    fn add_leaf(&mut self, leaf: &TypedExpr) -> Option<usize> {
        let need = self.found.add(leaf, leaf.span);
        self.found
            .give_type(need, TypeShape::of(&leaf.ty).without_nested_references());
        need
    }

    fn visit_lambda(&mut self, lambda: &TypedLambda, checked: &Type) -> Type {
        let result = self.visit_block(&lambda.body);
        Self::returning(result, checked)
    }

    fn returning(result: Type, checked: &Type) -> Type {
        match checked {
            Type::Function(kind, parameters, _) => {
                Type::Function(*kind, parameters.clone(), Box::new(result))
            }
            _ => checked.clone(),
        }
    }

    fn visit_call(&mut self, call: &PassedCall<'_>, site: Span) -> Type {
        let need = self.found.add_call(call, site);
        let passed = self.visit_arguments(call);
        let called = self.visit_callee(call.callee, &passed);
        self.found.give_type(need, called.clone());
        self.finish_named_functions(&passed, &called);
        Self::result_of(called)
    }

    fn visit_arguments(&mut self, call: &PassedCall<'_>) -> Vec<PassedType> {
        let positions = 0..call.arguments.len();
        positions
            .map(|position| self.visit_argument(call, position))
            .collect()
    }

    fn visit_argument(&mut self, call: &PassedCall<'_>, position: usize) -> PassedType {
        let argument = &call.arguments[position];
        if let Some(need) = self.visit_named_function(&argument.value) {
            return PassedType::OfUnfinishedNeed(need);
        }
        let emitted = EmittedArgument::new(argument, self.visit(&argument.value));
        let reads_a_member = self.calls.reads_a_member_of(position, call.callee);
        PassedType::Emitted(if reads_a_member {
            emitted.passed_for_a_member()
        } else {
            emitted.passed()
        })
    }

    fn visit_named_function(&mut self, value: &TypedExpr) -> Option<usize> {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(_)) => self.add_leaf(value),
            _ => None,
        }
    }

    fn finish_named_functions(&mut self, passed: &[PassedType], called: &Type) {
        let parameters = called.parameters().unwrap_or_default();
        for (passed, parameter) in passed.iter().zip(parameters) {
            if let PassedType::OfUnfinishedNeed(need) = passed {
                self.found.give_type(Some(*need), parameter.clone());
            }
        }
    }

    fn result_of(called: Type) -> Type {
        match called {
            Type::Function(_, _, result) => *result,
            other => other,
        }
    }

    fn visit_callee(&mut self, callee: &TypedExpr, passed: &[PassedType]) -> Type {
        let is_named = NeedTarget::named_by(callee).is_some();
        let visited = (!is_named).then(|| self.visit(callee));
        match (&callee.kind, visited) {
            (TypedExprKind::Fn(_), Some(lambda)) => lambda,
            _ => self.calls.called(callee, passed),
        }
    }

    fn visit_borrow(&mut self, kind: ReferenceKind, lent: &TypedExpr) -> Type {
        if self.places.passes_as_is(kind, lent) {
            return self.visit(lent);
        }
        let place = self.visit_place(lent);
        match kind {
            ReferenceKind::Shared => Type::shared(place),
            ReferenceKind::Mutable => Type::mutable(place),
        }
    }

    fn visit_dereferenced(&mut self, reference: &TypedExpr) -> Type {
        match &reference.kind {
            TypedExprKind::Borrow(_, place) => self.visit_place(place),
            _ => self.visit(reference).without_reference(),
        }
    }

    fn visit_place(&mut self, place: &TypedExpr) -> Type {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.visit_field(owner, &label.name, &place.ty)
            }
            TypedExprKind::Call(callee, _) if self.calls.indexes_in_place(callee) => {
                self.visit(place).without_reference()
            }
            _ => self.visit(place),
        }
    }

    fn visit_field(&mut self, owner: &TypedExpr, field: &str, checked: &Type) -> Type {
        let owner = self.visit(owner);
        let declared = self.places.declared_field(&owner, field);
        declared.unwrap_or_else(|| checked.clone())
    }

    fn visit_tried(&mut self, value: &TypedExpr) -> Type {
        let tried = self.visit(value);
        let held = tried.parts().first().copied().cloned();
        held.unwrap_or_else(Type::unit)
    }

    fn visit_control(&mut self, control: &TypedControl) -> Type {
        match control {
            TypedControl::Block(block) => self.visit_block(block),
            TypedControl::If(test, then, otherwise) => {
                self.visit(test);
                let branches = self.visit_all([then.as_ref(), otherwise.as_ref()]);
                Self::agreed(branches)
            }
            TypedControl::Match(matched) => {
                let value = self.visit(&matched.value);
                let arms = matched.arms.iter().map(|arm| {
                    self.locals.bind_pattern(&arm.pattern, &value);
                    self.visit_block(&arm.body)
                });
                Self::agreed(arms.collect())
            }
        }
    }

    fn agreed(branches: Vec<Type>) -> Type {
        let smallest = branches
            .into_iter()
            .min_by_key(|branch| TypeShape::of(branch).size());
        smallest.unwrap_or_else(Type::unit)
    }

    fn visit_block(&mut self, block: &TypedBlock) -> Type {
        let mut last = Type::unit();
        for item in &block.items {
            last = match item {
                TypedBodyItem::Let(binder, value) => {
                    let emitted = self.visit(value);
                    self.locals.bind(binder.binding, emitted);
                    Type::unit()
                }
                TypedBodyItem::Expr(expr) => self.visit(expr),
            };
        }
        last
    }

    fn visit_structure(&mut self, structure: &TypedStructExpr, expr: &TypedExpr) -> Type {
        match structure {
            TypedStructExpr::New(binding, fields) => {
                let fields: Vec<(&str, Type)> = fields
                    .iter()
                    .map(|(label, value)| (label.name.as_ref(), self.visit(value)))
                    .collect();
                let new = Constructed {
                    binding: *binding,
                    checked: &expr.ty,
                };
                self.types.structure(&new, &fields)
            }
            TypedStructExpr::Update(_, base, fields) => {
                let base = self.visit(base);
                self.visit_all(fields.iter().map(|(_, value)| value));
                Unborrowed::of(&base).clone()
            }
            TypedStructExpr::Field(owner, label) => {
                let place = self.visit_field(owner, &label.name, &expr.ty);
                if self.places.lends_field(&owner.ty, &label.name, &expr.ty) {
                    Type::shared(place)
                } else {
                    place
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::BodyNeeds;
    use crate::types::ClosureKind;
    use crate::types::ty::Type;

    #[test]
    fn branches_agree_on_the_type_with_the_fewest_references() {
        let unit = Type::unit();
        let lent = Type::shared(unit.clone());
        assert_eq!(BodyNeeds::agreed(vec![lent.clone(), unit.clone()]), unit);
        assert_eq!(BodyNeeds::agreed(vec![unit.clone(), lent]), unit);
    }

    #[test]
    fn a_lambda_returns_the_type_that_its_body_emits() {
        let (unit, lent) = (Type::unit(), Type::shared(Type::unit()));
        let returning = |result| Type::Function(ClosureKind::Fn, Vec::new(), Box::new(result));
        let checked = returning(lent.clone());
        assert_eq!(
            BodyNeeds::returning(unit.clone(), &checked),
            returning(unit.clone())
        );
        assert_eq!(BodyNeeds::returning(unit, &lent), lent);
    }

    #[test]
    fn a_call_has_the_result_of_the_called_function() {
        let (unit, lent) = (Type::unit(), Type::shared(Type::unit()));
        let called = Type::Function(ClosureKind::Fn, vec![unit], Box::new(lent.clone()));
        assert_eq!(BodyNeeds::result_of(called), lent);
        assert_eq!(BodyNeeds::result_of(lent.clone()), lent);
    }
}
