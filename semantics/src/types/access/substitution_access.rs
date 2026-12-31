use std::rc::Rc;

use super::DeclarationAccess;
use crate::core::{BindingId, ClosureKind, Expr, FieldLabel, VariantInfo};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::entry_success::EntrySuccess;
use crate::types::expectation::Expectation;
use crate::types::forms::{
    CalleeFunctions, LiteralChecks, LiteralKinds, LiteralUnknowns, OpenUnknowns, ParameterSharing,
    ReferenceLayers, ShallowResolution, TypeCoercions, TypeDisplays, TypeFitting, TypeUnification,
    UnificationTrials, UnknownResolution, Unknowns, VariantOwners, VariantSites,
};
use crate::types::function_shape::FunctionShape;
use crate::types::passing::SharedVariables;
use crate::types::peeling::ReferencePeeling;
use crate::types::problems::TypeProblems;
use crate::types::ty::{Type, TypeVar};
use crate::types::typed::TypedExpr;
use crate::types::unification::Unification;
use crate::types::unification_trial::UnificationTrial;
use crate::types::unifier::{LiteralKind, Unifier, UnifyError};
use crate::types::variable_linking::VariableLinking;
use crate::types::variant_candidates::VariantCandidates;
use crate::types::variant_site::VariantSite;

pub(in crate::types) trait SubstitutionAccess {
    fn unifier(&self) -> &Unifier;
    fn unifier_mut(&mut self) -> &mut Unifier;
    fn unification(&mut self) -> Unification<'_>;
    fn variant_candidates(&mut self) -> VariantCandidates<'_>;
    fn variable_linking(&mut self) -> VariableLinking<'_>;
    fn entry_success(&mut self) -> EntrySuccess<'_>;
}

impl<C: SubstitutionAccess> Unknowns for C {
    fn fresh(&mut self) -> Type {
        self.unifier_mut().variables().fresh()
    }
}

impl<C: SubstitutionAccess> LiteralUnknowns for C {
    fn fresh_literal(&mut self, kind: LiteralKind) -> Type {
        self.unifier_mut().variables().fresh_literal(kind)
    }
}

impl<C: SubstitutionAccess> UnknownResolution for C {
    fn resolve(&self, value: &Type) -> Type {
        self.unifier().substitution().resolve(value)
    }
}

impl<C: SubstitutionAccess> ShallowResolution for C {
    fn shallow(&self, value: &Type) -> Type {
        self.unifier().substitution().shallow(value)
    }
}

impl<C: SubstitutionAccess> OpenUnknowns for C {
    fn is_open(&self, value: &Type) -> bool {
        matches!(value, Type::Var(var) if self.literal_kind(*var).is_none())
    }
}

impl<C: SubstitutionAccess> LiteralChecks for C {
    fn is_literal(&self, value: &Type) -> bool {
        matches!(value, Type::Var(var) if self.literal_kind(*var).is_some())
    }
}

impl<C: SubstitutionAccess> LiteralKinds for C {
    fn literal_kind(&self, var: TypeVar) -> Option<LiteralKind> {
        self.unifier().substitution().literal_kind(var)
    }
}

impl<C: SubstitutionAccess> ReferenceLayers for C {
    fn referent(&self, ty: &Type) -> Type {
        let (referent, _) = ReferencePeeling::new(self.unifier()).peel(ty);
        referent
    }
}

impl<C: SubstitutionAccess> TypeUnification for C {
    fn unify(&mut self, left: &Type, right: &Type, span: Span) -> Result<(), UnifyError> {
        self.unifier_mut().unify(left, right, span)
    }
}

impl<C: SubstitutionAccess> TypeFitting for C {
    fn fit(
        &mut self,
        expectation: Expectation,
        found: &Type,
        span: Span,
    ) -> Result<(), Diagnostic> {
        self.unification().expect(expectation, found, span)
    }
}

impl<C: SubstitutionAccess> TypeCoercions for C {
    fn coerces(&mut self, expected: &Type, found: &Type, span: Span) -> bool {
        self.unification().coerces(expected, found, span)
    }
}

impl<C: SubstitutionAccess> TypeDisplays for C {
    fn describe(&mut self, ty: &Type) -> String {
        self.unification().describe(ty)
    }
}

impl<C: SubstitutionAccess> CalleeFunctions for C {
    fn expect_function(
        &mut self,
        callee: &TypedExpr,
        argument_count: usize,
    ) -> Result<FunctionShape, Diagnostic> {
        match self.shallow(&callee.ty) {
            Type::Function(_, parameters, result) => Ok(FunctionShape {
                parameters,
                result: *result,
            }),
            unknown if self.is_open(&unknown) => {
                let parameters: Vec<Type> = (0..argument_count).map(|_| self.fresh()).collect();
                let result = self.fresh();
                let shape = Type::Function(
                    ClosureKind::Fn,
                    parameters.clone(),
                    Box::new(result.clone()),
                );
                self.fit(Expectation::plain(&shape), &callee.ty, callee.span)?;
                Ok(FunctionShape { parameters, result })
            }
            other => Err(TypeProblems::not_a_function(
                &self.describe(&other),
                callee.span,
            )),
        }
    }
}

impl<C: SubstitutionAccess> VariantOwners for C {
    fn variant_owner(&mut self, variant: BindingId) -> BindingId {
        self.variant_candidates().variant_info(variant).owner
    }

    fn variant_name(&mut self, variant: BindingId) -> Rc<str> {
        self.variant_candidates().variant_name(variant).into()
    }
}

impl<C: SubstitutionAccess + DeclarationAccess> VariantSites for C {
    fn variant_site(&mut self, binding: BindingId, hint: Option<&Expectation>) -> VariantSite {
        self.variant_candidates().variant_site(binding, hint)
    }

    fn is_result_ok(&self, info: VariantInfo) -> bool {
        let enums = &self.declarations().types().enums;
        enums.variant_shape(info).is_result_ok()
    }

    fn field_labels(
        &self,
        info: VariantInfo,
        given: &[(FieldLabel, Expr)],
    ) -> Option<Vec<Rc<str>>> {
        let enums = &self.declarations().types().enums;
        enums.variant_shape(info).field_labels(given)
    }
}

impl<C: SubstitutionAccess + DeclarationAccess> UnificationTrials for C {
    fn could_unify(&self, left: &Type, right: &Type, span: Span) -> bool {
        let projections = self.declarations().traits().table.projections();
        UnificationTrial::new(self.unifier(), projections).accepts(left, right, span)
    }
}

impl<C: SubstitutionAccess + DeclarationAccess> ParameterSharing for C {
    fn shared_variables(&self, parameters: &[Type]) -> SharedVariables {
        let traits = &self.declarations().traits().table;
        SharedVariables::of(parameters, self.unifier(), traits)
    }
}
