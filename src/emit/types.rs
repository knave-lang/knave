use std::borrow::Cow;
use std::rc::Rc;

use knave_expand::mangle::NameMangler;
use rustc_hash::{FxHashMap, FxHashSet};

use super::emitted_types::EmittedTypes;
use super::field_trait_path::FieldTraitPath;
use super::fresh_lifetimes::FreshLifetimes;
use super::function_borrow::FunctionBorrow;
use super::item_lifetimes::ItemLifetimes;
use super::outer_reference::OuterReference;
use super::plan::EmitPlan;
use crate::core::{BindingId, ModuleId, Piece, ReferenceKind};
use crate::ownership::OpaqueBorrows;
use crate::types::{
    Bound, ClosureKind, GenericId, GenericParam, HeldViewBorrow, Lifetime, RustType, TraitTable,
    Type, TypedProgram,
};

pub use super::type_position::TypePosition;

#[derive(Default, Clone)]
pub struct LifetimeScope {
    names: FxHashMap<BindingId, String>,
    elided: Option<String>,
    elided_written: FxHashSet<BindingId>,
    opaque_lifetimes: Option<Rc<FreshLifetimes>>,
    names_function_lifetime: bool,
    reserved: Vec<String>,
    outer_reference: Option<OuterReference>,
}

impl LifetimeScope {
    pub fn new(names: FxHashMap<BindingId, String>) -> Self {
        Self {
            names,
            elided: None,
            elided_written: FxHashSet::default(),
            opaque_lifetimes: None,
            names_function_lifetime: false,
            reserved: Vec::new(),
            outer_reference: None,
        }
    }

    pub fn naming_opaque_lifetimes(mut self, fresh: &Rc<FreshLifetimes>) -> Self {
        self.opaque_lifetimes = Some(Rc::clone(fresh));
        self
    }

    pub fn naming_signature_lifetimes(self, fresh: &Rc<FreshLifetimes>) -> Self {
        self.naming_opaque_lifetimes(fresh)
            .naming_function_lifetime()
    }

    pub fn naming_function_lifetime(mut self) -> Self {
        self.names_function_lifetime = true;
        self
    }

    fn entering_function(&self) -> Option<Self> {
        self.names_function_lifetime
            .then(|| self.entering_opaque())
            .flatten()
    }

    fn entering_opaque(&self) -> Option<Self> {
        let fresh = self
            .opaque_lifetimes
            .as_ref()
            .filter(|_| self.elided.is_none())?;
        Some(self.clone().with_elided(Some(fresh.issue())))
    }

    pub fn with_elided(mut self, elided: Option<String>) -> Self {
        self.elided = elided;
        self
    }

    pub fn reserving(mut self, declared: impl IntoIterator<Item = String>) -> Self {
        self.reserved.extend(declared);
        self
    }

    pub fn with_outer_reference(mut self, outer: Option<OuterReference>) -> Self {
        self.outer_reference = outer;
        self
    }

    fn entering_reference(&self) -> Cow<'_, Self> {
        let Some(outer) = &self.outer_reference else {
            return Cow::Borrowed(self);
        };
        Cow::Owned(self.clone().with_outer_reference(outer.entered()))
    }

    pub fn eliding(mut self, binding: BindingId) -> Self {
        self.elided_written.insert(binding);
        self
    }

    pub fn name_of(&self, binding: BindingId) -> Option<String> {
        self.names.get(&binding).cloned()
    }

    pub fn is_elided(&self, binding: BindingId) -> bool {
        self.elided_written.contains(&binding)
    }

    pub fn elided(&self) -> Option<&str> {
        self.elided.as_deref()
    }

    pub fn taken_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .names
            .values()
            .chain(&self.elided)
            .chain(&self.reserved)
            .cloned()
            .collect();
        if let Some(fresh) = &self.opaque_lifetimes {
            names.extend(fresh.taken());
        }
        names
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum SelfNames {
    #[default]
    Keyword,
    Redeclared,
}

pub struct RustTypes<'a> {
    program: &'a TypedProgram,
    traits: &'a TraitTable,
    plan: &'a EmitPlan<'a>,
    types: EmittedTypes<'a>,
    module: ModuleId,
    self_names: SelfNames,
    lifetimes_in_scope: Option<Rc<FreshLifetimes>>,
}

