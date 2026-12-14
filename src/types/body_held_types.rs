use rustc_hash::{FxHashMap, FxHashSet};

use super::binding::GenericBinding;
use super::ty::{GenericId, Type};
use super::typed::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf};
use super::unifier::Unifier;
use crate::core::BindingId;

#[derive(Default)]
pub(super) struct BodyHeldTypes {
    functions: FxHashMap<BindingId, HeldByFunction>,
    generics: FxHashSet<GenericId>,
}

struct HeldByFunction {
    signature: Type,
    held: Vec<Type>,
}

struct HeldTypeWalk<'a> {
    functions: &'a FxHashMap<BindingId, HeldByFunction>,
    unifier: &'a Unifier,
    held: Vec<Type>,
}

impl BodyHeldTypes {
    pub(super) fn record(&mut self, definition: &TypedDefinition, unifier: &Unifier) {
        if !Self::takes_a_type_parameter(&definition.scheme.body, unifier) {
            return;
        }
        let mut walk = HeldTypeWalk::new(&self.functions, unifier);
        walk.collect_callees(&definition.value);
        if walk.held.is_empty() {
            return;
        }
        let generics = HeldTypeWalk::new(&self.functions, unifier).generics_held_in(&walk.held);
        self.generics.extend(generics);
        let held = HeldByFunction {
            signature: definition.scheme.body.clone(),
            held: walk.held,
        };
        self.functions.insert(definition.binding, held);
    }

    pub(super) fn call_holds(&self, callee: &TypedExpr, held: &Type, unifier: &Unifier) -> bool {
        let callee_type = unifier.resolve(&callee.ty);
        if callee_type.holds_outside_references(held) {
            return true;
        }
        let TypedExprKind::Leaf(TypedLeaf::Global(function)) = &callee.kind else {
            return false;
        };
        let walk = HeldTypeWalk::new(&self.functions, unifier);
        (walk.held_through(*function, &callee_type).iter())
            .any(|body_held| body_held.holds_outside_references(held))
    }

    pub(super) fn into_generics(self) -> FxHashSet<GenericId> {
        self.generics
    }

    fn takes_a_type_parameter(signature: &Type, unifier: &Unifier) -> bool {
        let parameters = signature.parameters().unwrap_or_default();
        parameters.iter().any(|parameter| {
            matches!(
                unifier.resolve(parameter).innermost_referent(),
                Type::Var(_) | Type::Generic(_)
            )
        })
    }
}

impl<'a> HeldTypeWalk<'a> {
    fn new(functions: &'a FxHashMap<BindingId, HeldByFunction>, unifier: &'a Unifier) -> Self {
        Self {
            functions,
            unifier,
            held: Vec::new(),
        }
    }

    fn collect_callees(&mut self, expr: &TypedExpr) {
        if let TypedExprKind::Leaf(TypedLeaf::Global(function)) = &expr.kind {
            let global_type = self.unifier.resolve(&expr.ty);
            self.add_unknowns_held_by_value(&global_type);
            for held in self.held_through(*function, &global_type) {
                self.add_open_held(held);
            }
        }
        for child in expr.children() {
            self.collect_callees(child);
        }
    }

    fn held_through(&self, function: BindingId, callee_type: &Type) -> Vec<Type> {
        let Some(recorded) = self.functions.get(&function) else {
            return Vec::new();
        };
        let signature = self.unifier.resolve(&recorded.signature);
        let recorded_held: Vec<Type> = (recorded.held.iter())
            .map(|held| self.unifier.resolve(held))
            .collect();
        GenericBinding::of(&signature, callee_type).substitute(&recorded_held)
    }

    fn add_open_held(&mut self, held: Type) {
        if !held.is_concrete() && !self.held.contains(&held) {
            self.held.push(held);
        }
    }

    fn generics_held_in(mut self, held: &[Type]) -> Vec<GenericId> {
        for held_type in held {
            self.add_unknowns_held_by_value(&self.unifier.resolve(held_type));
        }
        (self.held.into_iter())
            .filter_map(|held_type| match held_type {
                Type::Generic(generic) => Some(generic),
                _ => None,
            })
            .collect()
    }

