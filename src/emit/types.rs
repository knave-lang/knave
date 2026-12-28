mod lifetimes;
mod result_clause;
mod self_names;
mod text;
mod type_paths;
mod value_use;
mod written_generics;

use std::rc::Rc;

use super::emitted_types::EmittedTypes;
use super::fresh_lifetimes::FreshLifetimes;
use super::plan::EmitPlan;
use crate::core::{BindingId, ModuleId, ReferenceKind};
use crate::types::{GenericId, Type, TypedProgram};
use text::{BoundPaths, FunctionParts, FunctionTypes, NamedTypes, ProjectedTypes};

pub(super) use lifetimes::{
    HiddenBorrows, LifetimeNames, LifetimeScope, OuterReference, TypePlace, TypePosition,
};
pub(super) use result_clause::ResultClause;
pub(super) use self_names::SelfNames;
pub(super) use text::TypeSpelling;
pub(super) use type_paths::TypePaths;
pub(super) use written_generics::WrittenGenerics;

pub struct RustTypes<'a> {
    program: &'a TypedProgram,
    paths: TypePaths<'a>,
    self_names: SelfNames,
    lifetimes_in_scope: Option<Rc<FreshLifetimes>>,
}

impl<'a> RustTypes<'a> {
    pub const INFERRED: &'static str = NamedTypes::INFERRED;

    pub fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>, module: ModuleId) -> Self {
        Self {
            program,
            paths: TypePaths::new(program, plan, module),
            self_names: SelfNames::Keyword,
            lifetimes_in_scope: None,
        }
    }

    pub fn avoiding_lifetimes(mut self, lifetimes_in_scope: Option<Rc<FreshLifetimes>>) -> Self {
        self.lifetimes_in_scope = lifetimes_in_scope;
        self
    }

    pub(super) fn naming_self(&self, self_names: SelfNames) -> Self {
        Self {
            self_names,
            lifetimes_in_scope: self.lifetimes_in_scope.clone(),
            ..*self
        }
    }

    pub fn show(&self, shown: &Type, position: TypePosition) -> String {
        self.show_at(shown, &TypePlace::new(position, &LifetimeScope::default()))
    }

    pub fn borrowed_function(
        &self,
        borrow: ReferenceKind,
        function: &Type,
        enclosing_lifetime: Option<&str>,
    ) -> Option<String> {
        let Type::Function(_, parameters, result) = function else {
            return None;
        };
        let parts = FunctionParts { parameters, result };
        Some((self.function_types()).show_borrowed(borrow, &parts, enclosing_lifetime))
    }

    pub(super) fn written_generics<'t>(&'t self, emitted: EmittedTypes<'t>) -> WrittenGenerics<'t> {
        WrittenGenerics::new(emitted, self.self_names, self.bound_paths())
    }

    fn generic(&self, generic: GenericId) -> String {
        if let Some(name) = self.program.associated_generics.get(&generic) {
            return self.self_names.associated(name);
        }
        (self.program.generics.get(&generic)).map_or_else(
            || Self::INFERRED.to_string(),
            |param| self.self_names.name_of(param),
        )
    }

    fn named(&self, binding: BindingId, arguments: &[Type], place: &TypePlace) -> String {
        let traits = self.program.declarations.traits().table();
        if traits.projections().is_projection(binding) {
            ProjectedTypes::new(self.program, self.bound_paths(), self)
                .show(binding, arguments, place)
        } else {
            NamedTypes::new(self.program, self.paths, self).show(binding, arguments, place)
        }
    }

    fn bound_paths(&self) -> BoundPaths<'_> {
        BoundPaths::new(self.program, self.paths, self)
    }

    fn function_types(&self) -> FunctionTypes<'_> {
        let around = (self.lifetimes_in_scope.as_ref()).map(|lifetimes| lifetimes.taken());
        FunctionTypes::new(self.program, self, around.unwrap_or_default())
    }
}

impl TypeSpelling for RustTypes<'_> {
    fn show_at(&self, shown: &Type, place: &TypePlace) -> String {
        match shown {
            Type::Var(_) => Self::INFERRED.to_string(),
            Type::Generic(generic) => self.generic(*generic),
            Type::TraitObject(binding) => format!("dyn {}", self.paths.of_trait(*binding)),
            Type::Primitive(primitive) => primitive.names().rust().to_string(),
            Type::Named(binding, arguments) => self.named(*binding, arguments, place),
            Type::Function(kind, parameters, result) => {
                let parts = FunctionParts { parameters, result };
                self.function_types().show(*kind, &parts, place)
            }
            Type::Ref(lifetime, inner) => {
                let lifetime = place.reference_lifetime(*lifetime, self.program);
                format!(
                    "&{lifetime}{}",
                    self.show_at(inner, &place.behind_reference())
                )
            }
            Type::Mut(lifetime, inner) => {
                let lifetime = place.reference_lifetime(*lifetime, self.program);
                format!(
                    "&{lifetime}mut {}",
                    self.show_at(inner, &place.behind_reference())
                )
            }
        }
    }
}
