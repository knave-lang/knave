use crate::emit::runtime_part::RuntimePart;

pub struct RuntimeSource;

impl RuntimeSource {
    const SIGNED: &'static str = include_str!("../../../prelude/runtime/signed.rs");
    const FLOAT: &'static str = include_str!("../../../prelude/runtime/float.rs");
    const INTEGER: &'static str = include_str!("../../../prelude/runtime/integer.rs");
    const SEQUENCE: &'static str = include_str!("../../../prelude/runtime/sequence.rs");
    const CONTAINS: &'static str = include_str!("../../../prelude/runtime/contains.rs");
    const JOIN: &'static str = include_str!("../../../prelude/runtime/join.rs");
    const STARTS_WITH: &'static str = include_str!("../../../prelude/runtime/starts_with.rs");
    const MAP_SEQUENCE: &'static str = include_str!("../../../prelude/runtime/map_sequence.rs");
    pub const IO: &'static str = include_str!("../../../prelude/runtime/io.rs");
    const EXIT: &'static str = include_str!("../../../prelude/runtime/exit.rs");
    const SECONDS: &'static str = include_str!("../../../prelude/runtime/seconds.rs");
    const MILLIS: &'static str = include_str!("../../../prelude/runtime/millis.rs");
    const MICROS: &'static str = include_str!("../../../prelude/runtime/micros.rs");
    const NANOS: &'static str = include_str!("../../../prelude/runtime/nanos.rs");
    const DURATION_COUNT: &'static str = include_str!("../../../prelude/runtime/duration_count.rs");
    const SOURCE: &'static str = include_str!("../../../prelude/runtime/source.rs");
    const SEPARATOR: &'static str = include_str!("../../../prelude/runtime/separator.rs");
    const LINES: &'static str = include_str!("../../../prelude/runtime/lines.rs");
    pub const SIGNAL: &'static str = include_str!("../../../prelude/runtime/signal.rs");
    const SHOW_DURATION: &'static str = include_str!("../../../prelude/runtime/show_duration.rs");
    const SHOW: &'static str = include_str!("../../../prelude/runtime/show.rs");
    const UNWRAP_OK: &'static str = include_str!("../../../prelude/runtime/unwrap_ok.rs");
    const UNWRAP_ERR: &'static str = include_str!("../../../prelude/runtime/unwrap_err.rs");
    const EXPECT_OK: &'static str = include_str!("../../../prelude/runtime/expect_ok.rs");
    const FAILED_RECORD: &'static str = include_str!("../../../prelude/runtime/failed_record.rs");
    const CHECK_FAILURE: &'static str = include_str!("../../../prelude/runtime/check_failure.rs");
    const CHECK_TRUE: &'static str = include_str!("../../../prelude/runtime/check_true.rs");
    const CHECK_EQUAL: &'static str = include_str!("../../../prelude/runtime/check_equal.rs");
    const CHECK_TRUE_WITH: &'static str =
        include_str!("../../../prelude/runtime/check_true_with.rs");
    const CHECK_EQUAL_WITH: &'static str =
        include_str!("../../../prelude/runtime/check_equal_with.rs");
    const NOTE_UNTESTED: &'static str = include_str!("../../../prelude/runtime/note_untested.rs");
    const RUN_MARKER: &'static str = include_str!("../../../prelude/runtime/run_marker.rs");
    const TEST_RUN: &'static str = include_str!("../../../prelude/runtime/test_run.rs");
    pub const PANIC_MESSAGE: &'static str =
        include_str!("../../../prelude/runtime/panic_message.rs");
    pub const PANIC_HOOK: &'static str = include_str!("../../../prelude/runtime/panic_hook.rs");
    pub const PANIC_SPAN_ENCODING: &'static str =
        include_str!("../../../prelude/runtime/panic_span_encoding.rs");
    const PANIC_REPORT: &'static str = include_str!("../../../prelude/runtime/panic_report.rs");
    const RUN_TEST: &'static str = include_str!("../../../prelude/runtime/run_test.rs");
    const MAX: &'static str = include_str!("../../../prelude/runtime/max.rs");
    const MIN: &'static str = include_str!("../../../prelude/runtime/min.rs");
    const IS_EVEN: &'static str = include_str!("../../../prelude/runtime/is_even.rs");
    const INDEX: &'static str = include_str!("../../../prelude/runtime/index.rs");
    const CONVERT: &'static str = include_str!("../../../prelude/runtime/convert.rs");
    const LENGTH: &'static str = include_str!("../../../prelude/runtime/length.rs");
    const COUNT: &'static str = include_str!("../../../prelude/runtime/count.rs");
    const HOOK_PANIC_MESSAGE: &'static str = "use panic_hook::panic_message;";
    const PARTS: [(RuntimePart, &'static str); 44] = [
        (RuntimePart::HookPanicMessage, Self::HOOK_PANIC_MESSAGE),
        (RuntimePart::Signed, Self::SIGNED),
        (RuntimePart::Float, Self::FLOAT),
        (RuntimePart::Integer, Self::INTEGER),
        (RuntimePart::Sequence, Self::SEQUENCE),
        (RuntimePart::Contains, Self::CONTAINS),
        (RuntimePart::Join, Self::JOIN),
        (RuntimePart::StartsWith, Self::STARTS_WITH),
        (RuntimePart::MapSequence, Self::MAP_SEQUENCE),
        (RuntimePart::Io, Self::IO),
        (RuntimePart::Exit, Self::EXIT),
        (RuntimePart::Seconds, Self::SECONDS),
        (RuntimePart::Millis, Self::MILLIS),
        (RuntimePart::Micros, Self::MICROS),
        (RuntimePart::Nanos, Self::NANOS),
        (RuntimePart::DurationCount, Self::DURATION_COUNT),
        (RuntimePart::Source, Self::SOURCE),
        (RuntimePart::Separator, Self::SEPARATOR),
        (RuntimePart::Lines, Self::LINES),
        (RuntimePart::Signal, Self::SIGNAL),
        (RuntimePart::Show, Self::SHOW),
        (RuntimePart::ShowDuration, Self::SHOW_DURATION),
        (RuntimePart::UnwrapOk, Self::UNWRAP_OK),
        (RuntimePart::UnwrapErr, Self::UNWRAP_ERR),
        (RuntimePart::ExpectOk, Self::EXPECT_OK),
        (RuntimePart::FailedRecord, Self::FAILED_RECORD),
        (RuntimePart::CheckFailure, Self::CHECK_FAILURE),
        (RuntimePart::CheckTrue, Self::CHECK_TRUE),
        (RuntimePart::CheckEqual, Self::CHECK_EQUAL),
        (RuntimePart::CheckTrueWith, Self::CHECK_TRUE_WITH),
        (RuntimePart::CheckEqualWith, Self::CHECK_EQUAL_WITH),
        (RuntimePart::NoteUntested, Self::NOTE_UNTESTED),
        (RuntimePart::RunMarker, Self::RUN_MARKER),
        (RuntimePart::TestRun, Self::TEST_RUN),
        (RuntimePart::PanicMessage, Self::PANIC_MESSAGE),
        (RuntimePart::PanicReport, Self::PANIC_REPORT),
        (RuntimePart::RunTest, Self::RUN_TEST),
        (RuntimePart::Max, Self::MAX),
        (RuntimePart::Min, Self::MIN),
        (RuntimePart::IsEven, Self::IS_EVEN),
        (RuntimePart::Index, Self::INDEX),
        (RuntimePart::Convert, Self::CONVERT),
        (RuntimePart::Length, Self::LENGTH),
        (RuntimePart::Count, Self::COUNT),
    ];

    pub fn of(part: RuntimePart) -> Option<&'static str> {
        Self::PARTS
            .iter()
            .find(|(written, _)| *written == part)
            .map(|(_, source)| source.trim_end())
    }
}

