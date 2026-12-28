use knave_expand::mangle::NameMangler;

use super::type_spelling::TypeSpelling;
use crate::core::BindingId;
use crate::emit::runtime_supertraits::RuntimeSupertraits;
use crate::emit::types::lifetimes::{LifetimeScope, TypePlace, TypePosition};
use crate::emit::types::type_paths::TypePaths;
use crate::types::{Bound, GenericId, GenericParam, TraitTable, Type, TypedProgram};

pub(in crate::emit::types) struct BoundPaths<'t> {
    program: &'t TypedProgram,
    traits: &'t TraitTable,
    paths: TypePaths<'t>,
    types: &'t dyn TypeSpelling,
}

impl<'t> BoundPaths<'t> {
    const SIZED_TRAITS: [&'static str; 3] = ["Clone", "Copy", "Default"];

    pub(in crate::emit::types) fn new(
        program: &'t TypedProgram,
        paths: TypePaths<'t>,
        types: &'t dyn TypeSpelling,
    ) -> Self {
        Self {
            program,
            traits: program.declarations.traits().table(),
            paths,
            types,
        }
    }

    pub(in crate::emit::types) fn of_owner(
        &self,
        owner: &Type,
        trait_binding: BindingId,
    ) -> String {
        self.owner_bound(owner, trait_binding)
            .and_then(|bound| self.of_bound(bound))
            .unwrap_or_else(|| self.paths.of_trait(trait_binding))
    }

    pub(in crate::emit::types) fn of_generic(&self, generic: GenericId) -> Vec<String> {
        (self.program.generics.get(&generic)).map_or_else(Vec::new, |param| self.of_param(param))
    }

    pub(in crate::emit::types) fn of_param(&self, param: &GenericParam) -> Vec<String> {
        let mut paths = self.declared(param);
        self.add_implied(param, &mut paths);
        paths
    }

    pub(in crate::emit::types) fn require_sized(&self, param: &GenericParam) -> bool {
        (param.bounds.iter().chain(self.implied(param))).any(|bound| self.requires_sized(bound))
    }

    fn owner_bound(&self, owner: &Type, trait_binding: BindingId) -> Option<&Bound> {
        let Type::Generic(generic) = owner else {
            return None;
        };
        let mut bounds = self.program.generics.get(generic)?.bounds.iter();
        bounds.find(|bound| bound.binding == trait_binding)
    }

    fn declared(&self, param: &GenericParam) -> Vec<String> {
        param
            .bounds
            .iter()
            .filter(|bound| {
                !param.bounds.iter().any(|other| {
                    other.binding != bound.binding && self.traits.implies(other, bound, param.id)
                })
            })
            .filter_map(|bound| self.of_bound(bound))
            .collect()
    }

    fn add_implied(&self, param: &GenericParam, paths: &mut Vec<String>) {
        let is_declared = |implied: &Bound| {
            (param.bounds.iter()).any(|bound| self.traits.implies(bound, implied, param.id))
        };
        for implied in self.implied(param).filter(|implied| !is_declared(implied)) {
            if let Some(path) = self.of_bound(implied)
                && !RuntimeSupertraits::cover(&path, paths)
            {
                paths.push(path);
            }
        }
    }

    fn implied(&self, param: &GenericParam) -> impl Iterator<Item = &'t Bound> {
        self.program
            .implied_bounds
            .get(&param.id)
            .into_iter()
            .flatten()
    }

    fn of_bound(&self, bound: &Bound) -> Option<String> {
        let rust_trait = self.traits.get(bound.binding)?;
        if rust_trait.reads_field {
            return self.paths.of_field_trait(bound.binding);
        }
        let path = &rust_trait.path;
        Some(match (&bound.argument, &rust_trait.associated) {
            (None, _) => path.to_string(),
            (Some(Type::Generic(argument)), Some(_)) if self.is_associated(*argument) => {
                path.to_string()
            }
            (Some(argument), Some(associated)) => format!(
                "{path}<{} = {}>",
                NameMangler::type_name(associated),
                self.show(argument)
            ),
            (Some(argument), None) => format!("{path}<{}>", self.show(argument)),
        })
    }

    fn is_associated(&self, generic: GenericId) -> bool {
        self.program.associated_generics.contains_key(&generic)
    }

    fn show(&self, argument: &Type) -> String {
        let scope = LifetimeScope::default();
        let place = TypePlace::new(TypePosition::Value, &scope);
        self.types.show_at(argument, &place)
    }

    fn requires_sized(&self, bound: &Bound) -> bool {
        self.traits.get(bound.binding).is_some_and(|rust_trait| {
            Self::SIZED_TRAITS.contains(&rust_trait.path.as_ref())
                || RuntimeSupertraits::of(&rust_trait.path).contains(&"Copy")
        })
    }
}
