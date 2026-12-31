use rustc_hash::FxHashMap;

use super::held_types_walk::{CalleeHeldTypes, HeldTypesWalk, RecordedHeld};
use crate::core::BindingId;
use crate::types::ty::Type;
use crate::types::typed::{TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf};
use crate::types::unification::Unifier;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::types) struct BodyHeldTypes {
    functions: FxHashMap<BindingId, RecordedHeld>,
}

struct CheckedCallees<'a> {
    functions: &'a FxHashMap<BindingId, RecordedHeld>,
    unifier: &'a Unifier,
}

impl BodyHeldTypes {
    pub(in crate::types) fn record(&mut self, definition: &TypedDefinition, unifier: &Unifier) {
        if !Self::may_take_a_view(&definition.scheme.body, unifier) {
            return;
        }
        let callees = self.callees(unifier);
        let held = HeldTypesWalk::held_in(&callees, &definition.value);
        if held.is_empty() {
            return;
        }
        let recorded = RecordedHeld {
            signature: definition.scheme.body.clone(),
            held: held.into_types(),
        };
        self.functions.insert(definition.binding, recorded);
    }

    pub(in crate::types) fn call_holds(
        &self,
        callee: &TypedExpr,
        held: &Type,
        unifier: &Unifier,
    ) -> bool {
        let callee_type = unifier.resolve(&callee.ty);
        if callee_type.holds_outside_references(held) {
            return true;
        }
        let TypedExprKind::Leaf(TypedLeaf::Global(function, _)) = &callee.kind else {
            return false;
        };
        let callees = self.callees(unifier);
        (HeldTypesWalk::held_through(&callees, *function, &callee_type).iter())
            .any(|body_held| body_held.holds_outside_references(held))
    }

    fn callees<'a>(&'a self, unifier: &'a Unifier) -> CheckedCallees<'a> {
        CheckedCallees {
            functions: &self.functions,
            unifier,
        }
    }

    fn may_take_a_view(signature: &Type, unifier: &Unifier) -> bool {
        let parameters = signature.parameters().unwrap_or_default();
        parameters.iter().any(|parameter| {
            let parameter = unifier.resolve(parameter);
            parameter.is_reference()
                && matches!(
                    parameter.innermost_referent(),
                    Type::Var(_) | Type::Generic(_)
                )
        })
    }

    pub(in crate::types) fn forget(&mut self, function: BindingId) {
        self.functions.remove(&function);
    }
}

impl CalleeHeldTypes for CheckedCallees<'_> {
    fn read(&self, global_type: &Type) -> Type {
        self.unifier.resolve(global_type)
    }

    fn recorded(&self, callee: BindingId) -> Option<RecordedHeld> {
        let recorded = self.functions.get(&callee)?;
        Some(RecordedHeld {
            signature: self.unifier.resolve(&recorded.signature),
            held: (recorded.held.iter())
                .map(|held| self.unifier.resolve(held))
                .collect(),
        })
    }

    fn rewritten_parameters(&self, _callee: BindingId) -> Option<&[Type]> {
        None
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
    use crate::types::unification::Unifier;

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
            self.record_wrap(vec![Type::shared(Self::generic())], store);
        }

        fn record_wrap(&mut self, parameters: Vec<Type>, store: Type) {
            let value = Self::leaf(TypedLeaf::Global(Self::STORE, None), store);
            let scheme = Scheme {
                lifetimes: Vec::new(),
                params: Vec::new(),
                body: Self::function(parameters),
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
            TypedLeaf::Global(Self::WRAP, None)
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

    #[test]
    fn a_callee_that_only_takes_a_view_through_a_closure_holds_nothing_by_its_body() {
        let mut fixture = HeldFixture::new();
        let generic = HeldFixture::generic();
        let store = HeldFixture::function(vec![HeldFixture::option(generic.clone())]);
        let reader = HeldFixture::function(vec![Type::shared(generic)]);
        let counted = Type::Generic(GenericId::new(1));
        fixture.record_wrap(vec![counted, reader], store);
        let reader = HeldFixture::function(vec![Type::shared(fixture.variable.clone())]);
        let callee_type = HeldFixture::function(vec![Type::bool(), reader]);
        let callee = HeldFixture::leaf(fixture.wrap(), callee_type);
        let holds = (fixture.held).call_holds(&callee, &fixture.variable, &fixture.unifier);
        assert!(!holds);
    }
}
