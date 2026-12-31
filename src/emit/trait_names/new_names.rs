use knave_expand::mangle::NameMangler;
use knave_expand::value_name::ValueName;
use rustc_hash::{FxHashMap, FxHashSet};

use super::rust_method_words::RustMethodWords;
use super::rust_texts::RustTexts;
use crate::core::{BindingId, ModuleId, ModulePath};
use crate::emit::trait_method::TraitMethod;
use crate::types::{FieldGetterName, TypedProgram, TypedTrait};

pub(super) struct NewNames<'p> {
    program: &'p TypedProgram,
}

impl<'p> NewNames<'p> {
    const WORD_SEPARATOR: &'static str = "_";
    const FIRST_SUFFIX: usize = 2;

    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn of(&self, methods: &[(&TypedTrait, BindingId)]) -> FxHashMap<BindingId, String> {
        let short: Vec<String> = (methods.iter())
            .map(|(definition, method)| self.with_the_trait(definition, *method))
            .collect();
        let mut taken: FxHashSet<String> = short.iter().cloned().collect();
        let may_be_methods_of_a_crate =
            !methods.is_empty() && RustTexts::new(self.program).may_name_a_crate();
        let mut names = FxHashMap::default();
        for ((definition, method), name) in methods.iter().zip(&short) {
            let is_shared = short.iter().filter(|other| *other == name).count() > 1;
            let name = if may_be_methods_of_a_crate {
                self.numbered(&self.with_the_module(definition, *method), &taken)
            } else if is_shared || self.may_be_another_method(name) {
                self.unused(self.with_the_module(definition, *method), &taken)
            } else {
                name.clone()
            };
            taken.insert(name.clone());
            names.insert(*method, name);
        }
        names
    }

    fn with_the_trait(&self, definition: &TypedTrait, method: BindingId) -> String {
        Self::identifier(&[
            self.binding_words(definition.binding),
            self.binding_words(method),
        ])
    }

    fn with_the_module(&self, definition: &TypedTrait, method: BindingId) -> String {
        Self::identifier(&[
            self.module_words(definition.module),
            self.binding_words(definition.binding),
            self.binding_words(method),
        ])
    }

    fn identifier(words: &[String]) -> String {
        ValueName::valid_start(words.join(Self::WORD_SEPARATOR))
    }

    fn binding_words(&self, binding: BindingId) -> String {
        Self::words(self.program.bindings.get(binding).name())
    }

    fn module_words(&self, module: ModuleId) -> String {
        let modules = &mut self.program.modules.iter();
        let module = modules
            .find(|candidate| candidate.id == module)
            .expect("a trait has a module");
        let path = module.path.as_str();
        Self::words(path.rsplit(ModulePath::SEPARATOR).next().unwrap_or(path))
    }

    fn words(name: &str) -> String {
        let name = NameMangler::value_name(name);
        name.words()
            .trim_start_matches(Self::WORD_SEPARATOR)
            .to_string()
    }

    fn may_be_another_method(&self, name: &str) -> bool {
        RustMethodWords::begin(name) || self.is_written(name)
    }

    fn is_written(&self, name: &str) -> bool {
        self.is_a_trait_method(name) || self.is_a_field_getter(name)
    }

    fn is_a_trait_method(&self, name: &str) -> bool {
        let mut methods = self
            .program
            .declarations
            .traits()
            .methods()
            .method_bindings();
        methods.any(|method| {
            TraitMethod::of(self.program, method)
                .is_some_and(|method| method.written_name() == name)
        })
    }

    fn is_a_field_getter(&self, name: &str) -> bool {
        let rust_paths = self.program.declarations.traits().rust_paths();
        let mut fields = rust_paths.field_traits().bindings().iter();
        fields.any(|(field, _)| FieldGetterName::of(field) == name)
    }

    fn unused(&self, name: String, taken: &FxHashSet<String>) -> String {
        if self.is_free(&name, taken) && !RustMethodWords::begin(&name) {
            return name;
        }
        self.numbered(&name, taken)
    }

    fn numbered(&self, name: &str, taken: &FxHashSet<String>) -> String {
        (Self::FIRST_SUFFIX..)
            .map(|suffix| format!("{name}{}{suffix}", Self::WORD_SEPARATOR))
            .find(|candidate| self.is_free(candidate, taken))
            .expect("an unbounded range holds a free name")
    }

    fn is_free(&self, name: &str, taken: &FxHashSet<String>) -> bool {
        !self.is_written(name) && !taken.contains(name)
    }
}
