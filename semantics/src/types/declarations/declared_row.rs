use super::mismatch_helps::MismatchHelpRow;
use crate::types::views::TextViewRow;

pub(in crate::types) enum DeclaredRow {
    MismatchHelp(MismatchHelpRow),
    TextView(TextViewRow),
}
