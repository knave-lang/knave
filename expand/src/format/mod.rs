mod as_written_checks;
mod block;
mod body_lists;
mod code_chunk;
mod code_layout;
mod code_region;
mod code_spacing;
mod docstring_code;
mod docstring_layouts;
mod docstring_line;
mod docstring_lines;
mod docstring_part;
mod docstring_place;
mod docstring_regions;
mod docstring_syntax;
mod fill_width;
mod format_problems;
mod format_rules;
mod import_group;
mod import_join;
mod import_order;
mod laid_out_token;
mod layout;
mod list_plan;
mod list_role;
mod list_roles;
mod markdown_fence;
mod meaning;
mod measure;
mod method_entries;
mod missed_module;
mod missing_module_warnings;
mod nested_lists;
mod one_line_measure;
mod one_line_rule;
mod printed_text;
mod region_layout;
#[cfg(test)]
mod shape_catalog_fixture;
mod shape_reader;
mod shapes;
mod syntax_tree;
mod top_level_printer;
mod tree_docstrings;
mod unit;
mod unreadable_cause;
mod unreadable_code;
mod unreadable_span;
mod use_form;
mod written_gap;

pub use docstring_syntax::DocstringSyntax;
pub use markdown_fence::MarkdownFence;
pub use shape_reader::ModuleLookup;
pub use shapes::{Shape, ShapeCatalog, ShapeStatement};

use crate::core::ModulePath;
use crate::diagnostic::Diagnostics;
use crate::reader::{Form, Reader};
use crate::source::{SourceFile, SourceMap};
use code_layout::CodeLayout;
use code_spacing::CodeSpacing;
use docstring_code::DocstringCode;
use docstring_layouts::DocstringLayouts;
use docstring_line::DocstringLine;
use format_rules::FormatRules;
use import_order::ImportSorter;
use layout::LayoutEngine;
use meaning::MeaningComparison;
use missing_module_warnings::MissingModuleWarnings;
use shape_reader::ShapeReader;
use syntax_tree::SyntaxTree;
use top_level_printer::TopLevelPrinter;
use tree_docstrings::TreeDocstrings;
use unreadable_span::UnreadableSpan;

pub struct SourceFormatter {
    shape_reader: ShapeReader,
    missing_modules: MissingModuleWarnings,
    syntax: DocstringSyntax,
}

#[derive(Debug)]
pub enum FormatFailure {
    Unreadable(Diagnostics),
    ChangedMeaning,
    Unstable,
}

pub struct FormattedSource {
    pub text: String,
    pub warnings: Diagnostics,
    pub missing_modules: Diagnostics,
}

struct FormattedText<'s> {
    rules: FormatRules<'s>,
    text: String,
    unreadable: Vec<UnreadableSpan>,
}

impl SourceFormatter {
    const FORMATTED_SOURCE: &'static str = "<formatted>";

    pub fn new(syntax: DocstringSyntax) -> Self {
        Self {
            shape_reader: ShapeReader::default(),
            missing_modules: MissingModuleWarnings::default(),
            syntax,
        }
    }

    pub fn format(
        &mut self,
        source: &SourceFile,
        lookup: &ModuleLookup,
    ) -> Result<FormattedSource, FormatFailure> {
        let written = Reader::new(source)
            .read()
            .map_err(FormatFailure::Unreadable)?;
        let shapes = self.shape_reader.catalog(&written, lookup);
        let rules = FormatRules {
            shapes: &shapes,
            syntax: &self.syntax,
        };
        let mut layouts = DocstringLayouts::new(rules);
        let formatted = FormattedText::lay_out(source.text(), &mut layouts);
        formatted.verify(&written, source.text(), &mut layouts)?;
        Ok(FormattedSource {
            text: formatted.text,
            warnings: Self::warnings_of(source, formatted.unreadable),
            missing_modules: self.missing_modules.warnings_for(&written, lookup),
        })
    }

    pub fn lay_out_page(
        &mut self,
        page: &SourceFile,
        module: &ModulePath,
        lookup: &ModuleLookup,
    ) -> FormattedSource {
        let shapes = self.shape_reader.catalog_of_module(module, lookup);
        let lines = DocstringLine::split(page.text());
        let laid_out = DocstringCode::of_pages(FormatRules {
            shapes: &shapes,
            syntax: &self.syntax,
        })
        .lay_out(&lines);
        let unreadable = laid_out.unreadable.into_iter().map(|code| {
            UnreadableSpan::of_code(code, DocstringLine::page_range(&lines, code.line))
        });
        FormattedSource {
            text: laid_out.lines.join("\n"),
            warnings: Self::warnings_of(page, unreadable),
            missing_modules: Diagnostics::default(),
        }
    }

