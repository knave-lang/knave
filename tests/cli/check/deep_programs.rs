use crate::support::deep_program::DeepProgram;

#[test]
fn deep_blocks_check_on_a_short_stack() {
    DeepProgram::passes_on_a_short_stack("deep_blocks_check", &DeepProgram::blocks(), "check");
}

#[test]
fn deep_calls_check_on_a_short_stack() {
    DeepProgram::passes_on_a_short_stack("deep_calls_check", &DeepProgram::calls(), "check");
}

#[test]
fn deep_matches_check_on_a_short_stack() {
    DeepProgram::passes_on_a_short_stack("deep_matches_check", &DeepProgram::matches(), "check");
}

#[test]
fn a_deep_recur_body_checks_on_a_short_stack() {
    DeepProgram::passes_on_a_short_stack("deep_recur_check", &DeepProgram::recur_body(), "check");
}
