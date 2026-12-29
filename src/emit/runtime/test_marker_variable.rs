use crate::language::Language;

pub struct TestMarkerVariable;

impl TestMarkerVariable {
    pub fn name() -> String {
        format!("{}_TEST_MARKER", Language::NAME.to_ascii_uppercase())
    }

    pub(super) fn declaration() -> String {
        format!("const TEST_MARKER_VARIABLE: &str = {:?};", Self::name())
    }
}
