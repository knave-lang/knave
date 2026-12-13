use crate::types::mismatch_helps::MismatchHelpRow;
use crate::types::text_views::TextViewRow;

pub(in crate::types) enum DeclaredRow {
    MismatchHelp(MismatchHelpRow),
    TextView(TextViewRow),
}
