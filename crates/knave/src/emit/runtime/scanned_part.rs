use std::collections::BTreeSet;

use super::emitted_code::EmittedCode;
use super::runtime_part::RuntimePart;

pub(in crate::emit::runtime) struct ScannedPart {
    part: RuntimePart,
    markers: &'static [&'static str],
    companion: Option<RuntimePart>,
    bringers: &'static [RuntimePart],
    search: MarkerSearch,
}

impl ScannedPart {
    const STANDARD_STREAM_MARKERS: &'static [&'static str] = &[
        "print!(",
        "println!(",
        "std::io::stdout(",
        "eprint!(",
        "eprintln!(",
        "std::io::stderr(",
    ];
    pub const ALL: [ScannedPart; 5] = [
        ScannedPart {
            part: RuntimePart::FromLiteral,
            markers: &["::from_literal("],
            companion: None,
            bringers: &[],
            search: MarkerSearch::Anywhere,
        },
        ScannedPart {
            part: RuntimePart::FromFloatLiteral,
            markers: &["::from_float_literal("],
            companion: None,
            bringers: &[],
            search: MarkerSearch::Anywhere,
        },
        ScannedPart {
            part: RuntimePart::MapSequence,
            markers: &["std::collections::BTreeMap", "std::collections::HashMap"],
            companion: Some(RuntimePart::Sequence),
            bringers: &[],
            search: MarkerSearch::Anywhere,
        },
        ScannedPart {
            part: RuntimePart::Signal,
            markers: Self::STANDARD_STREAM_MARKERS,
            companion: None,
            bringers: &[],
            search: MarkerSearch::Unprefixed,
        },
        ScannedPart {
            part: RuntimePart::ShowDuration,
            markers: &["std::time::Duration", "std::time::Instant"],
            companion: Some(RuntimePart::Show),
            bringers: &[RuntimePart::DurationCount],
            search: MarkerSearch::Anywhere,
        },
    ];

    pub fn found_in(&self, code: &EmittedCode, needed: &BTreeSet<RuntimePart>) -> bool {
        self.companion_is_needed(needed) && (self.brought_by(needed) || self.has_marker_in(code))
    }

    fn companion_is_needed(&self, needed: &BTreeSet<RuntimePart>) -> bool {
        self.companion
            .is_none_or(|companion| needed.contains(&companion))
    }

    fn brought_by(&self, needed: &BTreeSet<RuntimePart>) -> bool {
        self.bringers.iter().any(|bringer| needed.contains(bringer))
    }

    fn has_marker_in(&self, code: &EmittedCode) -> bool {
        self.markers
            .iter()
            .any(|marker| self.search.finds(code, marker))
    }

    pub fn part(&self) -> RuntimePart {
        self.part
    }
}

enum MarkerSearch {
    Anywhere,
    Unprefixed,
}

impl MarkerSearch {
    fn finds(&self, code: &EmittedCode, marker: &str) -> bool {
        match self {
            MarkerSearch::Anywhere => code.contains(marker),
            MarkerSearch::Unprefixed => code.contains_unprefixed(marker),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ScannedPart;
    use crate::emit::runtime::emitted_code::EmittedCode;
    use crate::emit::runtime::runtime_part::RuntimePart;

    struct PartScan;

    impl PartScan {
        fn finds_signal(code: &str) -> bool {
            Self::finds(RuntimePart::Signal, code, &[])
        }

        fn finds_shown_duration(needed: &[RuntimePart]) -> bool {
            Self::finds(RuntimePart::ShowDuration, "", needed)
        }

        fn finds(part: RuntimePart, code: &str, needed: &[RuntimePart]) -> bool {
            ScannedPart::ALL
                .iter()
                .find(|scanned| scanned.part() == part)
                .expect("the part is scanned")
                .found_in(&EmittedCode::new(code), &needed.iter().copied().collect())
        }
    }

    #[test]
    fn a_stream_call_brings_the_signal_part() {
        assert!(PartScan::finds_signal("print!(\"a\")"));
    }

    #[test]
    fn a_stream_marker_inside_a_longer_name_brings_nothing() {
        assert!(!PartScan::finds_signal("sprint!(\"a\")"));
    }

    #[test]
    fn a_counted_duration_brings_the_shown_duration() {
        assert!(PartScan::finds_shown_duration(&[
            RuntimePart::Show,
            RuntimePart::DurationCount
        ]));
        assert!(!PartScan::finds_shown_duration(&[RuntimePart::Show]));
    }
}
