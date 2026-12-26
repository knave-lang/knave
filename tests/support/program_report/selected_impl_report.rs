use knave::source::{SourceMap, Span};
use knave::types::{
    GenericId, ImplPosition, ImplSelection, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

pub struct SelectedImplReport<'p> {
    program: &'p TypedProgram,
    sources: &'p SourceMap,
}

impl<'p> SelectedImplReport<'p> {
    pub fn new(program: &'p TypedProgram, sources: &'p SourceMap) -> Self {
        Self { program, sources }
    }

    pub fn text(&self) -> String {
        self.program
            .entry_module()
            .definitions
            .iter()
            .map(|definition| self.of_expression(&definition.value))
            .collect()
    }

    fn of_expression(&self, expr: &TypedExpr) -> String {
        let children = expr.children().into_iter();
        self.line(expr).unwrap_or_default()
            + &children
                .map(|child| self.of_expression(child))
                .collect::<String>()
    }

    fn line(&self, expr: &TypedExpr) -> Option<String> {
        let TypedExprKind::Leaf(TypedLeaf::Global(method, Some(selected))) = &expr.kind else {
            return None;
        };
        let position = self.sources.locations().start_of(expr.span);
        let name = self.program.bindings.get(*method).name();
        let chosen = self.chosen(*selected);
        Some(format!("{position} {name}: {chosen}\n"))
    }

    fn chosen(&self, selected: ImplSelection) -> String {
        match selected {
            ImplSelection::Written(position) => self.written(position),
            ImplSelection::RustImpl => "impl of Rust".to_string(),
            ImplSelection::NotFound => "no impl found".to_string(),
            ImplSelection::TypeParameter(parameter) => {
                format!("chosen by the type parameter {}", self.parameter(parameter))
            }
            ImplSelection::TraitObject(object) => {
                let object = self.program.bindings.get(object).name();
                format!("chosen by the {object} object")
            }
        }
    }

    fn written(&self, position: ImplPosition) -> String {
        let implementation = position.among(self.program.declarations.traits().impls());
        let implemented = self.program.bindings.get(implementation.trait_binding);
        let implementor = self.source_text(implementation.implementor_span);
        format!("impl {} {implementor}", implemented.name())
    }

    fn parameter(&self, parameter: GenericId) -> &str {
        &self.program.generics[&parameter].name
    }

    fn source_text(&self, span: Span) -> &str {
        &self.sources.file(span.source()).text()[span.range()]
    }
}
