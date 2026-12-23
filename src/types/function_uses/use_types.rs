use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::types::literal_generics::LiteralGenerics;
use crate::types::ty::{GenericId, Type};

pub(in crate::types) struct UseTypes {
    given: Vec<(GenericId, Option<Type>)>,
    through_caller: Box<[(GenericId, Rc<[Type]>)]>,
    matched: bool,
}

impl UseTypes {
    pub(in crate::types) fn of(params: &[GenericId], scheme: &Type, actual: &Type) -> Self {
        let mut bound = FxHashMap::default();
        let matched = Self::bind(scheme, actual, &mut bound);
        let given = (params.iter())
            .map(|param| (*param, bound.remove(param)))
            .collect();
        Self {
            given,
            through_caller: Box::default(),
            matched,
        }
    }

    pub(in crate::types) fn traced_through_caller(
        mut self,
        literals: &LiteralGenerics,
        open_types: impl Fn(&Type) -> Option<Rc<[Type]>>,
    ) -> Self {
        self.through_caller = (self.given_to_each(literals))
            .filter_map(|(literal, ty)| Some((literal, open_types(ty?)?)))
            .collect();
        self
    }

    pub(in crate::types) fn given_to_each(
        &self,
        literals: &LiteralGenerics,
    ) -> impl Iterator<Item = (GenericId, Option<&Type>)> {
        (self.given.iter())
            .filter(|(param, _)| literals.contains(*param))
            .map(|(param, ty)| (*param, ty.as_ref()))
    }

    pub(in crate::types) fn param_given(&self, passed: &Type) -> Option<GenericId> {
        (self.given.iter())
            .find(|(_, ty)| ty.as_ref() == Some(passed))
            .map(|(param, _)| *param)
    }

    pub(in crate::types) fn decided(&self, generic: GenericId) -> Option<&[Type]> {
        self.traced(generic)
            .filter(|types| self.matched && types.iter().all(Type::is_concrete))
    }

    pub(in crate::types) fn traced(&self, generic: GenericId) -> Option<&[Type]> {
        let through_caller = (self.through_caller.iter()).find(|(literal, _)| *literal == generic);
        match through_caller {
            Some((_, types)) => Some(types),
            None => self.given_to(generic).map(std::slice::from_ref),
        }
    }

    pub(in crate::types) fn given_to(&self, generic: GenericId) -> Option<&Type> {
        (self.given.iter())
            .find(|(param, _)| *param == generic)
            .and_then(|(_, ty)| ty.as_ref())
    }

    fn bind(scheme: &Type, actual: &Type, bound: &mut FxHashMap<GenericId, Type>) -> bool {
        match scheme {
            Type::Generic(generic) => {
                bound.insert(*generic, actual.clone());
                true
            }
            Type::Named(..) => Self::bind_named(scheme, actual, bound),
            Type::Function(..) => Self::bind_function(scheme, actual, bound),
            Type::Ref(..) | Type::Mut(..) => Self::bind_reference(scheme, actual, bound),
            Type::Primitive(primitive) => {
                matches!(actual, Type::Primitive(other) if primitive == other)
            }
            Type::TraitObject(_) => scheme == actual,
            Type::Var(_) => false,
        }
    }

    fn bind_named(scheme: &Type, actual: &Type, bound: &mut FxHashMap<GenericId, Type>) -> bool {
        let (Type::Named(left, left_arguments), Type::Named(right, right_arguments)) =
            (scheme, actual)
        else {
            return false;
        };
        left == right
            && left_arguments.len() == right_arguments.len()
            && Self::bind_all(left_arguments, right_arguments, bound)
    }

    fn bind_function(scheme: &Type, actual: &Type, bound: &mut FxHashMap<GenericId, Type>) -> bool {
        let (
            Type::Function(_, left_parameters, left_result),
            Type::Function(_, right_parameters, right_result),
        ) = (scheme, actual)
        else {
            return false;
        };
        let parameters_match = Self::bind_all(left_parameters, right_parameters, bound);
        let result_matches = Self::bind(left_result, right_result, bound);
        left_parameters.len() == right_parameters.len() && parameters_match && result_matches
    }

    fn bind_reference(
        scheme: &Type,
        actual: &Type,
        bound: &mut FxHashMap<GenericId, Type>,
    ) -> bool {
        match (scheme, actual) {
            (Type::Ref(_, left), Type::Ref(_, right))
            | (Type::Mut(_, left), Type::Mut(_, right)) => Self::bind(left, right, bound),
            _ => false,
        }
    }

    fn bind_all(scheme: &[Type], actual: &[Type], bound: &mut FxHashMap<GenericId, Type>) -> bool {
        (scheme.iter().zip(actual)).fold(true, |every_matches, (scheme, actual)| {
            Self::bind(scheme, actual, bound) && every_matches
        })
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::UseTypes;
    use crate::core::{
        BindingArena, BindingId, BindingInfo, BindingKind, ClosureKind, ModuleId, PrimitiveType,
    };
    use crate::types::{GenericId, Type, TypeVar};

    struct BindFixture {
        bound: FxHashMap<GenericId, Type>,
        named: BindingId,
    }

    impl BindFixture {
        fn new() -> Self {
            let mut bindings = BindingArena::default();
            let named = bindings.add(BindingInfo::new(
                "item".into(),
                BindingKind::Global(ModuleId::new(0)),
                None,
            ));
            Self {
                bound: FxHashMap::default(),
                named,
            }
        }

        fn bind(&mut self, scheme: &Type, actual: &Type) -> bool {
            UseTypes::bind(scheme, actual, &mut self.bound)
        }

        fn primitive(&self) -> Type {
            Type::Primitive(PrimitiveType::I64)
        }
    }

    #[test]
    fn a_type_variable_scheme_does_not_bind() {
        let mut fixture = BindFixture::new();
        let scheme = Type::Var(TypeVar::new(0));
        assert!(!fixture.bind(&scheme, &fixture.primitive()));
    }

    #[test]
    fn a_named_scheme_does_not_bind_a_primitive() {
        let mut fixture = BindFixture::new();
        let scheme = Type::Named(fixture.named, Vec::new());
        assert!(!fixture.bind(&scheme, &fixture.primitive()));
    }

    #[test]
    fn a_function_scheme_does_not_bind_a_primitive() {
        let mut fixture = BindFixture::new();
        let scheme = Type::Function(ClosureKind::Fn, Vec::new(), Box::new(Type::unit()));
        assert!(!fixture.bind(&scheme, &fixture.primitive()));
    }

    #[test]
    fn a_parameter_after_one_that_does_not_match_still_binds() {
        let mut fixture = BindFixture::new();
        let generic = GenericId::new(0);
        let function =
            |parameters| Type::Function(ClosureKind::Fn, parameters, Type::unit().into());
        let scheme = function(vec![Type::bool(), Type::Generic(generic)]);
        let actual = function(vec![Type::shared(Type::bool()), fixture.primitive()]);
        assert!(!fixture.bind(&scheme, &actual));
        assert_eq!(fixture.bound.get(&generic), Some(&fixture.primitive()));
    }

    #[test]
    fn a_reference_scheme_does_not_bind_a_primitive() {
        let mut fixture = BindFixture::new();
        let scheme = Type::shared(Type::Primitive(PrimitiveType::I64));
        assert!(!fixture.bind(&scheme, &fixture.primitive()));
    }
}
