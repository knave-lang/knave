use crate::core::{FieldLabel, FieldSpelling, Keyword, ModuleId};
use crate::diagnostic::Diagnostic;
use crate::expand::shape::Shape;
use crate::modules::ModuleRegistry;
use crate::reader::{Form, Symbol};

pub(in crate::expand) struct FieldLabels<'t> {
    modules: &'t ModuleRegistry,
    current_module: Option<ModuleId>,
}

impl<'t> FieldLabels<'t> {
    pub(in crate::expand) fn new(
        modules: &'t ModuleRegistry,
        current_module: Option<ModuleId>,
    ) -> Self {
        Self {
            modules,
            current_module,
        }
    }

    pub(in crate::expand) fn keyword_or_bare(
        &self,
        shape: &Shape,
        label: &Form,
    ) -> Result<FieldLabel, Diagnostic> {
        self.keyword(label)
            .map_or_else(|| self.bare(shape, label), Ok)
    }

    pub(in crate::expand) fn keyword(&self, label: &Form) -> Option<FieldLabel> {
        let symbol = label.as_symbol()?;
        let field_name = Keyword::field_name(symbol.name())?;
        Some(FieldLabel {
            name: field_name.into(),
            span: label.span(),
            spelling: FieldSpelling::Keyword,
            written_in: self.writing_module(symbol).into(),
        })
    }

    pub(in crate::expand) fn bare(
        &self,
        shape: &Shape,
        label: &Form,
    ) -> Result<FieldLabel, Diagnostic> {
        let symbol = shape.symbol(label)?;
        Ok(FieldLabel {
            name: symbol.shared_name(),
            span: label.span(),
            spelling: FieldSpelling::Bare,
            written_in: self.writing_module(symbol).into(),
        })
    }

    fn writing_module(&self, label: &Symbol) -> Option<ModuleId> {
        self.current_module
            .filter(|module| self.modules.get(*module).scopes().are_on(label))
            .or_else(|| self.other_writing_module(label))
    }

    fn other_writing_module(&self, label: &Symbol) -> Option<ModuleId> {
        self.modules.find_by_scopes(|scopes| scopes.are_on(label))
    }
}

#[cfg(test)]
mod tests {
    use crate::core::{
        BodyItem, Expr, ExprKind, FieldLabel, ItemKind, ModuleId, ModulePath, StructExpr,
        TypeExprKind,
    };
    use crate::expand::Expander;
    use crate::expand::FixtureRuntime;
    use crate::expand::expanded_module::ExpandedModule;
    use crate::source::SourceMap;

