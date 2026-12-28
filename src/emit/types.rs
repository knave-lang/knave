mod lifetimes;
mod result_clause;
mod self_names;
mod type_paths;

use std::rc::Rc;

use knave_expand::mangle::NameMangler;

use super::field_trait_path::FieldTraitPath;
use super::fresh_lifetimes::FreshLifetimes;
use super::function_borrow::FunctionBorrow;
use super::plan::EmitPlan;
use crate::core::{BindingId, ModuleId, Piece, ReferenceKind};
use crate::ownership::OpaqueBorrows;
use crate::types::{
    Bound, ClosureKind, GenericId, GenericParam, Lifetime, RustType, TraitTable, Type, TypedProgram,
};

pub(super) use lifetimes::{
    HiddenBorrows, LifetimeNames, LifetimeScope, OuterReference, ResultBorrow, TypePlace,
    TypePosition,
};
pub(super) use result_clause::ResultClause;
pub(super) use self_names::SelfNames;
pub(super) use type_paths::TypePaths;

pub struct RustTypes<'a> {
    program: &'a TypedProgram,
    traits: &'a TraitTable,
    paths: TypePaths<'a>,
    module: ModuleId,
    self_names: SelfNames,
    lifetimes_in_scope: Option<Rc<FreshLifetimes>>,
}

impl<'a> RustTypes<'a> {
    pub const INFERRED: &'static str = "_";
    const ELIDED_LIFETIME_ARGUMENT: &'static str = "'_";

