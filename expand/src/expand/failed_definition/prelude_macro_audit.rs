use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use crate::core::{BindingId, BindingKind, ModuleId, ModulePath};
use crate::expand::{Expander, FixtureRuntime};
use crate::modules::{EmbeddedModules, ModuleSources};
use crate::reader::Form;
use crate::source::{SourceMap, Span};

struct PreludeMacroAudit {
    classes_by_macro: BTreeMap<String, Vec<&'static str>>,
}

impl PreludeMacroAudit {
    const INTERNAL_FOLDER: &'static str = "prelude/internal/";
    const DEFINES_NOTHING: &'static str = "defines nothing that a program can use";
    const MACROS_THAT_DEFINE_NOTHING: [&'static str; 89] = [
        "*",
        "+",
        "-",
        "/",
        "<",
        "<=",
        "=",
        ">",
        ">=",
        "apropos",
        "assert",
        "assoc",
        "assoc-in",
        "cases",
        "char",
        "check-library-examples",
        "comment",
        "complement",
        "count",
        "dec",
        "defproject",
        "deftask",
        "deftest",
        "dependencies",
        "dev-dependencies",
        "dir",
        "doc",
        "doc-body",
        "doc-header",
        "doc-page",
        "docstring",
        "doctest",
        "document",
        "documentation-names",
        "documentation-page",
        "eprint",
        "eprintln",
        "err",
        "even?",
        "exported-task-check",
        "exported-tasks",
        "find-doc",
        "first",
        "foreign-names",
        "get",
        "hash-map",
        "header-shape",
        "inc",
        "iter",
        "keys",
        "libraries",
        "lints",
        "loop",
        "max",
        "micros",
        "millis",
        "min",
        "module",
        "nanos",
        "neg?",
        "not=",
        "odd?",
        "ok",
        "pos?",
        "print",
        "println",
        "prn",
        "push!",
        "reduce",
        "run-task",
        "run-tests",
        "second",
        "seconds",
        "set!",
        "some",
        "sort!",
        "sorted-map",
        "str",
        "task-listing",
        "task-names",
        "task-signature",
        "template",
        "the",
        "unless",
        "update",
        "vals",
        "vec",
        "when",
        "zero?",
    ];

    fn of_the_prelude() -> Self {
        let mut sources = SourceMap::default();
        let entry = sources.add("fixture", "");
        let module_sources = ModuleSources::new(PathBuf::new(), PathBuf::new());
        let mut expander = Expander::new(&mut sources, module_sources, &FixtureRuntime);
        let modules: Vec<_> = EmbeddedModules::paths()
            .filter(|path| !path.starts_with(Self::INTERNAL_FOLDER))
            .map(|path| {
                let loaded = expander.load_module(&ModulePath::new(path), Span::new(entry, 0..0));
                loaded.unwrap_or_else(|_| panic!("{path} loads"))
            })
            .collect();
        let macros = modules
            .into_iter()
            .flat_map(|module| Self::exported_macros(&expander, module));
        Self {
            classes_by_macro: macros
                .map(|(called, module)| Self::classified(&expander, called, module))
                .collect(),
        }
    }

    fn exported_macros(expander: &Expander, module: ModuleId) -> Vec<(BindingId, ModuleId)> {
        let exports = expander.modules.get(module).exports();
        exports
            .entries()
            .filter_map(|(_, _, binding)| match expander.kind(binding) {
                BindingKind::Macro(module) => Some((binding, module)),
                _ => None,
            })
            .collect()
    }

    fn classified(
        expander: &Expander,
        called: BindingId,
        module: ModuleId,
    ) -> (String, Vec<&'static str>) {
        let name = expander.tables.bindings.get(called).name().to_string();
        let notes = [Expander::DEFINERS_NOTE, Expander::HIDDEN_DEFINERS_NOTE];
        let mut classes: Vec<_> = notes
            .into_iter()
            .filter(|note| Self::noted_names(expander, module, note).contains(&name))
            .collect();
        if Self::MACROS_THAT_DEFINE_NOTHING.contains(&name.as_str()) {
            classes.push(Self::DEFINES_NOTHING);
        }
        (name, classes)
    }

    fn noted_names(expander: &Expander, module: ModuleId, note: &str) -> BTreeSet<String> {
        let notes = expander.tables.module_notes.of(module, note);
        let names = notes.iter().filter_map(Form::as_list).flatten();
        names.map(Form::to_string).collect()
    }

    fn macros_without_one_class(&self) -> Vec<(&String, &Vec<&'static str>)> {
        self.classes_by_macro
            .iter()
            .filter(|(_, classes)| classes.len() != 1)
            .collect()
    }

    fn unknown_macros_that_define_nothing(&self) -> Vec<&'static str> {
        Self::MACROS_THAT_DEFINE_NOTHING
            .into_iter()
            .filter(|name| !self.classes_by_macro.contains_key(*name))
            .collect()
    }
}

#[test]
fn each_exported_prelude_macro_states_what_it_defines() {
    let audit = PreludeMacroAudit::of_the_prelude();
    assert_eq!(audit.macros_without_one_class(), []);
}

#[test]
fn each_macro_that_defines_nothing_is_an_exported_macro() {
    let audit = PreludeMacroAudit::of_the_prelude();
    assert_eq!(
        audit.unknown_macros_that_define_nothing(),
        Vec::<&str>::new()
    );
}
