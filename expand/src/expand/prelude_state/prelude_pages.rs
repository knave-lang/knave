use std::collections::BTreeSet;

use rustc_hash::FxHashMap;

use super::PreludeState;
use super::user_program::UserProgram;
use crate::core::{
    BindingArena, ExprKind, Item, ItemKind, KernelConstants, KernelForm, KernelType, Leaf, Literal,
    ModulePath, Namespace,
};
use crate::modules::{
    ExportTable, ModuleRecord, ModuleRegistry, PublicPrelude, ReservedModulePaths,
};
use crate::source::SourceMap;

pub(super) struct PreludePages {
    lookups: FxHashMap<String, String>,
}

impl PreludePages {
    const ENTRY: &str = "kernel-pages";
    const ALTERNATIVE: &str = " or ";
    const OPTIONAL_PART_END: &str = ")?";
    const OPTIONAL_PART_START: &str = " (";
    const UNDOCUMENTED_TERM: &str = "undocumented-term";
    const UNDOCUMENTED_BODY_NAME: &str = "undocumented-body";

    fn of_saved_prelude(names: &[&str]) -> Self {
        Self::of_entry(Self::lookups(names))
    }

    fn of_kernel_forms(names: &[&'static str]) -> Self {
        let hidden = Self::names_without_a_prelude_value(names).join(" ");
        let import = format!("(use {} {hidden})\n", ReservedModulePaths::KERNEL);
        Self::of_entry(import + &Self::lookups(names))
    }

    fn of_module_exports(module: &str, names: &[&str]) -> Self {
        let import = format!("(use {module} {})\n", names.join(" "));
        Self::of_entry(import + &Self::lookups(names))
    }

    fn of_entry(text: String) -> Self {
        let mut sources = SourceMap::default();
        let (expander, entry) = UserProgram::expander_over_entry(&mut sources, Self::ENTRY, &text);
        let program = expander
            .expand(ModulePath::new(Self::ENTRY), entry)
            .unwrap_or_else(|_| panic!("the kernel lookups expand"));
        let lookups = program
            .entry_module()
            .items
            .iter()
            .filter_map(|item| Self::string_definition(&program.bindings, item))
            .collect();
        Self { lookups }
    }

    fn names_the_prelude_documents_by_type() -> Vec<(&'static str, &'static str)> {
        let shapes = Self::kernel_type_shapes();
        let names: Vec<&str> = shapes.iter().map(|(name, _)| *name).collect();
        let documented = Self::names_without_a_prelude_value(&names);
        shapes
            .into_iter()
            .filter(|(name, _)| documented.contains(name))
            .chain(KernelConstants::BOOLEANS.map(|(name, _)| (name, name)))
            .collect()
    }

    fn kernel_type_shapes() -> Vec<(&'static str, &'static str)> {
        KernelType::all()
            .flat_map(|kernel_type| {
                kernel_type
                    .names()
                    .map(move |name| (name, kernel_type.shape()))
            })
            .collect()
    }

    fn names_without_a_prelude_value(names: &[&'static str]) -> Vec<&'static str> {
        let state = UserProgram::loaded_state();
        let prelude = Self::module(&state, ReservedModulePaths::PRELUDE);
        names
            .iter()
            .copied()
            .filter(|name| prelude.exported(name, Namespace::Value).is_none())
            .collect()
    }

    fn module<'a>(state: &'a PreludeState, path: &str) -> &'a ModuleRecord {
        let path = ModulePath::new(path);
        UserProgram::records(state)
            .find(|record| *record.path() == path)
            .expect("the saved state holds the module")
    }

    fn exported_names(module: &str) -> Vec<String> {
        let modules = Self::modules_after_use_of(module);
        let exports = Self::exports_of(&modules, module).entries();
        let names: BTreeSet<String> = exports.map(|(name, _, _)| name.to_string()).collect();
        names.into_iter().collect()
    }

    fn modules_after_use_of(module: &str) -> ModuleRegistry {
        let mut sources = SourceMap::default();
        let text = format!("(use {module})");
        UserProgram::expander_with_loaded_entry(&mut sources, Self::ENTRY, &text).modules
    }

    fn exports_of<'a>(modules: &'a ModuleRegistry, module: &str) -> &'a ExportTable {
        let loaded = modules
            .find(&ModulePath::new(module))
            .expect("the entry loads the module");
        modules.get(loaded).exports()
    }

    fn lookups(names: &[&str]) -> String {
        let term_lookups: String = names
            .iter()
            .enumerate()
            .map(|(index, name)| {
                format!(
                    "(def {} (doc-header {name}))\n(def {} (doc-body {name}))\n",
                    Self::header_name(index),
                    Self::body_name(index),
                )
            })
            .collect();
        format!("{}{term_lookups}", Self::undocumented_lookup())
    }

    fn undocumented_lookup() -> String {
        let term = Self::UNDOCUMENTED_TERM;
        let name = Self::UNDOCUMENTED_BODY_NAME;
        format!("(def {term} 0)\n(def {name} (doc-body {term}))\n")
    }

    fn header_name(index: usize) -> String {
        format!("header-{index}")
    }

    fn body_name(index: usize) -> String {
        format!("body-{index}")
    }

    fn string_definition(bindings: &BindingArena, item: &Item) -> Option<(String, String)> {
        let ItemKind::Def(binding, value) = &item.kind else {
            return None;
        };
        let ExprKind::Leaf(Leaf::Literal(Literal::String(text))) = value.kind() else {
            return None;
        };
        Some((bindings.get(*binding).name().to_string(), text.to_string()))
    }

    fn header(&self, index: usize) -> Option<&str> {
        self.lookups
            .get(&Self::header_name(index))
            .map(String::as_str)
    }

    fn documents(&self, index: usize) -> bool {
        let undocumented_body = &self.lookups[Self::UNDOCUMENTED_BODY_NAME];
        self.lookups
            .get(&Self::body_name(index))
            .is_some_and(|body| body != undocumented_body)
    }

    fn header_of_shape(shape: &str) -> String {
        let first_alternative = shape
            .split(Self::ALTERNATIVE)
            .next()
            .expect("a shape has a first alternative");
        Self::without_optional_parts(first_alternative)
    }

    fn without_optional_parts(shape: &str) -> String {
        let mut header = shape.to_string();
        while let Some(end) = header.find(Self::OPTIONAL_PART_END) {
            let start = header[..end]
                .rfind(Self::OPTIONAL_PART_START)
                .expect("an optional part opens after a space");
            header.replace_range(start..end + Self::OPTIONAL_PART_END.len(), "");
        }
        header
    }
}