impl<'a> RustTypes<'a> {
    pub const INFERRED: &'static str = "_";
    const ELIDED_LIFETIME_ARGUMENT: &'static str = "'_";
    const STATIC_LIFETIME: &'static str = "'static";
    const SELF: &'static str = "Self";
    const REDECLARED_SELF: &'static str = "Self_";

    pub fn new(
        program: &'a TypedProgram,
        plan: &'a EmitPlan<'a>,
        types: EmittedTypes<'a>,
        module: ModuleId,
    ) -> Self {
        Self {
            program,
            traits: program.declarations.traits().table(),
            plan,
            types,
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
        self.show_in(shown, position, &LifetimeScope::default())
    }

    fn generic(&self, generic: GenericId) -> String {
        if let Some(name) = self.program.associated_generics.get(&generic) {
            let name = NameMangler::type_name(name);
            return format!("{}::{name}", self.self_name());
        }
        self.program
            .generics
            .get(&generic)
            .map_or_else(|| "_".to_string(), |param| self.name_of(param))
    }

    pub(super) fn name_of(&self, param: &GenericParam) -> String {
        let name = Self::generic_name(param);
        if name == Self::SELF {
            self.self_name().to_string()
        } else {
            name
        }
    }

    fn self_name(&self) -> &'static str {
        match self.self_names {
            SelfNames::Keyword => Self::SELF,
            SelfNames::Redeclared => Self::REDECLARED_SELF,
        }
    }

    pub fn show_in(&self, shown: &Type, position: TypePosition, scope: &LifetimeScope) -> String {
        match shown {
            Type::Var(_) => "_".to_string(),
            Type::Generic(generic) => self.generic(*generic),
            Type::TraitObject(binding) => {
                format!("dyn {}", self.plan.trait_path(*binding, self.module))
            }
            _ => self.composite(shown, position, scope),
        }
    }

    fn composite(&self, shown: &Type, position: TypePosition, scope: &LifetimeScope) -> String {
        match shown {
            Type::Primitive(primitive) => primitive.names().rust().to_string(),
            Type::Named(binding, arguments) => self.named(*binding, arguments, position, scope),
            Type::Function(kind, parameters, result) => {
                self.function(*kind, parameters, result, position, scope)
            }
            Type::Ref(lifetime, inner) | Type::Mut(lifetime, inner) => {
                self.reference(shown, *lifetime, inner, position, scope)
            }
            _ => unreachable!("the caller matches a composite type"),
        }
    }

    fn reference(
        &self,
        reference: &Type,
        lifetime: Lifetime,
        inner: &Type,
        position: TypePosition,
        scope: &LifetimeScope,
    ) -> String {
        let mutability = if matches!(reference, Type::Mut(_, _)) {
            "mut "
        } else {
            ""
        };
        format!(
            "&{}{mutability}{}",
            self.outer_lifetime(lifetime, position, scope),
            self.show_in(inner, position.inner(), &scope.entering_reference())
        )
    }

    fn outer_lifetime(
        &self,
        lifetime: Lifetime,
        position: TypePosition,
        scope: &LifetimeScope,
    ) -> String {
        match &scope.outer_reference {
            Some(outer) if lifetime == Lifetime::Elided => outer.show(),
            _ => self.lifetime(lifetime, position, scope),
        }
    }

    pub fn is_unit(shown: &Type) -> bool {
        *shown == Type::unit()
    }

