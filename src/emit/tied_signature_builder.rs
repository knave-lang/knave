use rustc_hash::FxHashSet;

use super::emitted_types::EmittedTypes;
use super::fresh_lifetimes::FreshLifetimes;
use super::helper_generics::HelperGenerics;
use super::literal_generics::LiteralGenerics;
use super::nested_generics::NestedGenerics;
use super::signature_parts::SignatureParts;
use super::tied_signature::TiedSignature;
use super::types::{LifetimeScope, RustTypes, SelfNames};
use super::written_generics::WrittenGenerics;
use crate::core::{BindingId, ClosureKind};
use crate::ownership::BorrowedFunctions;
use crate::types::{
    OpaqueTypes, Type, TypePosition, TypedBinder, TypedExpr, TypedExprKind, TypedLambda,
    TypedProgram,
};

pub(super) struct TiedSignatureBuilder<'a> {
    program: &'a TypedProgram,
    emitted: EmittedTypes<'a>,
    outer_types: RustTypes<'a>,
    helper_types: RustTypes<'a>,
}

struct TiedClosure<'e> {
    value: &'e TypedExpr,
    lambda: &'e TypedLambda,
    result: &'e Type,
    borrowed_functions: &'e BorrowedFunctions<'e>,
    tied_lifetime: Option<String>,
    fresh: FreshLifetimes,
}

impl<'a> TiedSignatureBuilder<'a> {
    pub(super) fn new(
        program: &'a TypedProgram,
        emitted: EmittedTypes<'a>,
        types: RustTypes<'a>,
    ) -> Self {
        Self {
            program,
            emitted,
            helper_types: types.naming_self(SelfNames::Redeclared),
            outer_types: types,
        }
    }

    pub(super) fn of(
        &self,
        value: &TypedExpr,
        borrowed_functions: &BorrowedFunctions,
    ) -> Option<TiedSignature> {
        let (TypedExprKind::Fn(lambda), Type::Function(kind, _, result)) = (&value.kind, &value.ty)
        else {
            return None;
        };
        if self.tied(lambda).is_empty() {
            return None;
        }
        let mut closure = TiedClosure {
            value,
            lambda,
            result,
            borrowed_functions,
            tied_lifetime: None,
            fresh: FreshLifetimes::new(Vec::new()),
        };
        let position = self.result_position(result);
        if position == TypePosition::Value
            || self.leaves_out_a_borrow(&closure)
            || self.elision_cannot_tie(&closure)
        {
            closure.tied_lifetime = Some(closure.fresh.issue());
        }
        Some(self.signature(&closure, *kind, position))
    }

    fn tied(&self, lambda: &TypedLambda) -> FxHashSet<BindingId> {
        self.program.ownership.regions.tied(lambda)
    }

    fn result_position(&self, result: &Type) -> TypePosition {
        let opaque_types = OpaqueTypes::new(self.program.declarations.types().rust_types());
        if opaque_types.is_opaque(result) {
            TypePosition::Signature
        } else {
            TypePosition::Value
        }
    }

    fn leaves_out_a_borrow(&self, closure: &TiedClosure) -> bool {
        let tied = self.tied(closure.lambda);
        (closure.lambda.params.iter()).any(|parameter| {
            !tied.contains(&parameter.binding)
                && self.lifetime_positions_of(parameter, closure.borrowed_functions) > 0
        })
    }

    fn elision_cannot_tie(&self, closure: &TiedClosure) -> bool {
        self.program.function_type_returns_borrow(closure.result)
            && self.lifetime_positions(closure) > 1
    }

    fn lifetime_positions(&self, closure: &TiedClosure) -> usize {
        (closure.lambda.params.iter())
            .map(|parameter| self.lifetime_positions_of(parameter, closure.borrowed_functions))
            .sum()
    }

    fn lifetime_positions_of(
        &self,
        parameter: &TypedBinder,
        borrowed_functions: &BorrowedFunctions,
    ) -> usize {
        match borrowed_functions.parameter_borrow(parameter.binding) {
            Some(_) => 1,
            None => self.program.borrow_lifetimes(&parameter.ty),
        }
    }

    fn signature(
        &self,
        closure: &TiedClosure,
        kind: ClosureKind,
        position: TypePosition,
    ) -> TiedSignature {
        let scope = LifetimeScope::default().with_elided(closure.tied_lifetime.clone());
        TiedSignature::new(SignatureParts {
            kind,
            parameters: self.parameter_types(closure),
            result: self.helper_types.show_in(closure.result, position, &scope),
            lifetimes: closure.fresh.issued(),
            generics: self.generics(closure.value),
            has_opaque_result: position == TypePosition::Signature,
            precise_capture: self.precise_capture(closure),
        })
    }

    fn precise_capture(&self, closure: &TiedClosure) -> String {
        if !self.leaves_out_a_borrow(closure) {
            return String::new();
        }
        let generics = NestedGenerics::of(self.program, &closure.value.ty);
        let captured: Vec<String> = (closure.tied_lifetime.iter().cloned())
            .chain((generics.iter()).map(|generic| self.helper_types.name_of(generic)))
            .collect();
        format!(" + use<{}>", captured.join(", "))
    }

    fn parameter_types(&self, closure: &TiedClosure) -> Vec<String> {
        let tied = self.tied(closure.lambda);
        (closure.lambda.params.iter())
            .map(|parameter| {
                let lifetime = if tied.contains(&parameter.binding) {
                    closure.tied_lifetime.clone()
                } else {
                    self.lifetime_of_its_own(parameter, &closure.fresh)
                };
                self.parameter_type(parameter, closure.borrowed_functions, lifetime)
            })
            .collect()
    }

    fn lifetime_of_its_own(
        &self,
        parameter: &TypedBinder,
        fresh: &FreshLifetimes,
    ) -> Option<String> {
        let Type::Function(_, parameters, result) = &parameter.ty else {
            return None;
        };
        self.program
            .function_type_needs_outer_lifetime(parameters, result)
            .then(|| fresh.issue())
    }

    fn parameter_type(
        &self,
        parameter: &TypedBinder,
        borrowed_functions: &BorrowedFunctions,
        lifetime: Option<String>,
    ) -> String {
        borrowed_functions
            .parameter_borrow(parameter.binding)
            .and_then(|borrow| {
                (self.helper_types).borrowed_function(borrow, &parameter.ty, lifetime.as_deref())
            })
            .unwrap_or_else(|| {
                let scope = LifetimeScope::default().with_elided(lifetime);
                (self.helper_types).show_in(&parameter.ty, TypePosition::Value, &scope)
            })
    }

    fn generics(&self, closure: &TypedExpr) -> HelperGenerics {
        let params = NestedGenerics::of(self.program, &closure.ty);
        let bounds = WrittenGenerics::new(self.program, self.emitted, &self.helper_types);
        let names = |types: &RustTypes| params.iter().map(|param| types.name_of(param)).collect();
        HelperGenerics::new(
            bounds.each(&params, &closure.ty, &LiteralGenerics::of(closure)),
            names(&self.outer_types),
            bounds.where_clause(&params),
        )
    }
}
