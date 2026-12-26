use std::path::PathBuf;

use super::Expander;
use crate::core::{CoreModule, Expr, ExprKind, ItemKind, Leaf, ModulePath, Native};
use crate::modules::{EmbeddedModules, ModuleSources};
use crate::reader::{Form, FormKind, Reader};
use crate::source::SourceMap;

struct PreludeNativeAudit {
    sources: SourceMap,
    templates_without_native: Vec<String>,
}

impl PreludeNativeAudit {
    const FORMS_ABOUT_SHAPES: [&str; 2] = ["document", "header-shape"];

    fn of_the_prelude() -> Self {
        Self::of(EmbeddedModules::paths().map(|path| {
            let text = EmbeddedModules::text(&ModulePath::new(path));
            (path, text.expect("a listed module is embedded"))
        }))
    }

    fn of<'t>(modules: impl Iterator<Item = (&'t str, &'t str)>) -> Self {
        let mut audit = Self {
            sources: SourceMap::default(),
            templates_without_native: Vec::new(),
        };
        modules.for_each(|(path, text)| audit.read_module(path, text));
        audit
    }

    fn read_module(&mut self, path: &str, text: &str) {
        let source = self.sources.add(path, text);
        let forms = Reader::new(self.sources.file(source))
            .read()
            .unwrap_or_else(|_| panic!("{path} reads"));
        for form in &forms {
            self.read_form(form);
        }
    }

    fn read_form(&mut self, form: &Form) {
        let Some(items) = form.as_list() else {
            return;
        };
        if Self::FORMS_ABOUT_SHAPES
            .iter()
            .any(|name| Self::is_headed_by(form, name))
        {
            return;
        }
        if Self::makes_a_template(items) && !items.iter().any(Self::names_a_native) {
            let location = self.sources.locations().named(form.span());
            self.templates_without_native.push(location);
        }
        for item in items {
            self.read_form(item);
        }
    }

    fn makes_a_template(items: &[Form]) -> bool {
        items.iter().any(|item| Self::quotes(item, "rust")) || Self::is_template(items)
    }

    fn is_template(items: &[Form]) -> bool {
        let [head, template, parts @ ..] = items else {
            return false;
        };
        Self::is_symbol(head, "rust")
            && matches!(template.kind(), FormKind::String(_) | FormKind::List(_))
            && !parts.iter().all(Self::is_part_of_a_type_definition)
    }

    fn is_part_of_a_type_definition(part: &Form) -> bool {
        Self::is_symbol(part, "bare") || Self::is_headed_by(part, "drop")
    }

    fn names_a_native(item: &Form) -> bool {
        match item.as_list() {
            Some([head, _]) if Self::is_symbol(head, Native::CLAUSE) => true,
            Some([head, clause]) if Self::is_symbol(head, "quote") => {
                Self::is_headed_by(clause, Native::CLAUSE)
            }
            Some([head, clause, _]) if Self::is_symbol(head, "list") => {
                Self::quotes(clause, Native::CLAUSE)
            }
            _ => false,
        }
    }

    fn quotes(form: &Form, name: &str) -> bool {
        matches!(form.as_list(), Some([head, quoted])
            if Self::is_symbol(head, "quote") && Self::is_symbol(quoted, name))
    }

    fn is_headed_by(form: &Form, name: &str) -> bool {
        let head = form.as_list().and_then(<[Form]>::first);
        head.is_some_and(|head| Self::is_symbol(head, name))
    }

    fn is_symbol(form: &Form, name: &str) -> bool {
        form.as_symbol().is_some_and(|symbol| symbol.name() == name)
    }
}

struct ExpandedNatives {
    names: Vec<Option<String>>,
}

impl ExpandedNatives {
    fn of_main(body: &str) -> Self {
        Self::of_program(format!("(defn main () {body})"))
    }

    fn of_program(text: String) -> Self {
        let mut sources = SourceMap::default();
        let entry = sources.add("fixture", text);
        let module_sources = ModuleSources::new(PathBuf::from("."), PathBuf::from("."));
        let program = Expander::new(&mut sources, module_sources)
            .expand(ModulePath::new("fixture"), entry)
            .expect("the source expands");
        let mut natives = Self { names: Vec::new() };
        natives.read_module(program.entry_module());
        natives
    }

