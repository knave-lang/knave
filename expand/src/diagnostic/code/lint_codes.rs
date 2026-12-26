use std::borrow::Cow;

use super::DiagnosticCode;
use crate::diagnostic::code_table::diagnostic_codes;

diagnostic_codes! {
    LINT_CODES:
    UNUSED_BINDING = "L0801",
    UNMATCHED_LINK = "L0802",
    UNREACHABLE_ARM = "L0803",
    MISSING_BANG = "L0804",
    RULE_SKIPPED = "L0805",
    UNUSED_PARAMETER = "L0806",
    UNREACHABLE_DEFINITION = "L0807",
    UNUSED_IMPORT = "L0808",
    NEEDLESS_TYPE = "L0809",
    TEST_OUTSIDE_TESTS = "L0810",
    NEEDLESS_DERIVE = "L0811",
    EXPORTED_FOR_TESTS = "L0812",
    NESTING_DEPTH = "L0813",
    FUNCTION_ARGUMENTS = "L0814",
    MODULE_LINES = "L0815",
    FUNCTION_LINES = "L0816",
    FOLDER_MODULES = "L0817",
}
