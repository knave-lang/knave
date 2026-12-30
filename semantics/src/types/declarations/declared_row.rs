use crate::types::mismatch_helps::MismatchHelpRow;
use crate::types::texts::TextViewRow;

pub(in crate::types) enum DeclaredRow {
    MismatchHelp(MismatchHelpRow),
    TextView(TextViewRow),
}
