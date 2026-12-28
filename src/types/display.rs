use rustc_hash::FxHashMap;

use super::bounds::BoundOrigins;
use super::declarations::Declarations;
use super::needed_trait::NeededTrait;
use super::passing::ParameterNames;
use super::projection::ProjectionTable;
use super::ty::{Bound, GenericId, GenericParam, Lifetime, Scheme, Type};
use crate::core::{BindingArena, BindingId, ModulePath, ModulePaths, PrimitiveType};
use crate::diagnostic::PlacedName;

#[derive(Clone, Copy)]
pub struct TypeDisplay<'a> {
    bindings: &'a BindingArena,
    generics: &'a FxHashMap<GenericId, GenericParam>,
    projections: Option<&'a ProjectionTable>,
    text: TextSpelling,
    names: NameSpelling,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NameSpelling {
    Placed,
    Bare,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TextSpelling {
    OneType,
    Representation,
}

impl<'a> TypeDisplay<'a> {
    const UNKNOWN: &'static str = "_";
    const TEXT: &'static str = "str";
    const OWNED_TEXT: &'static str = "(own str)";

    pub fn new(
        bindings: &'a BindingArena,
        generics: &'a FxHashMap<GenericId, GenericParam>,
    ) -> Self {
        Self {
            bindings,
            generics,
            projections: None,
            text: TextSpelling::OneType,
            names: NameSpelling::Placed,
        }
    }

    pub fn with_text(self, text: TextSpelling) -> Self {
        Self { text, ..self }
    }

    pub fn outside_messages(self) -> Self {
        Self {
            names: NameSpelling::Bare,
            ..self
        }
    }

    pub fn of_declarations(
        bindings: &'a BindingArena,
        generics: &'a FxHashMap<GenericId, GenericParam>,
        declarations: &'a Declarations,
    ) -> Self {
        Self::new(bindings, generics).with_projections(declarations.traits().table.projections())
    }

    fn with_projections(self, projections: &'a ProjectionTable) -> Self {
        Self {
            projections: Some(projections),
            ..self
        }
    }

    pub fn show(&self, shown: &Type) -> String {
        if let Some(normalized) = self
            .projections
            .and_then(|projections| projections.normalize(shown))
        {
            return self.show(&normalized);
        }
        self.show_unprojected(shown)
    }

    fn show_unprojected(&self, shown: &Type) -> String {
        match shown {
            Type::Var(_) => Self::UNKNOWN.to_string(),
            Type::Generic(generic) => self.generics.get(generic).map_or_else(
                || Self::undeclared(*generic),
                |param| param.name.to_string(),
            ),
            Type::Primitive(primitive) => self.primitive(*primitive).to_string(),
            Type::Named(binding, arguments) => self.named(*binding, arguments),
            Type::Function(_, parameters, result) => self.function(parameters, result),
            Type::Ref(lifetime, inner) | Type::Mut(lifetime, inner) => {
                self.reference(shown, *lifetime, inner)
            }
            Type::TraitObject(binding) => self.name(*binding),
        }
    }

    fn undeclared(generic: GenericId) -> String {
        let open_argument = generic.open_argument_position().map(ParameterNames::at);
        open_argument.unwrap_or_else(|| Self::UNKNOWN.to_string())
    }

    fn primitive(&self, primitive: PrimitiveType) -> &'static str {
        match (primitive, self.text) {
            (PrimitiveType::String, TextSpelling::OneType) => Self::TEXT,
            (PrimitiveType::String, TextSpelling::Representation) => Self::OWNED_TEXT,
            (other, _) => other.names().shown(),
        }
    }

    fn shows_one_text_type(&self, shown: &Type) -> bool {
        self.text == TextSpelling::OneType
            && matches!(
                shown.innermost_referent(),
                Type::Primitive(PrimitiveType::Str | PrimitiveType::String)
            )
    }

    fn named(&self, binding: BindingId, arguments: &[Type]) -> String {
        let name = self.name(binding);
        if arguments.is_empty() {
            return name;
        }
        let arguments: Vec<String> = arguments
            .iter()
            .map(|argument| self.show(argument))
            .collect();
        format!("({name} {})", arguments.join(" "))
    }

    fn name(&self, binding: BindingId) -> String {
        let name = self.bindings.get(binding).name();
        match (self.names, self.module_of(binding)) {
            (NameSpelling::Placed, Some(module)) => PlacedName::new(module, name).to_string(),
            _ => name.to_string(),
        }
    }

    fn module_of(&self, binding: BindingId) -> Option<&'a ModulePath> {
        let paths: &ModulePaths = self.bindings.as_ref();
        paths.path_of(self.bindings.get(binding).kind().defining_module()?)
    }

    fn function(&self, parameters: &[Type], result: &Type) -> String {
        let parameters: Vec<String> = parameters
            .iter()
            .map(|parameter| self.show(parameter))
            .collect();
        format!("(fn ({}) {})", parameters.join(" "), self.show(result))
    }

    fn reference_keyword(reference: &Type) -> &'static str {
        if matches!(reference, Type::Mut(_, _)) {
            "mut"
        } else {
            "ref"
        }
    }

    fn reference(&self, reference: &Type, lifetime: Lifetime, inner: &Type) -> String {
        if lifetime == Lifetime::Elided && self.shows_one_text_type(reference) {
            return Self::TEXT.to_string();
        }
        let mut parts = vec![Self::reference_keyword(reference).to_string()];
        if let Lifetime::Written(binding) = lifetime {
            parts.push(self.bindings.get(binding).name().to_string());
        }
        parts.push(self.show(inner));
        format!("({})", parts.join(" "))
    }

    pub fn scheme(&self, scheme: &Scheme) -> String {
        let mut declared: Vec<String> = scheme
            .lifetimes
            .iter()
            .map(|binding| self.bindings.get(*binding).name().to_string())
            .collect();
        declared.extend(scheme.params.iter().map(|param| self.param(param)));
        if declared.is_empty() {
            return self.show(&scheme.body);
        }
        format!(
            "(where ({}) {})",
            declared.join(" "),
            self.show(&scheme.body)
        )
    }

    fn param(&self, param: &GenericParam) -> String {
        if param.bounds.is_empty() {
            return param.name.to_string();
        }
        let bounds: Vec<String> = param.bounds.iter().map(|bound| self.bound(bound)).collect();
        format!("({} {})", param.name, bounds.join(" "))
    }

    pub(super) fn needed(
        &self,
        binding: BindingId,
        argument: Option<Type>,
        implementor: &Type,
    ) -> NeededTrait<'a> {
        let shown = Bound {
            binding,
            argument: argument.filter(|argument| !argument.has_vars() && argument != implementor),
            origins: BoundOrigins::none(),
        };
        NeededTrait::new(self.bindings.get(binding).name(), self.bound(&shown))
    }

    fn bound(&self, bound: &Bound) -> String {
        let name = self.bindings.get(bound.binding).name();
        match &bound.argument {
            Some(argument) => format!("({name} {})", self.show(argument)),
            None => name.to_string(),
        }
    }
}
