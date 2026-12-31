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
    const ACCEPTED: [&str; 42] = [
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
        "(def never-first (fn (form)
           (match (empty? form) (true (fail \"none\" form)) (false form))))",
        "(def never-last (fn (form)
           (match (empty? form) (false form) (true (fail \"none\" form)))))",
        "(def never-first-of-booleans (fn (form)
           (if (match (empty? form) (true (fail \"none\" form)) (false true)) form form)))",
        "(def either (fn (form left right) (if (empty? form) (left form) (right form))))
         (def never-left (fn (form)
           (either form (fn (part) (fail \"none\" part)) (fn (part) (first part)))))
         (def never-right (fn (form)
           (either form (fn (part) (first part)) (fn (part) (fail \"none\" part)))))",
        "(def only-never (fn (form) (applied-to form (fn (part) (fail \"none\" part)))))
         (def applied-to (fn (form use) (use form)))",
        "(def applied-to (fn (form use) (list (use form \"at\"))))
         (def failing (fn (form) (applied-to form fail)))",
        "(def reported (fn (form) (fail \"none\" form)))
         (def reporting (fn (form) (list (if (empty? form) (reported form) form))))",
        "(def same (fn (form left right) (if (empty? form) left right)))
         (def parameter-never-first (fn (form) (same form (fail \"none\" form) form)))
         (def parameter-never-last (fn (form) (same form form (fail \"none\" form))))
         (def parameter-never-then-text (fn (form) (list (same form (fail \"none\" form) \"text\"))))
         (def parameter-only-never (fn (form) (same form (fail \"none\" form) (fail \"none\" form))))",
        "(def same (fn (form left right) (if (empty? form) left right)))
         (def named-never (fn (form) (let (failed (fail \"none\" form)) (same form failed form))))",
        "(def discarded (fn (form) (do (fail \"none\" form) form)))",
        "(def ignored (fn (form) (let (failed (fail \"none\" form)) form)))",
        "(def reported (fn (form) (fail \"none\" form)))
         (def reported-first (fn (form) (if (empty? form) (reported form) form)))
         (def reported-match (fn (form)
           (match (empty? form) (true (reported form)) (false form))))
         (def discarded-report (fn (form) (do (reported form) form)))",
        "(def always-failing (macro (form) (fail \"none\" form)))",
        "(def discarded-function (fn (form) (do fail form)))",
        "(def first-of-list (fn (value) (first (list value))))
         (def called (fn (function value) (function value)))
         (def from-branch (fn (form) (list (if (empty? form) true false))))
         (def from-do (fn () (list (do true))))
         (def from-let (fn () (let (value true) (list value))))
         (def from-helper (fn () (first-of-list false)))
         (def through-a-value (fn () (called first true)))",
        "(def halt fail)
         (def aliased (fn (form) (list (halt \"a\" form) (if (halt \"b\" form) form form))))",
        "(def aliased (fn (form) (let (stop fail)
           (if (if (empty? form) (stop \"a\" form) true) (stop \"b\" form) form))))",
        "(def named (fn (form) (let (failed (fail \"none\" form)) (if failed failed form))))",
        "(def halt fail)
         (def stop halt)
         (def aliased (fn (form) (let (end stop) (let (finish end)
           (if (finish \"a\" form) (finish \"b\" form) (if (stop \"c\" form) (stop \"d\" form) form))))))",
        "(def halt (macro (form) (fail \"none\" form)))
         (def always-failing (macro (form)
           (let (failed (fail \"none\" form)) (if failed failed (quote (halt))))))",
        "(def halt (if true fail fail))
         (def aliased (fn (form) (let (stop (if (empty? form) halt fail))
           (if (stop \"a\" form) (stop \"b\" form) (if (halt \"c\" form) (halt \"d\" form) form)))))",
        "(def reported (fn (form) (fail \"none\" form)))
         (def named-functions (fn (form)
           (let (alias reported)
             (let (written (fn (part) (fail \"none\" part)))
               (if (alias form) (alias form) (if (written form) (written form) form))))))",
        "(def failed (fail \"none\" (quote here)))
         (def named (fn (form) (if failed failed form)))",
        "(def matched (fn (form)
           (match (fail \"none\" form) (failed (if failed failed form)))))",
        "(def nested (fn () (fn (form) (fail \"none\" form))))
         (def called-twice (fn (form)
           (let (stop (nested)) (if (stop form) (stop form) form))))",
        "(def called-in-place (fn (form)
           (let (failed ((fn (use) (use form)) (fn (part) (fail \"none\" part))))
             (if failed failed form))))",
        "(def always (macro (form) true))
         (def from-branch (macro (form) (if (empty? form) true form)))
         (def from-let (macro (form) (let (value false) value)))
         (def unquoted (macro (form) (template (kept (unquote true)))))
         (def pointed (macro (form) (fail \"none\" true)))",
    ];
    let problems: String = ACCEPTED.map(MacroCodeSource::problems_of).concat();
    assert!(problems.is_empty(), "{problems}");
}

#[test]
fn ill_typed_macro_code_is_reported() {
    const REFUSED: [(&str, &str); 22] = [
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
        (
            "(def picked (fn (form left right) (if (empty? form) left right)))
             (def tested (fn (use) (let (chosen (picked (quote name) fail use))
               (if (use \"at\" \"here\") \"yes\" \"no\"))))
             (def applied (fn (value use) (use value)))
             (def wrong (fn (form) (applied (fn (left right) (list left right)) tested)))",
            "mismatched types",
        ),
        (
            "(def wrong (fn (form stop) (if (stop form) (stop form) (quote here))))",
            "expected `bool`, found `form`",
        ),
        (
            "(def wrong (fn (form use) (let (result (use form)) (if result result (quote here)))))",
            "expected `bool`, found `form`",
        ),
        (
            "(def wrong (fn (form use) (let (stop use) (if (stop form) (stop form) (quote here)))))",
            "expected `bool`, found `form`",
        ),
        (
            "(def wrong (fn (form) (let (result (wrong form)) (if result result (quote here)))))",
            "expected `bool`, found `form`",
        ),
        (
            "(def wrong (fn (form) (let (same (fn (part) part)) (if (same true) (same (quote here)) form))))",
            "expected `bool`, found `form`",
        ),
        (
            "(deftrait made (make (fn () self)))
             (def wrong (fn (form) (do (make) form)))",
            "type annotations needed",
        ),
        (
            "(def wrong (macro (form) (empty? form)))",
            "expected `form`, found `bool`",
        ),
        (
            "(def wrong (macro (form) (let (test (empty? form)) (if test test true))))",
            "expected `form`, found `bool`",
        ),
        ("(def wrong (macro (form) first))", "expected `form`, found"),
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
