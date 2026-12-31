use std::rc::Rc;

use rustc_hash::FxHashSet;

use super::generalization::Generalization;
use super::generalization_rules::GeneralizationRules;
use crate::core::{BindingId, PrimitiveType};
use crate::source::{SourceId, Span};
use crate::types::declarations::DeclarationsFixture;
use crate::types::generic_registry::GenericRegistry;
use crate::types::literal_parameters::LiteralParameters;
use crate::types::pinnable_variables::PinnableVariables;
use crate::types::ty::{Bound, GenericParam, Type, TypeVar};
use crate::types::type_variables::TypeVariables;
use crate::types::typed::{TypedBinder, TypedBlock, TypedExpr, TypedExprKind, TypedLambda};
use crate::types::unifier::{LiteralKind, Unifier};
use crate::types::variable_linking::VariableLinking;
use crate::types::{ClosureFacts, ClosureKind};

pub(in crate::types) struct GeneralizationFixture {
    declarations: DeclarationsFixture,
    unifier: Unifier,
    generics: GenericRegistry,
}

impl GeneralizationFixture {
    const SOURCE: &'static str = "
        (defn main () (println (contains? \"Ana\" \"A\")))";
    pub(in crate::types) const UNLINKING_TRAIT: &'static str = "contains";

    pub(in crate::types) fn new() -> Self {
        Self {
            declarations: DeclarationsFixture::new(Self::SOURCE),
            unifier: Unifier::default(),
            generics: GenericRegistry::default(),
        }
    }

    pub(in crate::types) fn var(&mut self) -> TypeVar {
        Self::var_of(self.unifier.variables().fresh())
    }

    pub(in crate::types) fn literal_var(&mut self) -> TypeVar {
        Self::var_of(self.unifier.variables().fresh_literal(LiteralKind::Integer))
    }

    pub(in crate::types) fn bind(&mut self, var: TypeVar, value: Type) {
        self.unifier.variables().state_mut(var).link.bind(value);
    }

    pub(in crate::types) fn bound_by(
        &mut self,
        var: TypeVar,
        trait_name: &str,
        argument: Option<Type>,
    ) {
        let binding = self.declarations.trait_named(trait_name);
        let bound = match argument {
            Some(argument) => Bound::with_argument(binding, argument),
            None => Bound::plain(binding),
        };
        self.unifier.variables().state_mut(var).bounds.add(bound);
    }

    pub(in crate::types) fn bound_of(&self, trait_name: &str, argument: Option<Type>) -> Bound {
        let binding = self.declarations.trait_named(trait_name);
        match argument {
            Some(argument) => Bound::with_argument(binding, argument),
            None => Bound::plain(binding),
        }
    }

    pub(in crate::types) fn resolve(&self, var: TypeVar) -> Type {
        self.unifier.substitution().resolve(&Type::Var(var))
    }

    pub(in crate::types) fn generic_of(&self, var: TypeVar) -> Option<&GenericParam> {
        match self.resolve(var) {
            Type::Generic(id) => self.generics.param(id),
            _ => None,
        }
    }

    pub(in crate::types) fn literal_of(&self, var: TypeVar) -> Option<LiteralKind> {
        self.generic_of(var)
            .and_then(|param| self.generics.origins().literal(param.id))
    }

    pub(in crate::types) fn variables(&self) -> TypeVariables<'_> {
        TypeVariables::new(&self.unifier)
    }

    pub(in crate::types) fn variable_linking(&mut self) -> VariableLinking<'_> {
        VariableLinking::new(&mut self.unifier, &self.declarations.traits().table)
    }

    pub(in crate::types) fn pinnable_variables(&self) -> PinnableVariables<'_> {
        PinnableVariables::new(&self.unifier)
    }

    pub(in crate::types) fn generalization(&mut self) -> Generalization<'_> {
        Generalization::new(&mut self.unifier, &mut self.generics, Self::span())
    }

    pub(in crate::types) fn rules(
        pinnable: &[TypeVar],
        literal_parameters: LiteralParameters,
    ) -> GeneralizationRules {
        let pinnable: FxHashSet<TypeVar> = pinnable.iter().copied().collect();
        GeneralizationRules::new(pinnable, literal_parameters, Rc::default())
    }

    pub(in crate::types) fn function(parameters: Vec<Type>, result: Type) -> TypedExpr {
        let params = (parameters.iter())
            .map(|ty| TypedBinder {
                binding: BindingId::from_index(0),
                ty: ty.clone(),
                span: Self::span(),
                annotated: false,
                written_view: false,
                bound_by: None,
            })
            .collect();
        let lambda = TypedLambda {
            params,
            body: TypedBlock { items: Vec::new() },
            wraps: None,
            kind: ClosureKind::Fn,
            facts: ClosureFacts::default(),
        };
        TypedExpr {
            kind: TypedExprKind::Fn(Rc::new(lambda)),
            ty: Type::Function(ClosureKind::Fn, parameters, Box::new(result)),
            span: Self::span(),
        }
    }

    pub(in crate::types) fn int() -> Type {
        Type::Primitive(PrimitiveType::I64)
    }

    pub(in crate::types) fn member(value: &TypedExpr) -> (BindingId, &TypedExpr) {
        (BindingId::from_index(0), value)
    }

    fn var_of(value: Type) -> TypeVar {
        let Type::Var(var) = value else {
            unreachable!("fresh makes a variable")
        };
        var
    }

    pub(in crate::types) fn named_binding() -> BindingId {
        BindingId::from_index(0)
    }

    pub(in crate::types) fn span() -> Span {
        Span::new(SourceId::new(0), 0..0)
    }
}