#[test]
fn each_kernel_form_page_shows_its_shape_as_header() {
    let names: Vec<&str> = KernelForm::all().map(KernelForm::name).collect();
    let pages = PreludePages::of_kernel_forms(&names);
    for (index, form) in KernelForm::all().enumerate() {
        let header = PreludePages::header_of_shape(form.shape());
        assert_eq!(
            pages.header(index),
            Some(header.as_str()),
            "{}",
            form.name()
        );
    }
}

#[test]
fn each_kernel_type_and_constant_has_a_page_headed_by_its_shape() {
    let entries = PreludePages::names_the_prelude_documents_by_type();
    let names: Vec<&str> = entries.iter().map(|(name, _)| *name).collect();
    let pages = PreludePages::of_saved_prelude(&names);
    for (index, (name, shape)) in entries.iter().enumerate() {
        assert_eq!(pages.header(index), Some(*shape), "{name}");
        assert!(pages.documents(index), "{name} has no docstring");
    }
}

#[test]
fn each_export_of_a_public_module_has_a_docstring() {
    for module in PublicPrelude::paths() {
        let names = PreludePages::exported_names(&module);
        let lookups: Vec<&str> = names.iter().map(String::as_str).collect();
        let pages = PreludePages::of_module_exports(&module, &lookups);
        for (index, name) in names.iter().enumerate() {
            assert!(pages.documents(index), "{module} {name} has no docstring");
        }
    }
}
