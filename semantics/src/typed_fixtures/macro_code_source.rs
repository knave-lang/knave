use std::path::PathBuf;

use rustc_hash::FxHashSet;

use crate::core::{BindingId, BindingKind, ModulePath, References};
use crate::diagnostic::{DiagnosticRenderer, Diagnostics};
use crate::expand::{Expander, Program};
use crate::language::Language;
use crate::modules::{EmbeddedModules, ModuleSources};
use crate::scope::Phase;
use crate::source::SourceMap;
use crate::typed_fixtures::macro_recorder::MacroRecorder;
use crate::types::{
    CheckRun, DroppedInlineSchemes, LearnedFacts, MacroCodeGraph, RunRules, TypedProgram,
};

struct MacroCodeSource {
    sources: SourceMap,
    program: Program,
}

impl MacroCodeSource {
    const MODULE: &str = "macro-code";
    const CODE_USES: &str =
        "(use code empty? fail first list nth number-add string symbol value-eq)";
    const INTERNAL: &str = "prelude/internal/";

    fn whole_prelude() -> Self {
        let uses = EmbeddedModules::paths()
            .filter(|path| !path.starts_with(Self::INTERNAL))
            .map(|path| format!("(use {path})\n"));
        Self::expand(&uses.collect::<String>())
    }

    fn problems_of(definitions: &str) -> String {
        Self::expand(&format!("{}\n{definitions}", Self::CODE_USES)).problems()
    }

    fn expand(text: &str) -> Self {
        let mut sources = SourceMap::default();
        let entry = sources.add(format!("{}.{}", Self::MODULE, Language::EXTENSION), text);
        let module_sources = ModuleSources::new(PathBuf::from("."), PathBuf::from("."));
        let recorder = MacroRecorder::default();
        let expanded = Expander::new(&mut sources, module_sources, &recorder)
            .expand(ModulePath::new(Self::MODULE), entry);
        let mut program =
            expanded.unwrap_or_else(|errors| panic!("{}", Self::rendered(&sources, &errors)));
        recorder.define_macros_in(&mut program);
        Self { sources, program }
    }

    fn unchecked_macro_code(&self) -> Vec<String> {
        let typed = (self.check())
            .unwrap_or_else(|errors| panic!("{}", Self::rendered(&self.sources, &errors)));
        let checked: FxHashSet<BindingId> = (typed.modules.iter())
            .flat_map(|module| &module.definitions)
            .map(|definition| definition.binding)
            .collect();
        let bindings = &self.program.bindings;
        (self.program.modules.iter())
            .flat_map(|module| module.definitions())
            .filter(|(binding, value)| {
                matches!(bindings.get(*binding).kind(), BindingKind::Macro(_))
                    || References::of(value, bindings).uses_compile_time_code()
            })
            .filter(|(binding, _)| !checked.contains(binding))
            .map(|(binding, _)| bindings.get(binding).name().to_string())
            .collect()
    }

    fn definitions_in(&self, module: &str) -> Vec<&str> {
        let bindings = &self.program.bindings;
        (self.program.modules.iter())
            .filter(|expanded| expanded.path.as_str() == module)
            .flat_map(|expanded| expanded.definitions())
            .map(|(binding, _)| bindings.get(binding).name())
            .collect()
    }

    fn problems(&self) -> String {
        match self.check() {
            Ok(_) => String::new(),
            Err(errors) => Self::rendered(&self.sources, &errors),
        }
    }

    fn unloaded_prelude_modules(&self) -> Vec<&'static str> {
        EmbeddedModules::paths()
            .filter(|path| {
                !(self.program.modules.iter()).any(|module| module.path.as_str() == *path)
            })
            .collect()
    }

    fn rendered(sources: &SourceMap, errors: &Diagnostics) -> String {
        DiagnosticRenderer::plain(sources).render_all(errors)
    }

    fn check(&self) -> Result<TypedProgram, Diagnostics> {
        let graph = MacroCodeGraph::of(&self.program);
        let rules = RunRules {
            phase: Phase::CompileTime,
            ..RunRules::default()
        };
        CheckRun::new(&self.program, &graph, rules)
            .check::<DroppedInlineSchemes>(&LearnedFacts::default())
            .map(|checked| checked.program)
            .map_err(|refused| refused.diagnostics)
    }
}