    fn warnings_of(
        source: &SourceFile,
        unreadable: impl IntoIterator<Item = UnreadableSpan>,
    ) -> Diagnostics {
        let mut warnings = Diagnostics::default();
        for span in unreadable {
            warnings.push(span.warning_in(source.id()));
        }
        warnings
    }
}

impl<'s> FormattedText<'s> {
    const FILE_LAYOUT: CodeLayout = CodeLayout {
        column: 0,
        spacing: CodeSpacing::Separated,
    };

    fn lay_out(text: &str, layouts: &mut DocstringLayouts<'s>) -> Self {
        let rules = layouts.rules();
        let mut tree = SyntaxTree::build(text);
        ImportSorter::sort(&mut tree);
        let unreadable = TreeDocstrings::new(layouts).lay_out(&mut tree);
        let mut engine = LayoutEngine::new(rules.shapes);
        let mut text = TopLevelPrinter::new(&mut engine, Self::FILE_LAYOUT)
            .print(&tree)
            .into_string();
        if !text.is_empty() {
            text.push('\n');
        }
        Self {
            rules,
            text,
            unreadable,
        }
    }

    fn verify(
        &self,
        written: &[Form],
        written_text: &str,
        layouts: &mut DocstringLayouts<'s>,
    ) -> Result<(), FormatFailure> {
        let comparison = MeaningComparison::new(self.rules.shapes, self.rules.syntax);
        let keeps_meaning = comparison.same_comments(written_text, &self.text)
            && self
                .read()
                .is_some_and(|formatted| comparison.same_forms(written, &formatted));
        if !keeps_meaning {
            return Err(FormatFailure::ChangedMeaning);
        }
        let again = Self::lay_out(&self.text, layouts);
        if again.text != self.text {
            return Err(FormatFailure::Unstable);
        }
        Ok(())
    }

