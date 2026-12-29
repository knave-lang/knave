use std::fmt;
use std::process::Output;

pub struct TestTimings {
    build: Option<String>,
    binaries: Vec<BinaryTiming>,
}

struct BinaryTiming {
    binary: String,
    duration: String,
}

impl TestTimings {
    const BUILD_LINE: &'static str = "Finished ";
    const BUILD_DURATION: &'static str = " in ";
    const BINARY_LINE: &'static str = "Running ";
    const RESULT_LINE: &'static str = "test result: ";
    const RESULT_DURATION: &'static str = "finished in ";

    pub fn read(output: &Output) -> Self {
        Self::parse(
            &String::from_utf8_lossy(&output.stdout),
            &String::from_utf8_lossy(&output.stderr),
        )
    }

    fn parse(stdout: &str, stderr: &str) -> Self {
        let binaries = Self::binaries(stderr)
            .zip(Self::durations(stdout))
            .map(|(binary, duration)| BinaryTiming {
                binary: binary.to_string(),
                duration: duration.to_string(),
            })
            .collect();
        Self {
            build: Self::build_duration(stderr).map(str::to_string),
            binaries,
        }
    }

    fn build_duration(stderr: &str) -> Option<&str> {
        stderr
            .lines()
            .find_map(|line| line.trim_start().strip_prefix(Self::BUILD_LINE))
            .and_then(|line| line.rsplit_once(Self::BUILD_DURATION))
            .map(|(_, duration)| duration)
    }

    fn binaries(stderr: &str) -> impl Iterator<Item = &str> {
        stderr
            .lines()
            .filter_map(|line| line.trim_start().strip_prefix(Self::BINARY_LINE))
    }

    fn durations(stdout: &str) -> impl Iterator<Item = &str> {
        stdout
            .lines()
            .filter(|line| line.starts_with(Self::RESULT_LINE))
            .filter_map(|line| line.rsplit_once(Self::RESULT_DURATION))
            .map(|(_, duration)| duration)
    }
}

impl fmt::Display for TestTimings {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(build) = &self.build {
            writeln!(formatter, "built the tests in {build}")?;
        }
        for timing in &self.binaries {
            writeln!(formatter, "ran {} in {}", timing.binary, timing.duration)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::TestTimings;

    struct CargoTestOutput;

    impl CargoTestOutput {
        const STDOUT: &'static str = include_str!("../fixtures/test_timings/stdout.txt");
        const STDERR: &'static str = include_str!("../fixtures/test_timings/stderr.txt");

        fn summary() -> Vec<String> {
            TestTimings::parse(Self::STDOUT, Self::STDERR)
                .to_string()
                .lines()
                .map(str::to_string)
                .collect()
        }
    }

    #[test]
    fn names_the_build_time_and_each_binary_with_its_duration_in_run_order() {
        assert_eq!(
            CargoTestOutput::summary(),
            [
                "built the tests in 0.18s",
                "ran unittests src/lib.rs (target/debug/deps/knave-e7fd88d3a13ffd0a) in 20.83s",
                "ran tests/diagnostic_codes.rs (target/debug/deps/diagnostic_codes-c0e8cc07cc88b395) in 1.36s",
                "ran tests/prelude_names.rs (target/debug/deps/prelude_names-87d33d7d24606936) in 1.40s",
                "ran unittests src/lib.rs (target/debug/deps/knave_agree-5b3f4cbc3d354d2c) in 0.20s",
                "ran unittests src/lib.rs (target/debug/deps/knave_expand-40fc377c655691c7) in 9.88s",
            ]
        );
    }

    #[test]
    fn output_without_a_build_line_names_only_the_binaries() {
        let summary = TestTimings::parse(
            CargoTestOutput::STDOUT,
            "     Running tests/cli/main.rs (cli)",
        )
        .to_string();
        assert_eq!(summary, "ran tests/cli/main.rs (cli) in 20.83s\n");
    }
}