#[test]
fn every_prelude_macro_type_checks() {
    let prelude = MacroCodeSource::whole_prelude();
    assert_eq!(prelude.unloaded_prelude_modules(), Vec::<&str>::new());
    let problems = prelude.problems();
    assert!(problems.is_empty(), "{problems}");
    assert_eq!(prelude.unchecked_macro_code(), Vec::<String>::new());
}

#[test]
fn checked_macro_code_is_no_written_body() {
    let source = MacroCodeSource::expand("(def kept (macro (form) form))");
    let graph = MacroCodeGraph::of(&source.program);
    let written: FxHashSet<BindingId> = graph.reach().written_bodies().iter().collect();
    let method_bodies: FxHashSet<BindingId> = (source.program.modules.iter())
        .flat_map(|module| &module.items)
        .flat_map(|item| item.kind.method_bodies())
        .collect();
    assert_eq!(written, method_bodies);
}

#[test]
fn a_macro_is_defined_in_the_module_that_writes_it() {
    let source = MacroCodeSource::expand("(def helper 1)\n(def kept (macro (form) form))");
    assert_eq!(
        source.definitions_in(MacroCodeSource::MODULE),
        ["helper", "kept"]
    );
}

#[test]
fn well_typed_macro_code_checks() {
    const ACCEPTED: [&str; 15] = [
        "(def literals (fn (form) (list \"text\" 1 1.5 true (quote name) form)))",
        "(def text-or-form (fn (form) (if (empty? form) \"none\" form)))",
        "(def form-or-text (fn (form) (if (empty? form) form \"none\")))",
        "(def two-texts (fn (form) (string (if (empty? form) \"none\" \"some\"))))",
        "(def plain-boolean (fn (form) (if (empty? form) true (empty? (first form)))))",
        "(def tested-literal (fn (form) (if true form (first form))))",
        "(def failing-first (fn (form) (if (empty? form) (fail \"none\" form) form)))",
        "(def failing-last (fn (form) (if (empty? form) form (fail \"none\" form))))",
        "(def failing-test (fn (form) (if (fail \"none\" form) form form)))",
        "(def failing-argument (fn (form) (first (fail \"none\" form))))",
        "(def helped (fn (form) (fail \"none\" form \"help\" (quote (:label \"here\")))))",
        "(def applied (fn (form reads) (string (reads form))))
         (def fixed (fn (form) (applied form first)))
         (def variadic (fn (form) (applied form symbol)))",
        "(def wanted \"text\")
         (def named (fn () (string wanted)))",
        "(def size (fn () (rust \"1 + 1\" i64)))",
        "(def unwritten-macro (macro (form) form))",
    ];
    for accepted in ACCEPTED {
        let problems = MacroCodeSource::problems_of(accepted);
        assert!(problems.is_empty(), "{accepted}\n{problems}");
    }
}

#[test]
fn ill_typed_macro_code_is_reported() {
    const REFUSED: [(&str, &str); 12] = [
        (
            "(def wrong (fn (form) (first (empty? form))))",
            "expected `form`, found `bool`",
        ),
        (
            "(def wrong (fn (form) (if (first form) form form)))",
            "expected `bool`, found `form`",
        ),
        (
            "(def wrong (fn (form) (if \"text\" form form)))",
            "expected `bool`, found a string",
        ),
        (
            "(def wrong (fn (form) (if 1 form form)))",
            "expected `bool`, found an integer",
        ),
        (
            "(def wrong (fn (form) (if (empty? form) \"text\" true)))",
            "expected a string, found a boolean",
        ),
        (
            "(def wrong (fn (form) (if (empty? form) 1 \"text\")))",
            "expected an integer, found a string",
        ),
        (
            "(def wrong (macro (form) (first (empty? form))))",
            "expected `form`, found `bool`",
        ),
        (
            "(def wrong (macro (form) (if 1 form form)))",
            "expected `bool`, found an integer",
        ),
        ("(def wrong (fn (form) (first form form)))", "argument"),
        ("(def wrong (fn (form) (fail \"alone\")))", "argument"),
        (
            "(def wrong (fn (form) (fail form form form form form)))",
            "argument",
        ),
        ("(def wrong (fn () (symbol)))", "argument"),
    ];
    for (refused, message) in REFUSED {
        let problems = MacroCodeSource::problems_of(refused);
        assert!(problems.contains(message), "{refused}\n{problems}");
    }
}