#[cfg(test)]
mod tests {
    use super::RuntimeSource;
    use crate::emit::identifier::Identifier;

    struct PanickingFunctions;

    impl PanickingFunctions {
        const PANIC: &str = "panic!(";
        const TRACKED: &str = "#[track_caller]";

        fn untracked() -> Vec<&'static str> {
            let functions: Vec<(&str, &str)> = RuntimeSource::PARTS
                .iter()
                .flat_map(|(_, source)| Self::functions_of(source))
                .collect();
            let mut panicking: Vec<&str> = Vec::new();
            loop {
                let found: Vec<&str> = functions
                    .iter()
                    .filter(|(name, _)| !panicking.contains(name))
                    .filter(|(_, text)| Self::may_panic(text, &panicking))
                    .map(|(name, _)| *name)
                    .collect();
                if found.is_empty() {
                    break;
                }
                panicking.extend(found);
            }
            functions
                .iter()
                .filter(|(name, text)| panicking.contains(name) && !text.contains(Self::TRACKED))
                .map(|(name, _)| *name)
                .collect()
        }

        fn functions_of(
            source: &'static str,
        ) -> impl Iterator<Item = (&'static str, &'static str)> {
            source.split("\n}\n").filter_map(|text| {
                let (_, declared) = text.split_once("fn ")?;
                let name = &declared[..Identifier::leading_length(declared.as_bytes())];
                Some((name, text))
            })
        }

        fn may_panic(text: &str, panicking: &[&str]) -> bool {
            let calls = panicking.iter().any(|name| {
                [format!(" {name}("), format!(" {name}::<")]
                    .iter()
                    .any(|call| text.contains(call) && !text.contains(&format!("fn{call}")))
            });
            text.contains(Self::PANIC) || calls
        }
    }

    #[test]
    fn each_runtime_function_that_panics_names_its_caller() {
        assert_eq!(PanickingFunctions::untracked(), Vec::<&str>::new());
    }
}
