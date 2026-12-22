use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::ty::{GenericId, Type};
use crate::core::{BindingId, PrimitiveType};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum UseKind {
    Call,
    Value,
}

pub(super) struct UseSite {
    pub(super) enclosing: BindingId,
    pub(super) actual: Type,
    pub(super) kind: UseKind,
}

pub(super) struct FunctionUses {
    pub(super) params: Vec<GenericId>,
    pub(super) literal: Vec<(GenericId, PrimitiveType)>,
    pub(super) body: Type,
    pub(super) sites: Vec<UseSite>,
    pub(super) uses: Vec<UseTypes>,
    pub(super) written: bool,
}

impl FunctionUses {
    pub(super) fn types_given(&self, actual: &Type, kind: UseKind) -> UseTypes {
        let mut bound = FxHashMap::default();
        let matched = UseTypes::bind(&self.body, actual, &mut bound);
        let types = (self.params.iter())
            .map(|param| bound.get(param).cloned())
            .collect();
        UseTypes {
            types,
            through_caller: Box::default(),
            matched,
            kind,
        }
    }

    pub(super) fn takes_open_literal(&self, actual: &Type) -> bool {
        let given = self.types_given(actual, UseKind::Call);
        (self.params.iter().zip(&given.types))
            .any(|(param, ty)| self.is_literal(*param) && matches!(ty, Some(Type::Generic(_))))
    }

    pub(super) fn agrees_outside(&self, caller: BindingId, literal: GenericId, ty: &Type) -> bool {
        let Some(index) = self.index_of(literal) else {
            return false;
        };
        (self.sites.iter().zip(&self.uses))
            .filter(|(site, _)| site.enclosing != caller)
            .all(|(_, used)| {
                (used.traced(index)).is_some_and(|types| types.iter().all(|other| other == ty))
            })
    }

    pub(super) fn is_literal(&self, generic: GenericId) -> bool {
        self.literal.iter().any(|(literal, _)| *literal == generic)
    }

    pub(super) fn index_of(&self, generic: GenericId) -> Option<usize> {
        self.params.iter().position(|param| *param == generic)
    }
}

pub(super) struct UseTypes {
    pub(super) types: Vec<Option<Type>>,
    pub(super) through_caller: Box<[(usize, Rc<[Type]>)]>,
    pub(super) matched: bool,
    pub(super) kind: UseKind,
}

impl UseTypes {
    pub(super) fn traced(&self, index: usize) -> Option<&[Type]> {
        let through_caller = (self.through_caller.iter()).find(|(position, _)| *position == index);
        match through_caller {
            Some((_, types)) => Some(types),
            None => self.types[index].as_ref().map(std::slice::from_ref),
        }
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
        left_parameters.len() == right_parameters.len()
            && Self::bind_all(left_parameters, right_parameters, bound)
            && Self::bind(left_result, right_result, bound)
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
        scheme
            .iter()
            .zip(actual)
            .all(|(scheme, actual)| Self::bind(scheme, actual, bound))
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
    fn a_reference_scheme_does_not_bind_a_primitive() {
        let mut fixture = BindFixture::new();
        let scheme = Type::shared(Type::Primitive(PrimitiveType::I64));
        assert!(!fixture.bind(&scheme, &fixture.primitive()));
    }
}
