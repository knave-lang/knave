use crate::core::ModulePath;

pub struct EmbeddedModules;

impl EmbeddedModules {
    pub const TEST: &str = "prelude/test";
    pub const TASK: &str = "prelude/task";
    pub const PROJECT_SHAPES: &str = "prelude/project-file";
    pub const DOCUMENTATION: &str = "prelude/documentation";
    pub const DOCSTRINGS: &str = "prelude/internal/docstrings";
    pub const LINT: &str = "prelude/lint";
    pub const TYPES: &str = "prelude/types";
    pub const MAP: &str = "prelude/map";
    const FILES_IN_PAGE_OWNER_ORDER: [(&str, &str); 74] = [
        ("prelude", include_str!("../../prelude/prelude.knv")),
        (
            "prelude/internal/macros",
            include_str!("../../prelude/internal/macros.knv"),
        ),
        (
            "prelude/internal/definition-forms",
            include_str!("../../prelude/internal/definition-forms.knv"),
        ),
        (
            "prelude/internal/text-chunks",
            include_str!("../../prelude/internal/text-chunks.knv"),
        ),
        (
            "prelude/internal/rule-entries",
            include_str!("../../prelude/internal/rule-entries.knv"),
        ),
        (
            "prelude/internal/rule-matching",
            include_str!("../../prelude/internal/rule-matching.knv"),
        ),
        (
            "prelude/internal/rule-repetition",
            include_str!("../../prelude/internal/rule-repetition.knv"),
        ),
        (
            "prelude/internal/rule-filling",
            include_str!("../../prelude/internal/rule-filling.knv"),
        ),
        (
            "prelude/internal/rule-expansion",
            include_str!("../../prelude/internal/rule-expansion.knv"),
        ),
        (
            "prelude/internal/shape-markers",
            include_str!("../../prelude/internal/shape-markers.knv"),
        ),
        (
            "prelude/internal/shape-marker-problems",
            include_str!("../../prelude/internal/shape-marker-problems.knv"),
        ),
        (
            "prelude/internal/doc-statements",
            include_str!("../../prelude/internal/doc-statements.knv"),
        ),
        (
            "prelude/internal/doc-parts",
            include_str!("../../prelude/internal/doc-parts.knv"),
        ),
        (
            "prelude/internal/doc-listings",
            include_str!("../../prelude/internal/doc-listings.knv"),
        ),
        (
            "prelude/internal/doc-pages",
            include_str!("../../prelude/internal/doc-pages.knv"),
        ),
        (
            "prelude/internal/term-notes",
            include_str!("../../prelude/internal/term-notes.knv"),
        ),
        (
            "prelude/internal/doc-headers",
            include_str!("../../prelude/internal/doc-headers.knv"),
        ),
        (
            "prelude/internal/docstring-lines",
            include_str!("../../prelude/internal/docstring-lines.knv"),
        ),
        (
            "prelude/internal/docstring-regions",
            include_str!("../../prelude/internal/docstring-regions.knv"),
        ),
        ("prelude/macros", include_str!("../../prelude/macros.knv")),
        (
            "prelude/internal/foreign-name-problems",
            include_str!("../../prelude/internal/foreign-name-problems.knv"),
        ),
        ("prelude/foreign", include_str!("../../prelude/foreign.knv")),
        ("prelude/logic", include_str!("../../prelude/logic.knv")),
        (
            "prelude/function",
            include_str!("../../prelude/function.knv"),
        ),
        (
            "prelude/internal/syntax",
            include_str!("../../prelude/internal/syntax.knv"),
        ),
        (
            "prelude/internal/keyword-arguments",
            include_str!("../../prelude/internal/keyword-arguments.knv"),
        ),
        (
            "prelude/internal/default-bindings",
            include_str!("../../prelude/internal/default-bindings.knv"),
        ),
        (
            "prelude/internal/call-reading",
            include_str!("../../prelude/internal/call-reading.knv"),
        ),
        ("prelude/syntax", include_str!("../../prelude/syntax.knv")),
        ("prelude/number", include_str!("../../prelude/number.knv")),
        ("prelude/text", include_str!("../../prelude/text.knv")),
        ("prelude/struct", include_str!("../../prelude/struct.knv")),
        (
            "prelude/internal/definer-parts",
            include_str!("../../prelude/internal/definer-parts.knv"),
        ),
        (
            "prelude/internal/enum-definition",
            include_str!("../../prelude/internal/enum-definition.knv"),
        ),
        (
            "prelude/internal/trait-definition",
            include_str!("../../prelude/internal/trait-definition.knv"),
        ),
        (
            "prelude/internal/type-definition",
            include_str!("../../prelude/internal/type-definition.knv"),
        ),
        (
            "prelude/definers",
            include_str!("../../prelude/definers.knv"),
        ),
        (
            "prelude/ownership",
            include_str!("../../prelude/ownership.knv"),
        ),
        (Self::TYPES, include_str!("../../prelude/types.knv")),
        (
            "prelude/internal/enum-cases",
            include_str!("../../prelude/internal/enum-cases.knv"),
        ),
        ("prelude/cases", include_str!("../../prelude/cases.knv")),
        ("prelude/pair", include_str!("../../prelude/pair.knv")),
        (
            "prelude/internal/update-base",
            include_str!("../../prelude/internal/update-base.knv"),
        ),
        (
            "prelude/internal/assoc-arguments",
            include_str!("../../prelude/internal/assoc-arguments.knv"),
        ),
        (
            "prelude/internal/update-forms",
            include_str!("../../prelude/internal/update-forms.knv"),
        ),
        ("prelude/assoc", include_str!("../../prelude/assoc.knv")),
        ("prelude/place", include_str!("../../prelude/place.knv")),
        ("prelude/vec", include_str!("../../prelude/vec.knv")),
        (
            "prelude/iterator",
            include_str!("../../prelude/iterator.knv"),
        ),
        ("prelude/option", include_str!("../../prelude/option.knv")),
        ("prelude/result", include_str!("../../prelude/result.knv")),
        ("prelude/io", include_str!("../../prelude/io.knv")),
        (Self::MAP, include_str!("../../prelude/map.knv")),
        (
            "prelude/sequence",
            include_str!("../../prelude/sequence.knv"),
        ),
        (
            Self::DOCSTRINGS,
            include_str!("../../prelude/internal/docstrings.knv"),
        ),
        (
            "prelude/internal/test-shapes",
            include_str!("../../prelude/internal/test-shapes.knv"),
        ),
        (
            "prelude/internal/run-tests-options",
            include_str!("../../prelude/internal/run-tests-options.knv"),
        ),
        (
            "prelude/internal/test-definition",
            include_str!("../../prelude/internal/test-definition.knv"),
        ),
        (
            "prelude/internal/assertions",
            include_str!("../../prelude/internal/assertions.knv"),
        ),
        (
            "prelude/internal/example-lines",
            include_str!("../../prelude/internal/example-lines.knv"),
        ),
        (
            "prelude/internal/example-reading",
            include_str!("../../prelude/internal/example-reading.knv"),
        ),
        (
            "prelude/internal/example-blocks",
            include_str!("../../prelude/internal/example-blocks.knv"),
        ),
        (
            "prelude/internal/doc-test-collection",
            include_str!("../../prelude/internal/doc-test-collection.knv"),
        ),
        (
            "prelude/internal/test-runs",
            include_str!("../../prelude/internal/test-runs.knv"),
        ),
        (Self::TEST, include_str!("../../prelude/test.knv")),
        (Self::TASK, include_str!("../../prelude/task.knv")),
        (
            Self::PROJECT_SHAPES,
            include_str!("../../prelude/project-file.knv"),
        ),
        (
            Self::DOCUMENTATION,
            include_str!("../../prelude/documentation.knv"),
        ),
        (Self::LINT, include_str!("../../prelude/lint.knv")),
        (
            "prelude/internal/links",
            include_str!("../../prelude/internal/links.knv"),
        ),
        (
            "prelude/internal/table-entries",
            include_str!("../../prelude/internal/table-entries.knv"),
        ),
        (
            "prelude/internal/source-walk",
            include_str!("../../prelude/internal/source-walk.knv"),
        ),
        (
            "prelude/internal/nesting-rule",
            include_str!("../../prelude/internal/nesting-rule.knv"),
        ),
        (
            "prelude/internal/size-rules",
            include_str!("../../prelude/internal/size-rules.knv"),
        ),
    ];
    pub fn paths() -> impl Iterator<Item = &'static str> {
        Self::FILES_IN_PAGE_OWNER_ORDER
            .iter()
            .map(|(path, _)| *path)
    }

    pub fn contains(path: &ModulePath) -> bool {
        Self::position(path).is_some()
    }

    pub fn text(path: &ModulePath) -> Option<&'static str> {
        let (_, text) = Self::FILES_IN_PAGE_OWNER_ORDER[Self::position(path)?];
        Some(text)
    }

    fn position(path: &ModulePath) -> Option<usize> {
        Self::paths().position(|listed| listed == path.as_str())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::EmbeddedModules;
    use crate::core::ModulePath;
    use crate::language::Language;
    use crate::modules::ReservedModulePaths;

    struct PreludeFolder {
        root: PathBuf,
    }

    impl PreludeFolder {
        const DIRECTORY: &str = "prelude";
        const TESTS: &str = "prelude/tests";
        const PRELUDE_FILE: &str = "prelude/prelude";

        fn new() -> Self {
            Self {
                root: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
            }
        }

        fn module_files(&self) -> Vec<PathBuf> {
            let mut files = Vec::new();
            self.collect(&self.root.join(Self::DIRECTORY), &mut files);
            files
        }

        fn collect(&self, directory: &Path, files: &mut Vec<PathBuf>) {
            for entry in fs::read_dir(directory).expect("the prelude folder reads") {
                let path = entry.expect("a prelude entry reads").path();
                if path.is_dir() && !path.ends_with(Self::TESTS) {
                    self.collect(&path, files);
                } else if path.extension() == Some(Language::EXTENSION.as_ref()) {
                    files.push(path);
                }
            }
        }

        fn module_path(&self, file: &Path) -> ModulePath {
            let relative = file
                .strip_prefix(&self.root)
                .expect("a prelude file lies under the root");
            let path = ModulePath::of_file(relative).expect("a prelude file name is text");
            if path.as_str() == Self::PRELUDE_FILE {
                return ModulePath::new(ReservedModulePaths::PRELUDE);
            }
            path
        }
    }

    #[test]
    fn text_finds_every_listed_file_and_contains_agrees() {
        for (position, path) in EmbeddedModules::paths().enumerate() {
            let path = ModulePath::new(path);
            let (_, listed) = EmbeddedModules::FILES_IN_PAGE_OWNER_ORDER[position];
            assert_eq!(EmbeddedModules::text(&path), Some(listed), "{path}");
            assert!(EmbeddedModules::contains(&path), "{path}");
        }
    }

    #[test]
    fn each_prelude_file_outside_its_tests_is_embedded_with_its_text() {
        let folder = PreludeFolder::new();
        let files = folder.module_files();
        for file in &files {
            let path = folder.module_path(file);
            let text = fs::read_to_string(file).expect("a prelude file reads");
            assert_eq!(EmbeddedModules::text(&path), Some(text.as_str()), "{path}");
            assert!(
                EmbeddedModules::paths().any(|listed| listed == path.as_str()),
                "{path}"
            );
        }
        assert_eq!(files.len(), EmbeddedModules::paths().count());
    }

    #[test]
    fn a_module_outside_the_prelude_is_not_embedded() {
        assert!(!EmbeddedModules::contains(&ModulePath::new(
            "prelude/tests/text"
        )));
        assert_eq!(EmbeddedModules::text(&ModulePath::new("geometry")), None);
        assert!(EmbeddedModules::contains(&ModulePath::new(
            EmbeddedModules::LINT
        )));
    }
}