    fn read_module(&mut self, module: &CoreModule) {
        for item in &module.items {
            if let ItemKind::Def(_, value) = &item.kind {
                self.read_value(value);
            }
        }
    }

    fn read_value(&mut self, value: &Expr) {
        if let ExprKind::Leaf(Leaf::Rust(template)) = value.kind() {
            let name = template.native.as_ref().map(Native::name);
            self.names.push(name.map(str::to_string));
        }
        for child in value.children() {
            self.read_value(child);
        }
    }

    fn named(&self) -> Vec<&str> {
        self.names
            .iter()
            .map(|name| name.as_deref().unwrap_or("no native"))
            .collect()
    }
}

#[test]
fn every_prelude_template_names_its_native() {
    let audit = PreludeNativeAudit::of_the_prelude();
    assert_eq!(audit.templates_without_native, Vec::<String>::new());
}

#[test]
fn a_template_without_a_native_is_reported() {
    for text in [
        "(def add (rust \"{0} + {1}\" (fn (int int) int)))",
        "(def pi (rust \"PI\" f64))",
        "(template (rust (unquote text) string (i64 \"{0}\")))",
        "(list (quote rust) text (quote string))",
        "(prepend (quote rust) parts)",
    ] {
        let audit = PreludeNativeAudit::of([("fixture", text)].into_iter());
        assert_eq!(audit.templates_without_native.len(), 1, "{text}");
    }
}

#[test]
fn a_template_with_a_native_is_not_reported() {
    for text in [
        "(def add (rust \"{0} + {1}\" (fn (int int) int) (native add)))",
        "(list (quote rust) text (quote string) (quote (native format)))",
        "(list (quote rust) text (quote string) (list (quote native) name))",
    ] {
        let audit = PreludeNativeAudit::of([("fixture", text)].into_iter());
        assert_eq!(
            audit.templates_without_native,
            Vec::<String>::new(),
            "{text}"
        );
    }
}

#[test]
fn a_clause_that_names_a_rust_type_is_no_template() {
    for text in [
        "(deftype stdin (rust \"std::io::Stdin\") (drop none))",
        "(defenum (option value) (rust \"Option\" bare (drop none)) none)",
        "(document (rust \"template\" type) \"Inlines a template.\")",
        "(header-shape (rust template))",
    ] {
        let audit = PreludeNativeAudit::of([("fixture", text)].into_iter());
        assert_eq!(
            audit.templates_without_native,
            Vec::<String>::new(),
            "{text}"
        );
    }
}

#[test]
fn a_template_that_a_prelude_macro_builds_holds_its_native() {
    for (call, native) in [
        ("(print 1)", "print"),
        ("(println 1)", "print-line"),
        ("(eprint 1)", "print-error"),
        ("(eprintln 1)", "print-error-line"),
        ("(str 1 2)", "format"),
        ("(str \"a\")", "string-literal"),
        ("(char \"a\")", "char"),
        ("(vec)", "vec"),
        ("(vec 1)", "vec"),
        ("(sorted-map)", "sorted-map"),
        ("(hash-map 1 2)", "hash-map"),
    ] {
        assert_eq!(ExpandedNatives::of_main(call).named(), [native], "{call}");
    }
}

#[test]
fn a_template_that_a_program_macro_gets_by_expanding_a_prelude_call_holds_its_native() {
    let program = "(use code expand-call)
        (def printed (macro (form) (expand-call (quote (println 1)))))
        (defn main () (printed))";
    let natives = ExpandedNatives::of_program(program.to_string());
    assert_eq!(natives.named(), ["print-line"]);
}

#[test]
fn a_list_of_enum_cases_holds_the_natives_of_its_templates() {
    let program = "(defenum light red green) (defn main () (cases light))";
    let natives = ExpandedNatives::of_program(program.to_string());
    assert!(natives.named().contains(&"slice"), "{:?}", natives.names);
    assert!(!natives.names.contains(&None), "{:?}", natives.names);
}
