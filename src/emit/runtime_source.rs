pub struct RuntimeSource;

impl RuntimeSource {
    pub const SIGNED: &'static str = include_str!("../../prelude/runtime/signed.rs");
    pub const FLOAT: &'static str = include_str!("../../prelude/runtime/float.rs");
    pub const INTEGER: &'static str = include_str!("../../prelude/runtime/integer.rs");
    pub const SEQUENCE: &'static str = include_str!("../../prelude/runtime/sequence.rs");
    pub const CONTAINS: &'static str = include_str!("../../prelude/runtime/contains.rs");
    pub const JOIN: &'static str = include_str!("../../prelude/runtime/join.rs");
    pub const STARTS_WITH: &'static str = include_str!("../../prelude/runtime/starts_with.rs");
    pub const MAP_SEQUENCE: &'static str = include_str!("../../prelude/runtime/map_sequence.rs");
    pub const IO: &'static str = include_str!("../../prelude/runtime/io.rs");
    pub const EXIT: &'static str = include_str!("../../prelude/runtime/exit.rs");
    pub const SECONDS: &'static str = include_str!("../../prelude/runtime/seconds.rs");
    pub const MILLIS: &'static str = include_str!("../../prelude/runtime/millis.rs");
    pub const MICROS: &'static str = include_str!("../../prelude/runtime/micros.rs");
    pub const NANOS: &'static str = include_str!("../../prelude/runtime/nanos.rs");
    pub const DURATION_COUNT: &'static str =
        include_str!("../../prelude/runtime/duration_count.rs");
    pub const SOURCE: &'static str = include_str!("../../prelude/runtime/source.rs");
    pub const SEPARATOR: &'static str = include_str!("../../prelude/runtime/separator.rs");
    pub const LINES: &'static str = include_str!("../../prelude/runtime/lines.rs");
    pub const SIGNAL: &'static str = include_str!("../../prelude/runtime/signal.rs");
    pub const SHOW_DURATION: &'static str = include_str!("../../prelude/runtime/show_duration.rs");
    pub const SHOW: &'static str = include_str!("../../prelude/runtime/show.rs");
    pub const UNWRAP_OK: &'static str = include_str!("../../prelude/runtime/unwrap_ok.rs");
    pub const UNWRAP_ERR: &'static str = include_str!("../../prelude/runtime/unwrap_err.rs");
    pub const EXPECT_OK: &'static str = include_str!("../../prelude/runtime/expect_ok.rs");
    pub const FAILED_RECORD: &'static str = include_str!("../../prelude/runtime/failed_record.rs");
    pub const CHECK_FAILURE: &'static str = include_str!("../../prelude/runtime/check_failure.rs");
    pub const CHECK_TRUE: &'static str = include_str!("../../prelude/runtime/check_true.rs");
    pub const CHECK_EQUAL: &'static str = include_str!("../../prelude/runtime/check_equal.rs");
    pub const CHECK_TRUE_WITH: &'static str =
        include_str!("../../prelude/runtime/check_true_with.rs");
    pub const CHECK_EQUAL_WITH: &'static str =
        include_str!("../../prelude/runtime/check_equal_with.rs");
    pub const NOTE_UNTESTED: &'static str = include_str!("../../prelude/runtime/note_untested.rs");
    pub const RUN_MARKER: &'static str = include_str!("../../prelude/runtime/run_marker.rs");
    pub const TEST_RUN: &'static str = include_str!("../../prelude/runtime/test_run.rs");
    pub const PANIC_MESSAGE: &'static str = include_str!("../../prelude/runtime/panic_message.rs");
    pub const PANIC_HOOK: &'static str = include_str!("../../prelude/runtime/panic_hook.rs");
    pub const PANIC_SPAN_ENCODING: &'static str =
        include_str!("../../prelude/runtime/panic_span_encoding.rs");
    pub const PANIC_REPORT: &'static str = include_str!("../../prelude/runtime/panic_report.rs");
    pub const RUN_TEST: &'static str = include_str!("../../prelude/runtime/run_test.rs");
    pub const MAX: &'static str = include_str!("../../prelude/runtime/max.rs");
    pub const MIN: &'static str = include_str!("../../prelude/runtime/min.rs");
    pub const IS_EVEN: &'static str = include_str!("../../prelude/runtime/is_even.rs");
    pub const INDEX: &'static str = include_str!("../../prelude/runtime/index.rs");
    pub const CONVERT: &'static str = include_str!("../../prelude/runtime/convert.rs");
    pub const LENGTH: &'static str = include_str!("../../prelude/runtime/length.rs");
    pub const COUNT: &'static str = include_str!("../../prelude/runtime/count.rs");
}
