use std::path::Path;

use crate::census::Census;
use crate::failure::TaskFailure;
use crate::production_sources::ProductionSources;
use crate::ratchet::{Counts, Limit, Measurement, Unit};
use crate::source_file::SourceFile;
use crate::test_line_counter::TestLineCounter;

pub struct ProductionLineCensus;

impl ProductionLineCensus {
    const MAXIMUM_PRODUCTION_LINES: usize = 300;
    pub const LIMIT: Limit = Limit {
        name: "production_lines",
        maximum: Self::MAXIMUM_PRODUCTION_LINES,
        subjects: "Rust files",
        unit: Unit::new("production line", "production lines"),
        advice: "Split it by responsibility.",
    };

    fn count_lines(sources: &[SourceFile]) -> Counts {
        let test_lines = TestLineCounter::new(sources);
        sources
            .iter()
            .map(|source| {
                let count = source.line_count() - test_lines.count(source);
                (source.relative().to_string(), count)
            })
            .collect()
    }
}

impl Census for ProductionLineCensus {
    fn measure(&self, root: &Path) -> Result<Vec<Measurement>, TaskFailure> {
        let sources = ProductionSources::new(root).files()?;
        Ok(vec![Measurement {
            limit: Self::LIMIT,
            counts: Self::count_lines(&sources),
        }])
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::ProductionLineCensus;
    use crate::ratchet::Counts;
    use crate::source_file::SourceFile;

    struct SourceText;

    impl SourceText {
        fn production_lines(text: &str) -> usize {
            Self::census(&[("src/a.rs", text)])["src/a.rs"]
        }

        fn census(files: &[(&str, &str)]) -> Counts {
            let sources: Vec<SourceFile> = files
                .iter()
                .map(|(path, text)| Self::source(path, text))
                .collect();
            ProductionLineCensus::count_lines(&sources)
        }

        fn source(path: &str, text: &str) -> SourceFile {
            SourceFile::parse(PathBuf::from(path), path.to_string(), text)
                .expect("the source parses")
        }
    }

    #[test]
    fn the_production_line_limit_is_300() {
        assert_eq!(ProductionLineCensus::LIMIT.maximum, 300);
    }

    #[test]
    fn a_file_without_test_code_counts_every_physical_line() {
        let text = "fn area() -> u32 {\n    4\n}\n\nfn side() -> u32 {\n    2\n}\n";
        assert_eq!(SourceText::production_lines(text), 7);
    }

    #[test]
    fn a_test_module_and_its_attribute_do_not_count() {
        let text =
            "fn area() -> u32 {\n    4\n}\n\n#[cfg(test)]\nmod tests {\n    fn helper() {}\n}\n";
        assert_eq!(SourceText::production_lines(text), 4);
    }

    #[test]
    fn a_test_method_partway_through_an_impl_does_not_count() {
        let text = "\
struct Square;

impl Square {
    fn side(&self) -> u32 {
        2
    }

    /// Builds a square for the tests.
    #[cfg(test)]
    fn sample() -> Self {
        Square
    }

    fn area(&self) -> u32 {
        4
    }
}
";
        assert_eq!(SourceText::production_lines(text), 12);
    }

    #[test]
    fn a_test_item_partway_through_a_file_does_not_count() {
        let text = "\
#[cfg(test)]
pub struct Fixture;

#[cfg(test)]
impl Fixture {
    fn new() -> Self {
        Fixture
    }
}

fn area() -> u32 {
    4
}
";
        assert_eq!(SourceText::production_lines(text), 5);
    }

    #[test]
    fn a_test_item_inside_a_production_module_does_not_count() {
        let text = "mod shapes {\n    #[cfg(test)]\n    fn sample() {}\n\n    fn area() {}\n}\n";
        assert_eq!(SourceText::production_lines(text), 4);
    }

    #[test]
    fn a_test_item_inside_a_production_method_does_not_count() {
        let text = "impl Square {\n    fn side() {\n        #[cfg(test)]\n        fn helper() {}\n    }\n}\n";
        assert_eq!(SourceText::production_lines(text), 4);
    }

    #[test]
    fn a_test_item_inside_a_default_trait_method_does_not_count() {
        let text = "trait Shape {\n    fn area() {\n        #[cfg(test)]\n        fn helper() {}\n    }\n}\n";
        assert_eq!(SourceText::production_lines(text), 4);
    }

    #[test]
    fn a_test_default_method_of_a_trait_does_not_count() {
        let text = "trait Shape {\n    #[cfg(test)]\n    fn sample() {}\n    fn area(&self);\n}\n";
        assert_eq!(SourceText::production_lines(text), 3);
    }

    #[test]
    fn an_inline_module_with_an_inner_test_condition_does_not_count() {
        let text = "mod tests {\n    #![cfg(test)]\n    fn helper() {}\n}\nfn area() {}\n";
        assert_eq!(SourceText::production_lines(text), 1);
    }

    #[test]
    fn an_item_under_all_conditions_with_test_does_not_count() {
        let text = "#[cfg(all(test, unix))]\nmod tests {\n    fn helper() {}\n}\nfn area() {}\n";
        assert_eq!(SourceText::production_lines(text), 1);
    }

    #[test]
    fn other_conditions_count() {
        let text = "#[cfg(unix)]\nfn on_unix() {}\n#[cfg(not(test))]\nfn outside_tests() {}\n#[allow(test)]\nfn unused() {}\n";
        assert_eq!(SourceText::production_lines(text), 6);
    }

    #[test]
    fn a_file_compiled_only_for_tests_counts_nothing() {
        let text = "#![cfg(test)]\n\nfn helper() {}\n";
        assert_eq!(SourceText::production_lines(text), 0);
    }

    #[test]
    fn a_test_module_that_names_a_production_file_leaves_its_count() {
        let census = SourceText::census(&[
            (
                "src/types/mod.rs",
                "mod checker;\n#[cfg(test)]\n#[path = \"checker.rs\"]\nmod checker_for_tests;\n",
            ),
            ("src/types/checker.rs", "fn check() {}\nfn infer() {}\n"),
        ]);
        assert_eq!(census["src/types/checker.rs"], 2);
    }

    #[test]
    fn a_production_file_behind_a_cfg_pair_keeps_its_count() {
        for production in [
            "#[cfg(not(test))]\nmod checker;",
            "#[cfg(not(test))]\n#[path = \"../types/checker.rs\"]\nmod checker;",
        ] {
            let parent = format!("#[cfg(test)]\nmod checker;\n{production}\n");
            let census = SourceText::census(&[
                ("src/types/mod.rs", &parent),
                ("src/types/checker.rs", "fn check() {}\nfn infer() {}\n"),
            ]);
            assert_eq!(census["src/types/checker.rs"], 2, "{production}");
        }
    }

    #[test]
    fn a_file_declared_as_a_test_module_counts_nothing() {
        let census = SourceText::census(&[
            (
                "src/types/mod.rs",
                "#[cfg(test)]\nmod typed_source;\nmod kept;\n",
            ),
            (
                "src/types/typed_source.rs",
                "fn helper() {}\nfn other() {}\n",
            ),
            ("src/types/kept.rs", "fn area() {}\n"),
        ]);
        assert_eq!(census["src/types/mod.rs"], 1);
        assert_eq!(census["src/types/typed_source.rs"], 0);
        assert_eq!(census["src/types/kept.rs"], 1);
    }
}
