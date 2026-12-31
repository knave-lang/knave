mod known_templates;
mod lent_clause;
mod lent_clause_problems;
mod lent_rendering;
mod native_clause;
mod native_clause_problems;
mod rust_clauses;
mod template_author;
mod template_origin;
mod template_source;
mod template_types;
mod type_placeholders;

use std::rc::Rc;

use super::Expander;
use super::shape::Shape;
use crate::core::{ExprKind, Leaf, RustClause, RustTemplate};
use crate::diagnostic::Diagnostic;
use crate::reader::Form;
use known_templates::KnownTemplate;
pub(super) use known_templates::KnownTemplates;
use lent_clause::LentClause;
use lent_rendering::LentRendering;
use native_clause::NativeClause;
use rust_clauses::ClausedTemplate;
pub(super) use template_source::TemplateSource;
use template_types::TemplateTypes;
use type_placeholders::TypePlaceholders;

pub(super) struct RustForm<'e, 'x, 's, 'f> {
    expander: &'e mut Expander<'x>,
    shape: &'s Shape<'f>,
}

impl<'e, 'x, 's, 'f> RustForm<'e, 'x, 's, 'f> {
    pub(super) fn new(expander: &'e mut Expander<'x>, shape: &'s Shape<'f>) -> Self {
        Self { expander, shape }
    }

    pub(super) fn lower(mut self) -> Result<ExprKind, Diagnostic> {
        let items = self.shape.at_least(Expander::RUST_PARTS)?;
        let text = self.shape.string(&items[1])?;
        let template = (self.expander).parse_rust_template(text, items[1].span())?;
        let native_clause = NativeClause::new(self.shape, &self.expander.modules);
        let (native, mut stated) = native_clause.split(items)?;
        let lent = LentClause::take_from(&mut stated, self.shape)?;
        let types = self.lower_types(&template, items, lent)?;
        let claused = ClausedTemplate::of(&template, &types.template, items);
        let (clauses, lent) =
            self.lower_clauses(&claused, &stated[Expander::RUST_PARTS..], types.lent)?;
        Ok(ExprKind::Leaf(Leaf::Rust(Rc::new(RustTemplate {
            template: template.text(),
            type_expr: types.template,
            clauses,
            lent: lent.map(Box::new),
            native,
            source: TemplateSource::new(self.expander).at_head(&items[0]),
        }))))
    }

    fn lower_types(
        &mut self,
        template: &KnownTemplate,
        items: &[Form],
        lent: Option<LentClause>,
    ) -> Result<TemplateTypes, Diagnostic> {
        let types = TemplateTypes::lower(self.expander, &items[2], lent)?;
        TypePlaceholders::new(&self.expander.tables.bindings, &types.template)
            .check(template.parsed(), items[1].span())?;
        Ok(types)
    }

    fn lower_clauses(
        &mut self,
        claused: &ClausedTemplate<'_>,
        clauses: &[Form],
        lent: Option<LentRendering>,
    ) -> Result<(Vec<RustClause>, Option<RustClause>), Diagnostic> {
        let clauses = (self.expander).lower_rust_clauses(self.shape, claused, clauses)?;
        let lent = lent
            .map(|lent| lent.lower(self.expander, self.shape, claused))
            .transpose()?;
        Ok((clauses, lent))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use crate::core::ModulePath;
    use crate::diagnostic::DiagnosticCode;
    use crate::expand::{Expander, FixtureRuntime};
    use crate::modules::ModuleSources;
    use crate::source::SourceMap;

    struct FormFixture;

    impl FormFixture {
        const MODULE: &str = "forms";

        fn codes_and_starts(source: &str) -> Vec<(DiagnosticCode, usize)> {
            let mut sources = SourceMap::default();
            let entry = sources.add(Self::MODULE, source);
            let module_sources = ModuleSources::new(PathBuf::from("."), PathBuf::from("."));
            Expander::new(&mut sources, module_sources, &FixtureRuntime)
                .expand(ModulePath::new(Self::MODULE), entry)
                .err()
                .iter()
                .flat_map(|errors| errors.in_source_order())
                .filter_map(|error| {
                    let label = error.labels().next()?;
                    Some((error.code().cloned()?, label.span().range().start))
                })
                .collect()
        }
    }

    #[test]
    fn a_wrong_lent_clause_is_reported_at_each_form_that_writes_it() {
        let form = "(rust \"vec![{0}]\" (fn (i64) (vec i64)) (lent (ref (slice i64)) \"&[]\"))";
        let source = format!("(def first {form})\n(def second {form})");
        let expected: Vec<_> = source
            .match_indices("\"&[]\"")
            .map(|(start, _)| {
                (
                    DiagnosticCode::CLAUSE_PASSES_ARGUMENTS_UNLIKE_TEMPLATE,
                    start,
                )
            })
            .collect();
        assert_eq!(expected.len(), 2);
        assert_eq!(FormFixture::codes_and_starts(&source), expected);
    }
}