    fn add_unknowns_held_by_value(&mut self, held_type: &Type) {
        match held_type {
            Type::Var(_) | Type::Generic(_) => self.add_open_held(held_type.clone()),
            Type::Ref(_, referent) | Type::Mut(_, referent)
                if matches!(**referent, Type::Var(_) | Type::Generic(_)) => {}
            other => {
                (other.parts().into_iter()).for_each(|part| self.add_unknowns_held_by_value(part))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::BodyHeldTypes;
    use crate::core::{BindingId, PrimitiveType};
    use crate::source::{SourceId, Span};
    use crate::types::ClosureKind;
    use crate::types::ty::{GenericId, Scheme, Type};
    use crate::types::typed::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf};
    use crate::types::unifier::Unifier;

    struct HeldFixture {
        held: BodyHeldTypes,
        unifier: Unifier,
        variable: Type,
    }

    impl HeldFixture {
        const OPTION: BindingId = BindingId::from_index(0);
        const STORE: BindingId = BindingId::from_index(1);
        const WRAP: BindingId = BindingId::from_index(2);
        const LOCAL: BindingId = BindingId::from_index(3);

        fn new() -> Self {
            let mut unifier = Unifier::default();
            let variable = unifier.fresh();
            Self {
                held: BodyHeldTypes::default(),
                unifier,
                variable,
            }
        }

        fn generic() -> Type {
            Type::Generic(GenericId::new(0))
        }

        fn option(of: Type) -> Type {
            Type::Named(Self::OPTION, vec![of])
        }

        fn function(parameters: Vec<Type>) -> Type {
            Type::Function(ClosureKind::Fn, parameters, Box::new(Type::unit()))
        }

        fn leaf(leaf: TypedLeaf, ty: Type) -> TypedExpr {
            TypedExpr {
                kind: TypedExprKind::Leaf(leaf),
                ty,
                span: Span::new(SourceId::new(0), 0..0),
            }
        }

        fn record_wrap_calling(&mut self, store: Type) {
            let value = Self::leaf(TypedLeaf::Global(Self::STORE), store);
            let scheme = Scheme {
                lifetimes: Vec::new(),
                params: Vec::new(),
                body: Self::function(vec![Type::shared(Self::generic())]),
            };
            let definition = TypedDefinition {
                binding: Self::WRAP,
                scheme,
                span: value.span,
                value,
                written_result: false,
            };
            self.held.record(&definition, &self.unifier);
        }

        fn wrap_call_holds(&self, leaf: TypedLeaf, argument: Type) -> bool {
            let callee = Self::leaf(leaf, Self::function(vec![Type::shared(argument.clone())]));
            self.held.call_holds(&callee, &argument, &self.unifier)
        }

        fn wrap(&self) -> TypedLeaf {
            TypedLeaf::Global(Self::WRAP)
        }
    }

    #[test]
    fn a_call_holds_the_generic_its_callee_stores() {
        let mut fixture = HeldFixture::new();
        let generic = HeldFixture::generic();
        fixture.record_wrap_calling(HeldFixture::function(vec![
            Type::shared(generic.clone()),
            HeldFixture::option(generic),
        ]));
        assert!(fixture.wrap_call_holds(fixture.wrap(), fixture.variable.clone()));
    }

    #[test]
    fn a_call_holds_the_type_that_fills_a_stored_generic() {
        let mut fixture = HeldFixture::new();
        let generic = HeldFixture::generic();
        fixture.record_wrap_calling(HeldFixture::function(vec![HeldFixture::option(generic)]));
        let view = Type::shared(Type::Primitive(PrimitiveType::Str));
        assert!(fixture.wrap_call_holds(fixture.wrap(), view));
    }

    #[test]
    fn a_generic_behind_a_reference_is_not_held() {
        let mut fixture = HeldFixture::new();
        let borrowed = Type::shared(HeldFixture::generic());
        fixture.record_wrap_calling(HeldFixture::function(vec![borrowed]));
        assert!(!fixture.wrap_call_holds(fixture.wrap(), fixture.variable.clone()));
    }

    #[test]
    fn a_local_callee_holds_nothing_through_a_body() {
        let mut fixture = HeldFixture::new();
        let generic = HeldFixture::generic();
        fixture.record_wrap_calling(HeldFixture::function(vec![HeldFixture::option(generic)]));
        let local = TypedLeaf::Local(HeldFixture::LOCAL);
        assert!(!fixture.wrap_call_holds(local, fixture.variable.clone()));
    }

    #[test]
    fn a_callee_holds_what_its_own_type_stores() {
        let fixture = HeldFixture::new();
        let stored = HeldFixture::option(fixture.variable.clone());
        let callee = HeldFixture::leaf(
            TypedLeaf::Local(HeldFixture::LOCAL),
            HeldFixture::function(vec![stored]),
        );
        assert!(
            fixture
                .held
                .call_holds(&callee, &fixture.variable, &fixture.unifier)
        );
    }
}
