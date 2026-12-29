#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RuntimePart {
    HookPanicMessage,
    Number,
    FromLiteral,
    FromFloatLiteral,
    Signed,
    Float,
    Integer,
    Sequence,
    Contains,
    Join,
    StartsWith,
    MapSequence,
    Io,
    Exit,
    Seconds,
    Millis,
    Micros,
    Nanos,
    DurationCount,
    Source,
    Separator,
    Lines,
    Signal,
    Show,
    ShowDuration,
    UnwrapOk,
    UnwrapErr,
    ExpectOk,
    FailedRecord,
    CheckFailure,
    CheckTrue,
    CheckEqual,
    CheckTrueWith,
    CheckEqualWith,
    NoteUntested,
    RunMarker,
    TestRun,
    PanicMessage,
    PanicReport,
    RunTest,
    Max,
    Min,
    IsEven,
    Index,
    Convert,
    Length,
    Count,
}

impl RuntimePart {
    const REQUIRED: [(RuntimePart, &'static [RuntimePart]); 24] = [
        (RuntimePart::FromLiteral, &[RuntimePart::Number]),
        (RuntimePart::FromFloatLiteral, &[RuntimePart::Number]),
        (RuntimePart::Signed, &[RuntimePart::Number]),
        (RuntimePart::Integer, &[RuntimePart::Number]),
        (
            RuntimePart::IsEven,
            &[RuntimePart::Integer, RuntimePart::FromLiteral],
        ),
        (RuntimePart::Convert, &[RuntimePart::Integer]),
        (RuntimePart::Float, &[RuntimePart::Signed]),
        (RuntimePart::MapSequence, &[RuntimePart::Sequence]),
        (RuntimePart::Lines, &[RuntimePart::Io]),
        (RuntimePart::Seconds, &[RuntimePart::DurationCount]),
        (RuntimePart::Millis, &[RuntimePart::DurationCount]),
        (RuntimePart::Micros, &[RuntimePart::DurationCount]),
        (RuntimePart::Nanos, &[RuntimePart::DurationCount]),
        (RuntimePart::UnwrapOk, &[RuntimePart::Show]),
        (RuntimePart::UnwrapErr, &[RuntimePart::Show]),
        (RuntimePart::ExpectOk, &[RuntimePart::Show]),
        (
            RuntimePart::CheckFailure,
            &[RuntimePart::FailedRecord, RuntimePart::Show],
        ),
        (RuntimePart::CheckTrue, &[RuntimePart::CheckFailure]),
        (RuntimePart::CheckEqual, &[RuntimePart::CheckFailure]),
        (RuntimePart::CheckTrueWith, &[RuntimePart::CheckFailure]),
        (RuntimePart::CheckEqualWith, &[RuntimePart::CheckFailure]),
        (
            RuntimePart::NoteUntested,
            &[RuntimePart::Show, RuntimePart::Signal],
        ),
        (RuntimePart::TestRun, &[RuntimePart::Signal]),
        (
            RuntimePart::RunTest,
            &[
                RuntimePart::TestRun,
                RuntimePart::FailedRecord,
                RuntimePart::Show,
            ],
        ),
    ];

    pub fn required(self) -> &'static [RuntimePart] {
        Self::REQUIRED
            .iter()
            .find(|(part, _)| *part == self)
            .map_or(&[], |(_, required)| *required)
    }
}
