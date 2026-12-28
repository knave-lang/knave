use super::type_spelling::TypeSpelling;
use crate::core::ReferenceKind;
use crate::emit::function_borrow::FunctionBorrow;
use crate::emit::types::lifetimes::{
    FunctionPlace, LifetimeScope, ResultBorrow, TypePlace, TypePosition,
};
use crate::emit::types::result_clause::ResultClause;
use crate::types::{ClosureKind, Type, TypedProgram};

pub(in crate::emit::types) struct FunctionParts<'t> {
    pub parameters: &'t [Type],
    pub result: &'t Type,
}

pub(in crate::emit::types) struct FunctionTypes<'t> {
    program: &'t TypedProgram,
    types: &'t dyn TypeSpelling,
    lifetimes_around: Vec<String>,
}

impl<'t> FunctionTypes<'t> {
    pub(in crate::emit::types) fn new(
        program: &'t TypedProgram,
        types: &'t dyn TypeSpelling,
        lifetimes_around: Vec<String>,
    ) -> Self {
        Self {
            program,
            types,
            lifetimes_around,
        }
    }

    pub(in crate::emit::types) fn show(
        &self,
        kind: ClosureKind,
        parts: &FunctionParts,
        place: &TypePlace,
    ) -> String {
        let function = self.function_place(parts, place);
        let binder = function.binder(&self.lifetimes_around);
        let keyword = function.keyword(kind, &Self::quantifier(binder.as_deref()));
        format!("{keyword}{}", self.shape(parts, &function.inside(binder)))
    }

    pub(in crate::emit::types) fn show_borrowed(
        &self,
        borrow: ReferenceKind,
        parts: &FunctionParts,
        enclosing_lifetime: Option<&str>,
    ) -> String {
        let position = TypePosition::of_closure_parameter(enclosing_lifetime);
        let scope = LifetimeScope::naming_elided(enclosing_lifetime.map(str::to_string));
        let function = self.function_place(parts, &TypePlace::new(position, &scope));
        let binder = function.binder(&self.lifetimes_around);
        let object = FunctionBorrow::new(borrow).trait_object(&Self::quantifier(binder.as_deref()));
        format!("{object}{}", self.shape(parts, &function.inside(binder)))
    }

    fn function_place(&self, parts: &FunctionParts, place: &TypePlace) -> FunctionPlace {
        place.function(ResultBorrow::of(
            self.program,
            parts.parameters,
            parts.result,
        ))
    }

    fn quantifier(binder: Option<&str>) -> String {
        binder.map_or_else(String::new, |lifetime| format!("for<{lifetime}> "))
    }

    fn shape(&self, parts: &FunctionParts, scope: &LifetimeScope) -> String {
        let place = TypePlace::new(TypePosition::Value, scope);
        let parameters: Vec<String> = (parts.parameters.iter())
            .map(|parameter| self.types.show_at(parameter, &place))
            .collect();
        let result = ResultClause::of(parts.result, |result| self.types.show_at(result, &place));
        format!("({}){result}", parameters.join(", "))
    }
}
