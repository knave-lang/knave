use super::{AggregateTypes, Constructed, FoundNeeds, Need, NeedTarget, PassedType, SitedExpr};
use crate::core::ReferenceKind;
use crate::types::instantiation::{
    EmittedArgument, EmittedBranches, EmittedCalls, EmittedLocals, EmittedResult, PassingWriter,
    SoughtBodyUses, TypeShape,
};
use crate::types::passing::PassedCall;
use crate::types::ty::{Type, Unborrowed};
use crate::types::typed::{
    LentPlaces, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda,
    TypedLeaf, TypedStructExpr,
};

pub(in crate::types::instantiation) struct BodyNeeds<'p> {
    types: AggregateTypes<'p>,
    places: LentPlaces<'p>,
    calls: EmittedCalls<'p>,
    locals: EmittedLocals<'p>,
    writer: PassingWriter,
    found: FoundNeeds,
}

impl<'p> BodyNeeds<'p> {
    pub(in crate::types::instantiation) fn new(
        types: AggregateTypes<'p>,
        places: LentPlaces<'p>,
        calls: EmittedCalls<'p>,
    ) -> Self {
        Self {
            types,
            places,
            calls,
            locals: EmittedLocals::new(types),
            writer: PassingWriter::default(),
            found: FoundNeeds::default(),
        }
    }

    pub(in crate::types::instantiation) fn of(
        mut self,
        definition: &TypedExpr,
        uses: SoughtBodyUses,
    ) -> Vec<Need> {
        self.found = FoundNeeds::among(uses);
        match &definition.kind {
            TypedExprKind::Fn(function) => {
                let parameters = function.params.iter().map(|binder| binder.ty.clone());
                self.visit_lambda(function, &definition.ty, parameters.collect())
            }
            _ => self.visit(definition),
        };
        self.found.into_needs()
    }

    fn visit(&mut self, expr: &TypedExpr) -> Type {
        if let Some(call) = PassedCall::of(expr) {
            return self.visit_call(&call, expr);
        }
        match &expr.kind {
            TypedExprKind::Leaf(leaf) => self.visit_leaf(leaf, expr),
            TypedExprKind::Fn(lambda) => {
                let parameters = self.calls.lambda_parameters(lambda);
                self.visit_lambda(lambda, &expr.ty, parameters)
            }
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
            TypedExprKind::Assoc(collection, path, item) => {
                let collection = self.visit(collection);
                self.visit_all(path.keys().chain([item.as_ref()]));
                Unborrowed::of(&collection).clone()
            }
            _ => {
                self.visit_all(expr.children());
                TypeShape::of(&expr.ty).without_references()
            }
        }
    }

    fn visit_trait_object(&mut self, object: &TypedExpr, boxed: &TypedExpr) -> Type {
        let need = self.found.add(SitedExpr::passed_by(self.writer, object));
        let boxed = self.visit(boxed);
        self.found.give_type(need, boxed);
        object.ty.clone()
    }

