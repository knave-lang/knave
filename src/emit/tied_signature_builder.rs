use rustc_hash::FxHashSet;

use super::emitted_types::EmittedTypes;
use super::fresh_lifetimes::FreshLifetimes;
use super::helper_generics::HelperGenerics;
use super::literal_generics::LiteralGenerics;
use super::nested_generics::NestedGenerics;
use super::signature_parts::SignatureParts;
use super::tied_signature::TiedSignature;
use super::types::{LifetimeScope, RustTypes, SelfNames, TypePosition};
use super::written_generics::WrittenGenerics;
use crate::core::BindingId;
use crate::ownership::{BorrowedFunctions, ChangedBorrows, DefinitionLocals};
use crate::types::{TiedClosure, Type, TypedBinder, TypedExpr, TypedLambda, TypedProgram};

pub(super) struct TiedSignatureBuilder<'a> {
    program: &'a TypedProgram,
    emitted: EmittedTypes<'a>,
    outer_types: RustTypes<'a>,
    helper_types: RustTypes<'a>,
}

struct SignedClosure<'e> {
    tied: &'e TiedClosure<'e>,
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
        tied: &TiedClosure,
        definition_locals: &DefinitionLocals,
    ) -> TiedSignature {
        let mut closure = SignedClosure {
            tied,
            borrowed_functions: definition_locals.borrowed_functions(),
            tied_lifetime: None,
            fresh: FreshLifetimes::new(Vec::new()),
        };
        if !tied.is_a_nested_function()
            || self.leaves_out_a_borrow(&closure)
            || self.elision_cannot_tie(&closure)
            || self.a_change_joins_borrows(&closure, definition_locals)
        {
            closure.tied_lifetime = Some(closure.fresh.issue());
        }
        self.signature(&closure)
    }

    fn tied(&self, lambda: &TypedLambda) -> FxHashSet<BindingId> {
        self.program.ownership.regions.tied(lambda)
    }

    fn leaves_out_a_borrow(&self, closure: &SignedClosure) -> bool {
        let tied = self.tied(closure.tied.lambda());
        (closure.tied.lambda().params.iter()).any(|parameter| {
            !tied.contains(&parameter.binding)
                && self.lifetime_positions_of(parameter, closure.borrowed_functions) > 0
        })
    }

    fn elision_cannot_tie(&self, closure: &SignedClosure) -> bool {
        self.program
            .function_type_returns_borrow(closure.tied.result())
            && self.lifetime_positions(closure) > 1
    }

    fn a_change_joins_borrows(
        &self,
        closure: &SignedClosure,
        definition_locals: &DefinitionLocals,
    ) -> bool {
        self.lifetime_positions(closure) > 1
            && ChangedBorrows::within(definition_locals).are_in(closure.tied.lambda())
    }

    fn lifetime_positions(&self, closure: &SignedClosure) -> usize {
        (closure.tied.lambda().params.iter())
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

    fn signature(&self, closure: &SignedClosure) -> TiedSignature {
        let scope = LifetimeScope::default().with_elided(closure.tied_lifetime.clone());
        TiedSignature::new(SignatureParts {
            kind: closure.tied.kind(),
            parameters: self.parameter_types(closure),
            result: self.result_type(closure.tied, &scope),
            lifetimes: closure.fresh.issued(),
            generics: self.generics(closure.tied.value()),
            precise_capture: self.precise_capture(closure),
        })
    }

    fn result_type(&self, tied: &TiedClosure, scope: &LifetimeScope) -> String {
        let position = if tied.is_a_nested_function() {
            TypePosition::Signature
        } else {
            TypePosition::Value
        };
        self.helper_types.show_in(tied.result(), position, scope)
    }

    fn precise_capture(&self, closure: &SignedClosure) -> String {
        if !self.leaves_out_a_borrow(closure) {
            return String::new();
        }
        let generics = NestedGenerics::of(self.program, &closure.tied.value().ty);
        let captured: Vec<String> = (closure.tied_lifetime.iter().cloned())
            .chain((generics.iter()).map(|generic| self.helper_types.name_of(generic)))
            .collect();
        format!(" + use<{}>", captured.join(", "))
    }

    fn parameter_types(&self, closure: &SignedClosure) -> Vec<String> {
        let tied = self.tied(closure.tied.lambda());
        (closure.tied.lambda().params.iter())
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