    pub fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>, module: ModuleId) -> Self {
        Self {
            program,
            traits: program.declarations.traits().table(),
            paths: TypePaths::new(program, plan, module),
            module,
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

    fn generic(&self, generic: GenericId) -> String {
        if let Some(name) = self.program.associated_generics.get(&generic) {
            return self.self_names.associated(name);
        }
        self.program
            .generics
            .get(&generic)
            .map_or_else(|| "_".to_string(), |param| self.name_of(param))
    }

    pub(super) fn name_of(&self, param: &GenericParam) -> String {
        self.self_names.name_of(param)
    }

    pub(super) fn show_at(&self, shown: &Type, place: &TypePlace) -> String {
        match shown {
            Type::Var(_) => Self::INFERRED.to_string(),
            Type::Generic(generic) => self.generic(*generic),
            Type::TraitObject(binding) => format!("dyn {}", self.paths.of_trait(*binding)),
            Type::Primitive(primitive) => primitive.names().rust().to_string(),
            Type::Named(binding, arguments) => self.named(*binding, arguments, place),
            Type::Function(kind, parameters, result) => {
                self.function(*kind, (parameters, result), place)
            }
            Type::Ref(lifetime, inner) => self.reference(*lifetime, ("", inner), place),
            Type::Mut(lifetime, inner) => self.reference(*lifetime, ("mut ", inner), place),
        }
    }

    fn reference(
        &self,
        lifetime: Lifetime,
        (mutability, inner): (&str, &Type),
        place: &TypePlace,
    ) -> String {
        format!(
            "&{}{mutability}{}",
            place.reference_lifetime(lifetime, self.program),
            self.show_at(inner, &place.behind_reference())
        )
    }

    pub(super) fn trait_path(&self, bound: &Bound) -> Option<String> {
        let rust_trait = self.traits.get(bound.binding)?;
        if rust_trait.reads_field {
            return FieldTraitPath::new(self.program).of(bound.binding, self.module);
        }
        let path = rust_trait.path.to_string();
        Some(match (&bound.argument, &rust_trait.associated) {
            (Some(Type::Generic(argument)), Some(_)) if self.is_associated(*argument) => path,
            (Some(argument), Some(associated)) => format!(
                "{path}<{} = {}>",
                NameMangler::type_name(associated),
                self.show(argument, TypePosition::Value)
            ),
            (Some(argument), None) => {
                format!("{path}<{}>", self.show(argument, TypePosition::Value))
            }
            (None, _) => path,
        })
    }

    fn is_associated(&self, generic: GenericId) -> bool {
        self.program.associated_generics.contains_key(&generic)
    }

    fn named(&self, binding: BindingId, arguments: &[Type], place: &TypePlace) -> String {
        if self.traits.projections().is_projection(binding) {
            return self.projection(binding, arguments, place);
        }
        match self.program.declarations.types().rust_types().get(binding) {
            Some(rust_type) => self.rust_type(rust_type, arguments, place),
            None => {
                let lifetime = place
                    .lifetime_name(Lifetime::Elided, self.program)
                    .unwrap_or_else(|| Self::ELIDED_LIFETIME_ARGUMENT.to_string());
                let mut shown = vec![lifetime; self.lifetime_parameter_count(binding)];
                let inner = place.inner();
                shown.extend(
                    arguments
                        .iter()
                        .map(|argument| self.show_at(argument, &inner)),
                );
                Self::applied(self.paths.of_type(binding), &shown)
            }
        }
    }

    fn projection(&self, binding: BindingId, arguments: &[Type], place: &TypePlace) -> String {
        let projections = self.traits.projections();
        let projected = Type::Named(binding, arguments.to_vec());
        if let Some(normalized) = projections.normalize(&projected) {
            return self.show_at(&normalized, place);
        }
        let associated = projections
            .associated(binding)
            .expect("a projection names a declared associated type");
        let owner = &arguments[0];
        let trait_path = self
            .owner_bound(owner, associated.trait_binding)
            .and_then(|bound| self.trait_path(bound))
            .unwrap_or_else(|| self.paths.of_trait(associated.trait_binding));
        format!(
            "<{} as {trait_path}>::{}",
            self.show_at(owner, &place.inner()),
            associated.rust_name
        )
    }

    fn owner_bound(&self, owner: &Type, trait_binding: BindingId) -> Option<&Bound> {
        let Type::Generic(generic) = owner else {
            return None;
        };
        self.program
            .generics
            .get(generic)?
            .bounds
            .iter()
            .find(|bound| bound.binding == trait_binding)
    }

    fn rust_type(&self, rust_type: &RustType, arguments: &[Type], place: &TypePlace) -> String {
        let inside = if rust_type.is_opaque() {
            place.inside_opaque_type(|| self.hold_elided_borrow(arguments))
        } else {
            Some(place.inner())
        };
        let Some(inside) = inside else {
            return Self::INFERRED.to_string();
        };
        let template = rust_type.template_for(arguments.first());
        template
            .pieces()
            .iter()
            .map(|piece| match piece {
                Piece::Literal(text) => text.to_string(),
                Piece::Placeholder { index, .. } => self.show_at(&arguments[*index], &inside),
                Piece::TypePlaceholder { .. }
                | Piece::TypeNamePlaceholder { .. }
                | Piece::BinderPlaceholder { .. }
                | Piece::FormatPlaceholder { .. } => Self::INFERRED.to_string(),
            })
            .collect()
    }

    fn hold_elided_borrow(&self, arguments: &[Type]) -> bool {
        let borrows = OpaqueBorrows::new(self.program);
        (arguments.iter()).any(|argument| borrows.holds_elided_borrow(argument))
    }

    fn lifetime_parameter_count(&self, binding: BindingId) -> usize {
        let types = self.program.declarations.types();
        let lifetimes = types
            .structs()
            .get(binding)
            .map(|definition| &definition.lifetimes)
            .or_else(|| {
                types
                    .enums()
                    .get(binding)
                    .map(|definition| &definition.lifetimes)
            });
        lifetimes.map_or(0, |lifetimes| {
            if lifetimes.is_empty() {
                usize::from(self.program.definition_holds_borrow(binding))
            } else {
                lifetimes.len()
            }
        })
    }

    fn applied(path: String, arguments: &[String]) -> String {
        if arguments.is_empty() {
            return path;
        }
        format!("{path}<{}>", arguments.join(", "))
    }

    fn function(
        &self,
        kind: ClosureKind,
        (parameters, result): (&[Type], &Type),
        place: &TypePlace,
    ) -> String {
        let function = place.function(ResultBorrow::of(self.program, parameters, result));
        let binder = function.binder(&self.lifetimes_around());
        let keyword = function.keyword(kind, &Self::quantifier(binder.as_deref()));
        let shape = self.function_shape(parameters, result, &function.inside(binder));
        format!("{keyword}{shape}")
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
        let position = TypePosition::of_closure_parameter(enclosing_lifetime);
        let scope = LifetimeScope::naming_elided(enclosing_lifetime.map(str::to_string));
        let function = TypePlace::new(position, &scope).function(ResultBorrow::of(
            self.program,
            parameters,
            result,
        ));
        let binder = function.binder(&self.lifetimes_around());
        let object = FunctionBorrow::new(borrow).trait_object(&Self::quantifier(binder.as_deref()));
        let shape = self.function_shape(parameters, result, &function.inside(binder));
        Some(format!("{object}{shape}"))
    }

    fn lifetimes_around(&self) -> Vec<String> {
        (self.lifetimes_in_scope.as_ref()).map_or_else(Vec::new, |lifetimes| lifetimes.taken())
    }

    fn quantifier(binder: Option<&str>) -> String {
        binder.map_or_else(String::new, |lifetime| format!("for<{lifetime}> "))
    }

    fn function_shape(&self, parameters: &[Type], result: &Type, scope: &LifetimeScope) -> String {
        let place = TypePlace::new(TypePosition::Value, scope);
        let parameters: Vec<String> = parameters
            .iter()
            .map(|parameter| self.show_at(parameter, &place))
            .collect();
        let result = ResultClause::of(result, |result| self.show_at(result, &place));
        format!("({}){result}", parameters.join(", "))
    }
}
