use knave_expand::mangle::NameMangler;
use rustc_hash::FxHashSet;

use super::emitted_types::EmittedTypes;
use super::fresh_lifetimes::FreshLifetimes;
use super::generic_declarations::GenericDeclarations;
use super::helper_generics::HelperGenerics;
use super::literal_generics::LiteralGenerics;
use super::local_closures::LocalClosures;
use super::nested_generics::NestedGenerics;
use super::types::{LifetimeScope, RustTypes, SelfNames, TypePosition};
use crate::core::{BindingId, ClosureKind};
use crate::types::{
    OpaqueTypes, Type, TypedBinder, TypedExpr, TypedExprKind, TypedLambda, TypedProgram,
};

pub(super) struct TiedSignature {
    kind: ClosureKind,
    lifetimes: Vec<String>,
    generics: HelperGenerics,
    parameters: Vec<String>,
    result: String,
    has_opaque_result: bool,
    precise_capture: String,
}

impl TiedSignature {
    const CLOSURE: &'static str = "closure";

    pub(super) fn helper_name(closure: &str) -> String {
        format!("{}_signature", NameMangler::local(closure))
    }

    pub(super) fn has_opaque_result(&self) -> bool {
        self.has_opaque_result
    }

    pub(super) fn helper(&self, name: &str) -> String {
        let closure = Self::CLOSURE;
        let bound = self.bound();
        let closure_type = self.generics.closure_type(&bound);
        let declared = self.generics.before_closure_type(closure_type, &bound);
        format!(
            "fn {name}{declared}({closure}: {closure_type}) -> {closure_type}{} {{ {closure} }}",
            self.generics.where_clause()
        )
    }

    pub(super) fn call_head(&self, helper: &str) -> String {
        format!("{helper}{}(", self.generics.turbofish())
    }

    pub(super) fn function_header(&self, name: &str, parameters: &[String]) -> String {
        let declared = self.generics.after_lifetimes(&self.lifetimes);
        let parameters: Vec<String> = parameters
            .iter()
            .zip(&self.parameters)
            .map(|(parameter, ty)| format!("{parameter}: {ty}"))
            .collect();
        format!(
            "fn {name}{declared}({}) -> {}{}{} ",
            parameters.join(", "),
            self.result,
            self.precise_capture,
            self.generics.where_clause()
        )
    }

    fn bound(&self) -> String {
        format!(
            "for<{}> {}({}) -> {}",
            self.lifetimes.join(", "),
            self.kind.keyword(),
            self.parameters.join(", "),
            self.result
        )
    }
}

pub(super) struct TiedSignatures<'a> {
    program: &'a TypedProgram,
    emitted: EmittedTypes<'a>,
    outer_types: RustTypes<'a>,
    helper_types: RustTypes<'a>,
}

struct TiedClosure<'e> {
    value: &'e TypedExpr,
    lambda: &'e TypedLambda,
    result: &'e Type,
    local_closures: &'e LocalClosures<'e>,
    tied_lifetime: Option<String>,
    fresh: FreshLifetimes,
}

impl<'a> TiedSignatures<'a> {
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
        local_closures: &LocalClosures,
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
            local_closures,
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
                && self.lifetime_positions_of(parameter, closure.local_closures) > 0
        })
    }

    fn elision_cannot_tie(&self, closure: &TiedClosure) -> bool {
        self.program.function_type_returns_borrow(closure.result)
            && self.lifetime_positions(closure) > 1
    }

    fn lifetime_positions(&self, closure: &TiedClosure) -> usize {
        (closure.lambda.params.iter())
            .map(|parameter| self.lifetime_positions_of(parameter, closure.local_closures))
            .sum()
    }

    fn lifetime_positions_of(
        &self,
        parameter: &TypedBinder,
        local_closures: &LocalClosures,
    ) -> usize {
        match local_closures.parameter_borrow(parameter.binding) {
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
        TiedSignature {
            kind,
            parameters: self.parameter_types(closure),
            result: self.helper_types.show_in(closure.result, position, &scope),
            lifetimes: closure.fresh.issued(),
            generics: self.generics(closure.value),
            has_opaque_result: position == TypePosition::Signature,
            precise_capture: self.precise_capture(closure),
        }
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
                self.parameter_type(parameter, closure.local_closures, lifetime)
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
        local_closures: &LocalClosures,
        lifetime: Option<String>,
    ) -> String {
        local_closures
            .borrowed_function_type(parameter, &self.helper_types, lifetime.as_deref())
            .unwrap_or_else(|| {
                let scope = LifetimeScope::default().with_elided(lifetime);
                (self.helper_types).show_in(&parameter.ty, TypePosition::Value, &scope)
            })
    }

    fn generics(&self, closure: &TypedExpr) -> HelperGenerics {
        let params = NestedGenerics::of(self.program, &closure.ty);
        let bounds = GenericDeclarations::new(self.program, self.emitted, &self.helper_types);
        let names = |types: &RustTypes| params.iter().map(|param| types.name_of(param)).collect();
        HelperGenerics::new(
            bounds.each(&params, &closure.ty, &LiteralGenerics::of(closure)),
            names(&self.outer_types),
            bounds.where_clause(&params),
        )
    }
}