    fn read(&self) -> Option<Vec<Form>> {
        let mut sources = SourceMap::default();
        let source = sources.add(SourceFormatter::FORMATTED_SOURCE, self.text.as_str());
        Reader::new(sources.file(source)).read().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::{DocstringLayouts, FormatFailure, FormatRules, FormattedText, ShapeCatalog};
    use crate::format::docstring_syntax::{DocstringSyntax, DocstringSyntaxFixture};
    use crate::format::shape_catalog_fixture::ShapeCatalogFixture;
    use crate::reader::{Form, Reader};
    use crate::source::SourceMap;

    struct CheckFixture {
        shapes: ShapeCatalog,
        syntax: DocstringSyntax,
    }

    impl CheckFixture {
        fn with_docstring_shape() -> Self {
            Self {
                shapes: ShapeCatalogFixture::stated(
                    "(header-shape (defn name parameters) :docstring)",
                ),
                syntax: DocstringSyntaxFixture::syntax(),
            }
        }

        fn verify(&self, written: &str, formatted: &str) -> Result<(), FormatFailure> {
            let rules = FormatRules {
                shapes: &self.shapes,
                syntax: &self.syntax,
            };
            FormattedText {
                rules,
                text: formatted.to_string(),
                unreadable: Vec::new(),
            }
            .verify(
                &Self::forms(written),
                written,
                &mut DocstringLayouts::new(rules),
            )
        }

        fn forms(text: &str) -> Vec<Form> {
            let mut sources = SourceMap::default();
            let source = sources.add("written", text);
            Reader::new(sources.file(source))
                .read()
                .unwrap_or_else(|_| panic!("the text reads"))
        }
    }

    #[test]
    fn text_that_reads_to_other_forms_changes_the_meaning() {
        let fixture = CheckFixture::with_docstring_shape();
        assert!(matches!(
            fixture.verify("(add 1 2)", "(add 1 3)\n"),
            Err(FormatFailure::ChangedMeaning)
        ));
    }

    #[test]
    fn text_that_lays_out_differently_again_is_unstable() {
        let fixture = CheckFixture::with_docstring_shape();
        assert!(matches!(
            fixture.verify("(add 1 2)", "(add 1\n     2)\n"),
            Err(FormatFailure::Unstable)
        ));
    }

    #[test]
    fn a_moved_docstring_line_keeps_the_meaning() {
        let fixture = CheckFixture::with_docstring_shape();
        let written = "(defn f ()\n      \"Doc.\n      More.\"\n      1)";
        let formatted = "(defn f ()\n  \"Doc.\n  More.\"\n  1)\n";
        assert!(fixture.verify(written, formatted).is_ok());
    }

    #[test]
    fn a_moved_line_of_a_string_that_is_no_docstring_changes_the_meaning() {
        let fixture = CheckFixture::with_docstring_shape();
        let written = "(def f\n      \"Text.\n      More.\")";
        let formatted = "(def f\n  \"Text.\n  More.\")\n";
        assert!(matches!(
            fixture.verify(written, formatted),
            Err(FormatFailure::ChangedMeaning)
        ));
    }

    #[test]
    fn a_number_keeps_its_written_text() {
        let fixture = CheckFixture::with_docstring_shape();
        assert!(matches!(
            fixture.verify("(add 1_000)", "(add 1000)\n"),
            Err(FormatFailure::ChangedMeaning)
        ));
    }

    #[test]
    fn text_that_drops_a_comment_changes_the_meaning() {
        let fixture = CheckFixture::with_docstring_shape();
        assert!(matches!(
            fixture.verify("(f :key ; why\n   value)", "(f :key value)\n"),
            Err(FormatFailure::ChangedMeaning)
        ));
    }

    #[test]
    fn a_moved_line_of_a_last_string_in_docstring_position_changes_the_meaning() {
        let fixture = CheckFixture::with_docstring_shape();
        let written = "(defn f ()\n      \"Text.\n      More.\")";
        let formatted = "(defn f ()\n  \"Text.\n  More.\")\n";
        assert!(matches!(
            fixture.verify(written, formatted),
            Err(FormatFailure::ChangedMeaning)
        ));
    }

    #[test]
    fn text_that_merges_two_comments_changes_the_meaning() {
        let fixture = CheckFixture::with_docstring_shape();
        assert!(matches!(
            fixture.verify("(f (g a ; c1\n) ; c2\n b)", "(f (g a) ; c1 ; c2\n   b)\n"),
            Err(FormatFailure::ChangedMeaning)
        ));
    }

    #[test]
    fn sorted_import_names_keep_the_meaning() {
        let fixture = CheckFixture::with_docstring_shape();
        assert!(
            fixture
                .verify("(use m b a)\n(export d c)", "(use m a b)\n\n(export c d)\n")
                .is_ok()
        );
    }

    #[test]
    fn an_import_list_with_another_name_changes_the_meaning() {
        let fixture = CheckFixture::with_docstring_shape();
        assert!(matches!(
            fixture.verify("(use m b a)", "(use m a c)\n"),
            Err(FormatFailure::ChangedMeaning)
        ));
    }

    #[test]
    fn an_import_from_another_module_changes_the_meaning() {
        let fixture = CheckFixture::with_docstring_shape();
        assert!(matches!(
            fixture.verify("(use m b a)", "(use n a b)\n"),
            Err(FormatFailure::ChangedMeaning)
        ));
    }

    #[test]
    fn a_reordered_call_changes_the_meaning() {
        let fixture = CheckFixture::with_docstring_shape();
        assert!(matches!(
            fixture.verify("(f b a)", "(f a b)\n"),
            Err(FormatFailure::ChangedMeaning)
        ));
    }

    #[test]
    fn a_list_that_loses_a_form_changes_the_meaning() {
        let fixture = CheckFixture::with_docstring_shape();
        assert!(matches!(
            fixture.verify("(f a b)", "(f a)\n"),
            Err(FormatFailure::ChangedMeaning)
        ));
    }

    #[test]
    fn a_reordered_quoted_import_changes_the_meaning() {
        let fixture = CheckFixture::with_docstring_shape();
        assert!(matches!(
            fixture.verify(
                "(def x (quote (use m b a)))",
                "(def x (quote (use m a b)))\n"
            ),
            Err(FormatFailure::ChangedMeaning)
        ));
    }

    #[test]
    fn an_import_that_loses_a_name_changes_the_meaning() {
        let fixture = CheckFixture::with_docstring_shape();
        assert!(matches!(
            fixture.verify("(use m a b)", "(use m a)\n"),
            Err(FormatFailure::ChangedMeaning)
        ));
    }
}
