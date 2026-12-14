use std::collections::BTreeSet;

use clap::ValueEnum;

#[derive(Clone, Copy, ValueEnum)]
pub enum TestShard {
    SavedPreludeExpand,
    SavedPreludeCheck,
    SavedPreludeEmit,
    SavedPreludeRun,
    CheckAndEmit,
    Run,
    Explanations,
    Stages,
    UnitTests,
    Rest,
}

enum ShardTests {
    NamedStageTests(&'static [&'static str]),
    StageTestsLeft,
    UnitTests,
    IntegrationTestsBesideStages,
}

impl TestShard {
    const STAGE_TESTS: &'static str = "stages";
    const TEST_TARGET: &'static str = "--test";
    const UNIT_TESTS: [&'static str; 2] = ["--lib", "--bins"];
    const TEST_ARGUMENTS: &'static str = "--";
    const EXACT_NAMES: &'static str = "--exact";
    const SKIP: &'static str = "--skip";

    pub fn report_file(self) -> String {
        let value = self.to_possible_value().expect("no shard is skipped");
        format!("{}.info", value.get_name())
    }

    pub fn cargo_arguments(self, integration_tests: &BTreeSet<String>) -> Vec<String> {
        let mut arguments = self.targets(integration_tests);
        arguments.extend([Self::TEST_ARGUMENTS, Self::EXACT_NAMES].map(String::from));
        arguments.extend(self.test_selection().into_iter().map(String::from));
        arguments
    }

    fn targets(self, integration_tests: &BTreeSet<String>) -> Vec<String> {
        match self.tests() {
            ShardTests::NamedStageTests(_) | ShardTests::StageTestsLeft => {
                Self::integration_test(Self::STAGE_TESTS)
            }
            ShardTests::UnitTests => Self::UNIT_TESTS.map(String::from).to_vec(),
            ShardTests::IntegrationTestsBesideStages => integration_tests
                .iter()
                .filter(|target| *target != Self::STAGE_TESTS)
                .flat_map(|target| Self::integration_test(target))
                .collect(),
        }
    }

    fn integration_test(target: &str) -> Vec<String> {
        vec![Self::TEST_TARGET.to_string(), target.to_string()]
    }

    fn test_selection(self) -> Vec<&'static str> {
        match self.tests() {
            ShardTests::StageTestsLeft => Self::skip_every_named_test(),
            _ => self.named_tests().to_vec(),
        }
    }

    fn skip_every_named_test() -> Vec<&'static str> {
        Self::value_variants()
            .iter()
            .flat_map(|shard| shard.named_tests())
            .flat_map(|test| [Self::SKIP, test])
            .collect()
    }

    fn named_tests(self) -> &'static [&'static str] {
        match self.tests() {
            ShardTests::NamedStageTests(names) => names,
            _ => &[],
        }
    }

    fn tests(self) -> ShardTests {
        match self {
            Self::SavedPreludeExpand => {
                ShardTests::NamedStageTests(&["saved_prelude_expand_fixtures", "expand_fixtures"])
            }
            Self::SavedPreludeCheck => {
                ShardTests::NamedStageTests(&["saved_prelude_check_fixtures"])
            }
            Self::SavedPreludeEmit => ShardTests::NamedStageTests(&[
                "saved_prelude_emit_fixtures",
                "saved_prelude_corpus_fixtures",
            ]),
            Self::SavedPreludeRun => ShardTests::NamedStageTests(&["saved_prelude_run_fixtures"]),
            Self::CheckAndEmit => ShardTests::NamedStageTests(&["check_fixtures", "emit_fixtures"]),
            Self::Run => ShardTests::NamedStageTests(&["run_fixtures"]),
            Self::Explanations => ShardTests::NamedStageTests(&[
                "each_explanation_erroneous_example_reports_its_code_first",
                "each_explanation_fix_builds_and_runs",
                "each_explanation_holds_one_example_heading",
                "each_explanation_that_describes_holds_no_runnable_example",
                "each_explanation_example_is_laid_out",
                "each_explanation_leaves_the_diagnostic_wording_to_its_problems_type",
            ]),
            Self::Stages => ShardTests::StageTestsLeft,
            Self::UnitTests => ShardTests::UnitTests,
            Self::Rest => ShardTests::IntegrationTestsBesideStages,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use clap::ValueEnum;

    use super::TestShard;

    struct ShardFixture;

    impl ShardFixture {
        const INTEGRATION_TESTS: [&'static str; 3] = ["cli", "diagnostic_codes", "stages"];
        const STAGE_TESTS_SOURCE: &'static str = include_str!("../../tests/stages.rs");
        const TEST_FUNCTION: &'static str = "fn ";
        const EXPLANATION_PREFIX: &'static str = "each_explanation_";

        fn explanation_tests_in_stages() -> BTreeSet<&'static str> {
            Self::STAGE_TESTS_SOURCE
                .lines()
                .filter_map(|line| line.strip_prefix(Self::TEST_FUNCTION))
                .filter(|signature| signature.starts_with(Self::EXPLANATION_PREFIX))
                .filter_map(|signature| signature.split_once('(').map(|(name, _)| name))
                .collect()
        }

        fn arguments(shard: TestShard) -> Vec<String> {
            let integration_tests = BTreeSet::from(Self::INTEGRATION_TESTS.map(String::from));
            shard.cargo_arguments(&integration_tests)
        }
    }

    #[test]
    fn a_named_shard_runs_its_stage_tests_by_exact_name() {
        assert_eq!(
            ShardFixture::arguments(TestShard::Run),
            ["--test", "stages", "--", "--exact", "run_fixtures"]
        );
    }

    #[test]
    fn the_explanations_shard_names_each_explanation_test_of_the_stage_tests() {
        let named = BTreeSet::from_iter(TestShard::Explanations.named_tests().iter().copied());
        assert_eq!(named, ShardFixture::explanation_tests_in_stages());
    }

    #[test]
    fn the_stages_shard_skips_every_test_a_named_shard_runs() {
        let arguments = ShardFixture::arguments(TestShard::Stages);
        for test in TestShard::value_variants()
            .iter()
            .flat_map(|shard| shard.named_tests())
        {
            let skipped = arguments.windows(2).any(|pair| pair == ["--skip", *test]);
            assert!(skipped, "the stages shard also runs {test}");
        }
    }

    #[test]
    fn the_stages_shard_runs_only_the_stage_tests_and_skips_exact_names() {
        assert_eq!(
            ShardFixture::arguments(TestShard::Stages)[..4],
            ["--test", "stages", "--", "--exact"]
        );
    }

    #[test]
    fn the_unit_tests_run_every_library_and_binary() {
        assert_eq!(
            ShardFixture::arguments(TestShard::UnitTests),
            ["--lib", "--bins", "--", "--exact"]
        );
    }

    #[test]
    fn the_rest_runs_every_integration_test_target_but_the_stage_tests() {
        assert_eq!(
            ShardFixture::arguments(TestShard::Rest),
            [
                "--test",
                "cli",
                "--test",
                "diagnostic_codes",
                "--",
                "--exact"
            ]
        );
    }

    #[test]
    fn each_shard_writes_its_own_report() {
        assert_eq!(
            TestShard::SavedPreludeCheck.report_file(),
            "saved-prelude-check.info"
        );
    }
}
