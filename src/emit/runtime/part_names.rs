use super::runtime_function::RuntimeFunction;
use super::runtime_source::RuntimeSource;
use crate::emit::runtime_part::RuntimePart;

pub struct PartNames;

impl PartNames {
    const NAMES: [(&'static str, RuntimePart); 38] = [
        ("Number", RuntimePart::Number),
        ("Signed", RuntimePart::Signed),
        ("Float", RuntimePart::Float),
        ("Integer", RuntimePart::Integer),
        ("Sequence", RuntimePart::Sequence),
        ("Contains", RuntimePart::Contains),
        ("Join", RuntimePart::Join),
        ("StartsWith", RuntimePart::StartsWith),
        (
            RuntimeFunction::first_public_function_in(RuntimeSource::IO),
            RuntimePart::Io,
        ),
        ("exit", RuntimePart::Exit),
        ("seconds", RuntimePart::Seconds),
        ("millis", RuntimePart::Millis),
        ("micros", RuntimePart::Micros),
        ("nanos", RuntimePart::Nanos),
        ("Source", RuntimePart::Source),
        ("Separator", RuntimePart::Separator),
        ("lines", RuntimePart::Lines),
        ("Show", RuntimePart::Show),
        ("Shown", RuntimePart::Show),
        ("unwrap_ok", RuntimePart::UnwrapOk),
        ("unwrap_err", RuntimePart::UnwrapErr),
        ("expect_ok", RuntimePart::ExpectOk),
        ("check_true", RuntimePart::CheckTrue),
        ("check_equal", RuntimePart::CheckEqual),
        ("check_true_with", RuntimePart::CheckTrueWith),
        ("check_equal_with", RuntimePart::CheckEqualWith),
        ("note_untested", RuntimePart::NoteUntested),
        ("run_marker", RuntimePart::RunMarker),
        ("start_run", RuntimePart::TestRun),
        ("PanicReport", RuntimePart::PanicReport),
        ("run_test", RuntimePart::RunTest),
        ("max", RuntimePart::Max),
        ("min", RuntimePart::Min),
        ("is_even", RuntimePart::IsEven),
        ("index", RuntimePart::Index),
        ("convert", RuntimePart::Convert),
        ("length", RuntimePart::Length),
        ("count", RuntimePart::Count),
    ];

    pub fn part_of(name: &str) -> Option<RuntimePart> {
        Self::NAMES
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, part)| *part)
    }
}