    pub fn generic_name(param: &GenericParam) -> String {
        NameMangler::type_name(&param.name)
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

    fn named(
        &self,
        binding: BindingId,
        arguments: &[Type],
        position: TypePosition,
        scope: &LifetimeScope,
    ) -> String {
        if self.traits.projections().is_projection(binding) {
            return self.projection(binding, arguments, position, scope);
        }
        match self.types.rust_types().get(binding) {
            Some(rust_type) => self.rust_type(rust_type, arguments, position, scope),
            None => {
                let mut arguments: Vec<String> = arguments
                    .iter()
                    .map(|argument| self.show_in(argument, position.inner(), scope))
                    .collect();
                let lifetime_arguments = self.lifetime_parameter_count(binding);
                for _ in 0..lifetime_arguments {
                    arguments.insert(0, Self::lifetime_argument(position, scope));
                }
                Self::applied(self.struct_path(binding), &arguments)
            }
        }
    }

    fn projection(
        &self,
        binding: BindingId,
        arguments: &[Type],
        position: TypePosition,
        scope: &LifetimeScope,
    ) -> String {
        let projections = self.traits.projections();
        let projected = Type::Named(binding, arguments.to_vec());
        if let Some(normalized) = projections.normalize(&projected) {
            return self.show_in(&normalized, position, scope);
        }
        let associated = projections
            .associated(binding)
            .expect("a projection names a declared associated type");
        let owner = &arguments[0];
        let trait_path = self
            .owner_bound(owner, associated.trait_binding)
            .and_then(|bound| self.trait_path(bound))
            .unwrap_or_else(|| self.plan.trait_path(associated.trait_binding, self.module));
        format!(
            "<{} as {trait_path}>::{}",
            self.show_in(owner, position.inner(), scope),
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

    fn rust_type(
        &self,
        rust_type: &RustType,
        arguments: &[Type],
        position: TypePosition,
        scope: &LifetimeScope,
    ) -> String {
        if rust_type.is_opaque() && position == TypePosition::Value {
            return Self::INFERRED.to_string();
        }
        let template = rust_type.template_for(arguments.first());
        let argument_scope = self.argument_scope(rust_type, arguments, position, scope);
        template
            .pieces()
            .iter()
            .map(|piece| match piece {
                Piece::Literal(text) => text.to_string(),
                Piece::Placeholder { index, .. } => {
                    self.show_in(&arguments[*index], position.inner(), &argument_scope)
                }
                Piece::TypePlaceholder { .. }
                | Piece::TypeNamePlaceholder { .. }
                | Piece::BinderPlaceholder { .. }
                | Piece::FormatPlaceholder { .. } => Self::INFERRED.to_string(),
            })
            .collect()
    }

    fn argument_scope<'scope>(
        &self,
        rust_type: &RustType,
        arguments: &[Type],
        position: TypePosition,
        scope: &'scope LifetimeScope,
    ) -> Cow<'scope, LifetimeScope> {
        self.hides_elided_borrow(rust_type, arguments, position)
            .then(|| scope.entering_opaque())
            .flatten()
            .map_or(Cow::Borrowed(scope), Cow::Owned)
    }

    fn hides_elided_borrow(
        &self,
        rust_type: &RustType,
        arguments: &[Type],
        position: TypePosition,
    ) -> bool {
        let borrows = OpaqueBorrows::new(self.program);
        rust_type.is_opaque()
            && position == TypePosition::Signature
            && arguments
                .iter()
                .any(|argument| borrows.holds_elided_borrow(argument))
    }

    fn lifetime_parameter_count(&self, binding: BindingId) -> usize {
        let types = self.types;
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

    fn lifetime_argument(position: TypePosition, scope: &LifetimeScope) -> String {
        match position {
            TypePosition::StaticResult => Self::STATIC_LIFETIME.to_string(),
            TypePosition::Signature | TypePosition::Value => scope.elided().map_or_else(
                || Self::ELIDED_LIFETIME_ARGUMENT.to_string(),
                str::to_string,
            ),
        }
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
        parameters: &[Type],
        result: &Type,
        position: TypePosition,
        scope: &LifetimeScope,
    ) -> String {
        let scope = self.function_parameter_scope(result, position, scope);
        let parameters = &HeldViewBorrow::new(self.program.declarations.types()).lent(parameters);
        let (inner_scope, binder) = self.function_binder(parameters, result, position, &scope);
        let shape = self.function_shape(parameters, result, &inner_scope);
        let keyword = match position {
            TypePosition::Signature | TypePosition::StaticResult => {
                format!("impl {binder}{}", kind.keyword())
            }
            TypePosition::Value => format!("{binder}fn"),
        };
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
        let (position, scope) = Self::closure_parameter_scope(enclosing_lifetime);
        let parameters = &HeldViewBorrow::new(self.program.declarations.types()).lent(parameters);
        let (inner_scope, binder) = self.function_binder(parameters, result, position, &scope);
        let shape = self.function_shape(parameters, result, &inner_scope);
        Some(FunctionBorrow::new(borrow).trait_object(&binder) + &shape)
    }

    pub(super) fn closure_parameter_scope(
        enclosing_lifetime: Option<&str>,
    ) -> (TypePosition, LifetimeScope) {
        match enclosing_lifetime {
            Some(lifetime) => (
                TypePosition::Value,
                LifetimeScope::default().with_elided(Some(lifetime.to_string())),
            ),
            None => (TypePosition::StaticResult, LifetimeScope::default()),
        }
    }

    fn function_binder(
        &self,
        parameters: &[Type],
        result: &Type,
        position: TypePosition,
        scope: &LifetimeScope,
    ) -> (LifetimeScope, String) {
        let (inner_scope, binder) = self.function_scope(
            self.inherited_lifetime(parameters, result, position, scope),
            scope,
            self.program
                .function_type_needs_shared_lifetime(parameters, result),
        );
        let binder = binder.map_or_else(String::new, |lifetime| format!("for<{lifetime}> "));
        (inner_scope, binder)
    }

    fn function_shape(&self, parameters: &[Type], result: &Type, scope: &LifetimeScope) -> String {
        let parameters: Vec<String> = parameters
            .iter()
            .map(|parameter| self.show_in(parameter, TypePosition::Value, scope))
            .collect();
        let result = if Self::is_unit(result) {
            String::new()
        } else {
            format!(" -> {}", self.show_in(result, TypePosition::Value, scope))
        };
        format!("({}){result}", parameters.join(", "))
    }

    fn function_parameter_scope<'scope>(
        &self,
        result: &Type,
        position: TypePosition,
        scope: &'scope LifetimeScope,
    ) -> Cow<'scope, LifetimeScope> {
        let names_lifetime = position == TypePosition::Signature
            && self.program.function_type_returns_borrow(result);
        names_lifetime
            .then(|| scope.entering_function())
            .flatten()
            .map_or(Cow::Borrowed(scope), Cow::Owned)
    }