    fn visit_all<'e>(&mut self, exprs: impl IntoIterator<Item = &'e TypedExpr>) -> Vec<Type> {
        exprs.into_iter().map(|expr| self.visit(expr)).collect()
    }

    fn visit_leaf(&mut self, leaf: &TypedLeaf, expr: &TypedExpr) -> Type {
        match leaf {
            TypedLeaf::Literal(_) | TypedLeaf::MacroCode(_) => expr.ty.clone(),
            TypedLeaf::Local(local) => self.locals.read(*local, &expr.ty),
            TypedLeaf::Global(_, _) | TypedLeaf::Rust(_) => {
                let held = self.calls.held(expr);
                self.found
                    .add_held(SitedExpr::passed_by(self.writer, expr), held.clone());
                held
            }
        }
    }

    fn visit_lambda(
        &mut self,
        lambda: &TypedLambda,
        checked: &Type,
        parameters: Vec<Type>,
    ) -> Type {
        for (binder, parameter) in lambda.params.iter().zip(&parameters) {
            self.locals.bind(binder.binding, parameter.clone());
        }
        let result = self.visit_block(&lambda.body);
        EmittedResult::of_lambda(checked, parameters, result)
    }

    fn visit_call(&mut self, call: &PassedCall<'_>, expr: &TypedExpr) -> Type {
        let enclosing = self.writer;
        self.writer = enclosing.within(expr);
        let need = self
            .found
            .add_call(call, SitedExpr::passed_by(self.writer, expr));
        let passed = self.visit_arguments(call);
        let called = self.visit_callee(call.callee, &passed);
        self.found.give_type(need, called.clone());
        self.found.finish_named_functions(&passed, &called);
        self.writer = enclosing;
        EmittedResult::of_call(called)
    }

    fn visit_arguments(&mut self, call: &PassedCall<'_>) -> Vec<PassedType> {
        let positions = 0..call.arguments.len();
        positions
            .map(|position| self.visit_argument(call, position))
            .collect()
    }

    fn visit_argument(&mut self, call: &PassedCall<'_>, position: usize) -> PassedType {
        let argument = &call.arguments[position];
        if let TypedExprKind::Leaf(TypedLeaf::Global(_, _)) = &argument.value.kind {
            let held = self.calls.held(&argument.value);
            let need = self.found.add_held(
                SitedExpr::passed_by(self.writer, &argument.value),
                held.clone(),
            );
            return PassedType::OfUnfinishedNeed { need, held };
        }
        let emitted = EmittedArgument::new(argument, self.visit(&argument.value));
        let reads_a_member = self.calls.reads_a_member_of(position, call.callee);
        PassedType::Emitted(if reads_a_member {
            emitted.passed_for_a_member()
        } else {
            emitted.passed()
        })
    }

    fn visit_callee(&mut self, callee: &TypedExpr, passed: &[PassedType]) -> Type {
        if NeedTarget::named_by(callee).is_some() {
            return self.calls.called(callee, passed);
        }
        EmittedCalls::called_as_checked(&self.visit(callee), passed)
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
            _ => self.visit(reference).referent().clone(),
        }
    }

    fn visit_place(&mut self, place: &TypedExpr) -> Type {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.visit_field(owner, &label.name, &place.ty)
            }
            TypedExprKind::Call(callee, _) if self.calls.indexes_in_place(callee) => {
                self.visit(place).referent().clone()
            }
            _ => self.visit(place),
        }
    }

    fn visit_field(&mut self, owner: &TypedExpr, field: &str, checked: &Type) -> Type {
        let owner = self.visit(owner);
        let declared = self.places.declared_field(&owner, field);
        declared.unwrap_or_else(|| TypeShape::of(checked).without_references())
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
                let mut branches = EmittedBranches::default();
                for branch in [then, otherwise] {
                    branches.add(branch, self.visit(branch));
                }
                branches.agreed_type()
            }
            TypedControl::Match(matched) => {
                let value = self.visit(&matched.value);
                let mut branches = EmittedBranches::default();
                for arm in &matched.arms {
                    self.locals.bind_pattern(&arm.pattern, &value);
                    branches.add_block(&arm.body, self.visit_block(&arm.body));
                }
                branches.agreed_type()
            }
        }
    }

    fn visit_block(&mut self, block: &TypedBlock) -> Type {
        let mut last = Type::unit();
        for item in &block.items {
            last = match item {
                TypedBodyItem::Let(binder, value) => {
                    let enclosing = self.writer;
                    self.writer = PassingWriter::of_value_bound_to(binder);
                    let emitted = self.visit(value);
                    self.writer = enclosing;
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
    use super::{AggregateTypes, BodyNeeds, EmittedCalls, LentPlaces, NeedTarget, SoughtBodyUses};
    use crate::typed_fixtures::TypedProgramFixture;
    use crate::types::instantiation::{CompiledBodies, Implementations};
    use crate::types::ty::Type;

    struct BodyFixture;

    impl BodyFixture {
        fn passed_to_same(argument: &str) -> Type {
            let typed = TypedProgramFixture::new(&format!(
                "(defn same (value) value)
                 (defn caller (v) (println (same {argument})))
                 (defn main () (caller 1))"
            ));
            let program = typed.program();
            let implementations = Implementations::new(program);
            let types = AggregateTypes::new(program);
            let calls = EmittedCalls::new(program, &implementations);
            let caller = typed.definition("caller");
            let code = CompiledBodies::new(program, &implementations).of(caller);
            let needs = BodyNeeds::new(types, LentPlaces::new(program), calls)
                .of(&caller.value, SoughtBodyUses::Compiled(code));
            let is_same = |target: &NeedTarget| match target {
                NeedTarget::Definition(binding) => program.bindings.get(*binding).name() == "same",
                _ => false,
            };
            let mut needs = needs.iter().filter(|need| is_same(need.target()));
            let need = needs.next().expect("the caller uses `same`");
            need.ty().parameters().expect("`same` is a function")[0].clone()
        }
    }

    #[test]
    fn a_text_literal_is_passed_as_a_reference() {
        assert!(BodyFixture::passed_to_same("\"a\"").is_reference());
    }
}
