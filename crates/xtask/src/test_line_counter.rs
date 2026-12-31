use std::collections::BTreeSet;

use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{ImplItem, Item, TraitItem};

use crate::source_file::SourceFile;
use crate::test_code::TestCode;
use crate::test_modules::TestModuleFiles;

pub struct TestLineCounter {
    test_files: TestModuleFiles,
}

impl TestLineCounter {
    pub fn new(sources: &[SourceFile]) -> Self {
        Self {
            test_files: TestModuleFiles::find(sources),
        }
    }

    pub fn count(&self, source: &SourceFile) -> usize {
        if self.holds_only_tests(source) {
            source.line_count()
        } else {
            TestItemLines::count(source.syntax())
        }
    }

    fn holds_only_tests(&self, source: &SourceFile) -> bool {
        self.test_files.contains(source) || TestCode::marks(&source.syntax().attrs)
    }
}

#[derive(Default)]
struct TestItemLines {
    lines: BTreeSet<usize>,
}

impl TestItemLines {
    fn count(syntax: &syn::File) -> usize {
        let mut found = Self::default();
        found.visit_file(syntax);
        found.lines.len()
    }

    fn add(&mut self, node: &impl Spanned) {
        let span = node.span();
        self.lines.extend(span.start().line..=span.end().line);
    }
}

impl<'ast> Visit<'ast> for TestItemLines {
    fn visit_item(&mut self, item: &'ast Item) {
        if TestCode::marks_item(item) {
            self.add(item);
        } else {
            visit::visit_item(self, item);
        }
    }

    fn visit_impl_item(&mut self, item: &'ast ImplItem) {
        if TestCode::marks_tokens(item) {
            self.add(item);
        } else {
            visit::visit_impl_item(self, item);
        }
    }

    fn visit_trait_item(&mut self, item: &'ast TraitItem) {
        if TestCode::marks_tokens(item) {
            self.add(item);
        } else {
            visit::visit_trait_item(self, item);
        }
    }
}
