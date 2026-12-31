use std::collections::BTreeSet;

use clap::ValueEnum;

#[derive(Clone, Copy, ValueEnum)]
pub enum TestShard {
    Expand,
    Check,
    Emit,
    Run,
    Stages,
    Rest,
}

enum ShardTests {
    NamedStageTests(&'static [&'static str]),
    StageTestsLeft,
    TestsBesideStages,
}

impl TestShard {
    const STAGE_TESTS: &'static str = "stages";
    const TEST_TARGET: &'static str = "--test";
    const UNIT_TESTS: [&'static str; 2] = ["--lib", "--bins"];
    const TEST_ARGUMENTS: &'static str = "--";
    const EXACT_NAMES: &'static str = "--exact";
    const SKIP: &'static str = "--skip";

    pub fn name(self) -> String {
        let value = self.to_possible_value().expect("no shard is skipped");
        value.get_name().to_string()
    }

    pub fn report_file(self) -> String {
        format!("{}.info", self.name())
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
            ShardTests::TestsBesideStages => Self::targets_beside_stages(integration_tests),
        }
    }

    fn targets_beside_stages(integration_tests: &BTreeSet<String>) -> Vec<String> {
        let integration_tests_beside_stages = integration_tests
            .iter()
            .filter(|target| *target != Self::STAGE_TESTS)
            .flat_map(|target| Self::integration_test(target));
        Self::UNIT_TESTS
            .map(String::from)
            .into_iter()
            .chain(integration_tests_beside_stages)
            .collect()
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
            Self::Expand => {
                ShardTests::NamedStageTests(&["expand_fixtures", "saved_prelude_expand_fixtures"])
            }
            Self::Check => {
                ShardTests::NamedStageTests(&["check_fixtures", "saved_prelude_check_fixtures"])
            }
            Self::Emit => ShardTests::NamedStageTests(&[
                "emit_fixtures",
                "saved_prelude_emit_fixtures",
                "saved_prelude_corpus_fixtures",
            ]),
            Self::Run => ShardTests::NamedStageTests(&[
                "interpreted_run_fixtures",
                "run_fixtures",
                "saved_prelude_run_fixtures",
            ]),
            Self::Stages => ShardTests::StageTestsLeft,
            Self::Rest => ShardTests::TestsBesideStages,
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

        fn arguments(shard: TestShard) -> Vec<String> {
            shard.cargo_arguments(&BTreeSet::from(Self::INTEGRATION_TESTS.map(String::from)))
        }
    }

    #[test]
    fn a_named_shard_runs_its_stage_tests_by_exact_name() {
        assert_eq!(
            ShardFixture::arguments(TestShard::Run),
            [
                "--test",
                "stages",
                "--",
                "--exact",
                "interpreted_run_fixtures",
                "run_fixtures",
                "saved_prelude_run_fixtures"
            ]
        );
    }

    #[test]
    fn each_shard_of_one_stage_runs_its_fixture_test_with_its_saved_prelude_test() {
        for (shard, stage) in [
            (TestShard::Expand, "expand"),
            (TestShard::Check, "check"),
            (TestShard::Emit, "emit"),
            (TestShard::Run, "run"),
        ] {
            let arguments = ShardFixture::arguments(shard);
            for test in [
                format!("{stage}_fixtures"),
                format!("saved_prelude_{stage}_fixtures"),
            ] {
                assert!(arguments.contains(&test), "no {stage} shard runs {test}");
            }
        }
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
    fn the_rest_runs_every_unit_test_and_every_integration_test_target_but_the_stage_tests() {
        assert_eq!(
            ShardFixture::arguments(TestShard::Rest),
            [
                "--lib",
                "--bins",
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
        assert_eq!(TestShard::Check.report_file(), "check.info");
    }
}
