use rustc_hash::FxHashSet;

use super::self_names::SelfNames;
use super::text::BoundPaths;
use super::value_use::ValueUse;
use crate::emit::emitted_types::EmittedTypes;
use crate::emit::runtime_supertraits::RuntimeSupertraits;
use crate::types::{GenericId, GenericParam, Scheme, Type};

pub(in crate::emit) struct WrittenGenerics<'t> {
    emitted: EmittedTypes<'t>,
    self_names: SelfNames,
    bounds: BoundPaths<'t>,
}

impl<'t> WrittenGenerics<'t> {
    const MAYBE_UNSIZED: &'static str = "?Sized";
    const PREDICATE_SUBJECT: &'static str = "{0}";
    const NUMBER_TRAIT: &'static str = "crate::rt::Number";

    pub(super) fn new(
        emitted: EmittedTypes<'t>,
        self_names: SelfNames,
        bounds: BoundPaths<'t>,
    ) -> Self {
        Self {
            emitted,
            self_names,
            bounds,
        }
    }

    pub(in crate::emit) fn arguments(&self, params: &[GenericParam]) -> Vec<String> {
        (params.iter())
            .map(|param| self.self_names.name_of(param))
            .collect()
    }

    pub(in crate::emit) fn of_scheme(
        &self,
        scheme: &Scheme,
        literal_generics: &FxHashSet<GenericId>,
    ) -> String {
        self.list(&scheme.params, &scheme.body, literal_generics)
    }

    pub(in crate::emit) fn of_implementor(
        &self,
        params: &[GenericParam],
        implementor: &Type,
    ) -> String {
        self.list(params, implementor, &FxHashSet::default())
    }

    fn list(
        &self,
        params: &[GenericParam],
        signature: &Type,
        literal_generics: &FxHashSet<GenericId>,
    ) -> String {
        if params.is_empty() {
            return String::new();
        }
        let declared = self.each(params, signature, literal_generics);
        format!("<{}>", declared.join(", "))
    }

    pub(in crate::emit) fn each(
        &self,
        params: &[GenericParam],
        signature: &Type,
        literal_generics: &FxHashSet<GenericId>,
    ) -> Vec<String> {
        params
            .iter()
            .map(|param| self.generic_declaration(param, signature, literal_generics))
            .collect()
    }

    pub(in crate::emit) fn where_clause(&self, params: &[GenericParam]) -> String {
        let predicates: Vec<String> = params
            .iter()
            .flat_map(|param| {
                let name = self.self_names.name_of(param);
                self.bounds
                    .of_param(param)
                    .into_iter()
                    .filter(|path| Self::is_predicate(path))
                    .map(move |predicate| predicate.replace(Self::PREDICATE_SUBJECT, &name))
            })
            .collect();
        if predicates.is_empty() {
            return String::new();
        }
        format!(" where {}", predicates.join(", "))
    }

    fn generic_declaration(
        &self,
        param: &GenericParam,
        signature: &Type,
        literal_generics: &FxHashSet<GenericId>,
    ) -> String {
        let name = self.self_names.name_of(param);
        let converts_literals = literal_generics.contains(&param.id);
        let mut bounds = self.bounds.of_param(param);
        bounds.retain(|path| !Self::is_predicate(path));
        if converts_literals && !RuntimeSupertraits::cover(Self::NUMBER_TRAIT, &bounds) {
            bounds.push(Self::NUMBER_TRAIT.to_string());
        }
        if !converts_literals && self.needs_maybe_unsized(param, signature) {
            bounds.push(Self::MAYBE_UNSIZED.to_string());
        }
        if bounds.is_empty() {
            name
        } else {
            format!("{name}: {}", bounds.join(" + "))
        }
    }

    fn is_predicate(path: &str) -> bool {
        path.contains(Self::PREDICATE_SUBJECT)
    }

    fn needs_maybe_unsized(&self, param: &GenericParam, signature: &Type) -> bool {
        !ValueUse::of(param.id).is_in(signature)
            && (self.emitted.is_unsized(param.id) || self.self_names.redeclare(param))
            && !self.bounds.require_sized(param)
    }

    pub(in crate::emit) fn is_number(&self, ty: &Type) -> bool {
        match ty {
            Type::Primitive(primitive) => primitive.is_integer() || primitive.is_float(),
            Type::Generic(generic) => {
                RuntimeSupertraits::cover(Self::NUMBER_TRAIT, &self.bounds.of_generic(*generic))
            }
            _ => false,
        }
    }
}