    fn inherited_lifetime(
        &self,
        parameters: &[Type],
        result: &Type,
        position: TypePosition,
        scope: &LifetimeScope,
    ) -> Option<String> {
        let needs_outer = self
            .program
            .function_type_needs_outer_lifetime(parameters, result);
        match position {
            TypePosition::Signature => scope.elided().map(str::to_string),
            TypePosition::StaticResult => needs_outer.then(|| Self::STATIC_LIFETIME.to_string()),
            TypePosition::Value => {
                needs_outer.then(|| scope.elided().unwrap_or(Self::STATIC_LIFETIME).to_string())
            }
        }
    }

    fn function_scope(
        &self,
        inherited: Option<String>,
        scope: &LifetimeScope,
        needs_binder: bool,
    ) -> (LifetimeScope, Option<String>) {
        let binder = if inherited.is_none() && needs_binder {
            Some(self.fresh_binder(scope))
        } else {
            None
        };
        let shared = inherited.or_else(|| binder.clone());
        let inner = LifetimeScope::default()
            .with_elided(shared)
            .reserving(scope.taken_names());
        (inner, binder)
    }

    fn fresh_binder(&self, scope: &LifetimeScope) -> String {
        let mut taken = scope.taken_names();
        taken.extend((self.lifetimes_in_scope.iter()).flat_map(|lifetimes| lifetimes.taken()));
        FreshLifetimes::unused_name(&taken)
    }

    fn lifetime(
        &self,
        lifetime: Lifetime,
        position: TypePosition,
        scope: &LifetimeScope,
    ) -> String {
        self.lifetime_name(lifetime, position, scope)
            .map_or_else(String::new, |name| format!("{name} "))
    }

    pub fn lifetime_name(
        &self,
        lifetime: Lifetime,
        position: TypePosition,
        scope: &LifetimeScope,
    ) -> Option<String> {
        match lifetime {
            Lifetime::Elided if position == TypePosition::StaticResult => {
                Some(Self::STATIC_LIFETIME.to_string())
            }
            Lifetime::Elided => scope.elided().map(str::to_string),
            Lifetime::Written(binding) if scope.is_elided(binding) => None,
            Lifetime::Written(binding) => Some(
                scope
                    .name_of(binding)
                    .unwrap_or_else(|| ItemLifetimes::new(self.program).name_of(binding)),
            ),
        }
    }

    pub fn reference_lifetime_name(
        &self,
        reference: &Type,
        position: TypePosition,
        scope: &LifetimeScope,
    ) -> Option<String> {
        self.lifetime_name(reference.reference_lifetime()?, position, scope)
    }

    pub fn struct_path(&self, binding: BindingId) -> String {
        match self.plan.item(binding) {
            Some(_) => self.plan.path_to(binding, self.module),
            None => NameMangler::type_name(self.program.bindings.get(binding).name()),
        }
    }
}