    struct LabelsFixture<'s> {
        expander: Expander<'s>,
        shapes: ModuleId,
        user: ModuleId,
    }

    impl<'s> LabelsFixture<'s> {
        const SHAPES: &'static str = "(use code list)
(export unit-box width-of width-reader)
(defstruct box :width i64)
(defn unit-box () (->box :width 1))
(defmacro width-of (value) (list (quote :width) value))
(defmacro width-reader () (template :width))
";
        const IMPORTS: &'static str = "(use shapes unit-box width-of width-reader)\n";

        fn new(sources: &'s mut SourceMap, user_text: &str) -> Self {
            let shapes = sources.add("shapes", Self::SHAPES);
            let mut expander =
                Expander::new(sources, ExpandedModule::module_sources(), &FixtureRuntime)
                    .with_prelude(ExpandedModule::saved_prelude());
            let shapes = expander.load_source_module(ModulePath::new("shapes"), &[shapes]);
            let user = (expander.sources).add("user", format!("{}{user_text}", Self::IMPORTS));
            let user = expander.load_source_module(ModulePath::new("user"), &[user]);
            assert!(expander.take_diagnostics().into_result(()).is_ok());
            Self {
                expander,
                shapes,
                user,
            }
        }

        fn items(&self, module: ModuleId) -> impl Iterator<Item = &ItemKind> {
            let expanded = &self.expander.tables.expanded[&module];
            expanded.items.iter().map(|item| &item.kind)
        }

        fn function_label(&self) -> &FieldLabel {
            let expanded = &self.expander.tables.expanded[&self.user];
            let (_, function) = expanded
                .definitions()
                .last()
                .expect("a function is defined");
            Self::label_of(Self::result_of(function))
        }

        fn result_of(function: &Expr) -> &Expr {
            let ExprKind::Fn(lambda) = function.kind() else {
                panic!("the definition is a function");
            };
            match lambda.body.items.last() {
                Some(BodyItem::Expr(result)) => result,
                _ => panic!("the body ends in an expression"),
            }
        }

        fn label_of(expr: &Expr) -> &FieldLabel {
            match expr.kind() {
                ExprKind::Struct(StructExpr::Field(_, label)) => label,
                ExprKind::Struct(StructExpr::Update(_, fields)) => &fields[0].0,
                ExprKind::Fn(lambda) => lambda.origin.field_keyword().expect("a field reader"),
                _ => panic!("the expression names a field"),
            }
        }
    }

    #[test]
    fn a_label_the_user_writes_belongs_to_the_module_of_the_user() {
        let mut sources = SourceMap::default();
        let fixture = LabelsFixture::new(&mut sources, "(defn read () (:width (unit-box)))");
        assert_eq!(fixture.function_label().written_in.id(), Some(fixture.user));
    }

    #[test]
    fn a_label_a_macro_quotes_belongs_to_the_module_of_the_macro() {
        let mut sources = SourceMap::default();
        let fixture = LabelsFixture::new(&mut sources, "(defn read () (width-of (unit-box)))");
        assert_eq!(
            fixture.function_label().written_in.id(),
            Some(fixture.shapes)
        );
    }

    #[test]
    fn a_label_in_a_macro_template_belongs_to_the_module_of_the_macro() {
        let mut sources = SourceMap::default();
        let fixture = LabelsFixture::new(&mut sources, "(defn reader () (width-reader))");
        assert_eq!(
            fixture.function_label().written_in.id(),
            Some(fixture.shapes)
        );
    }

    #[test]
    fn a_label_that_assoc_passes_through_belongs_to_the_module_of_the_user() {
        let mut sources = SourceMap::default();
        let fixture =
            LabelsFixture::new(&mut sources, "(defn widen () (assoc (unit-box) :width 2))");
        assert_eq!(fixture.function_label().written_in.id(), Some(fixture.user));
    }

    #[test]
    fn a_label_that_update_passes_through_belongs_to_the_module_of_the_user() {
        let mut sources = SourceMap::default();
        let fixture = LabelsFixture::new(
            &mut sources,
            "(defn widen (value) (update value :width inc))",
        );
        assert_eq!(fixture.function_label().written_in.id(), Some(fixture.user));
    }

    #[test]
    fn a_declared_field_belongs_to_the_module_of_its_struct() {
        let mut sources = SourceMap::default();
        let fixture = LabelsFixture::new(&mut sources, "");
        let declared = fixture.items(fixture.shapes).find_map(|item| match item {
            ItemKind::Struct(_, _, fields) => Some(&fields[0].0),
            _ => None,
        });
        let written_in = declared
            .expect("the module declares a struct")
            .written_in
            .id();
        assert_eq!(written_in, Some(fixture.shapes));
    }

    #[test]
    fn a_field_that_a_has_bound_names_belongs_to_the_module_of_the_user() {
        let mut sources = SourceMap::default();
        let fixture = LabelsFixture::new(
            &mut sources,
            "(type read (where ((a (has :width i64))) (fn ((ref a)) i64)))
             (defn read (value) (:width value))",
        );
        let binders = fixture.items(fixture.user).find_map(|item| match item {
            ItemKind::Signature(_, signature) => match signature.kind() {
                TypeExprKind::Where(binders, _) => Some(binders),
                _ => None,
            },
            _ => None,
        });
        let bound = &binders.expect("the signature has a `where`")[0].bounds[0];
        let field = bound.field.as_ref().expect("the bound names a field");
        assert_eq!(field.written_in.id(), Some(fixture.user));
    }
}
