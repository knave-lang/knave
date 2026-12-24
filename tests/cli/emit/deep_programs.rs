use crate::support::deep_program::DeepProgram;

#[test]
fn deep_blocks_emit_on_a_short_stack() {
    DeepProgram::passes_on_a_short_stack("deep_blocks_emit", &DeepProgram::blocks(), "emit");
}

#[test]
fn deep_calls_emit_on_a_short_stack() {
    DeepProgram::passes_on_a_short_stack("deep_calls_emit", &DeepProgram::calls(), "emit");
}

#[test]
fn deep_matches_emit_on_a_short_stack() {
    DeepProgram::passes_on_a_short_stack("deep_matches_emit", &DeepProgram::matches(), "emit");
}

#[test]
fn a_deep_recur_body_emits_on_a_short_stack() {
    DeepProgram::passes_on_a_short_stack("deep_recur_emit", &DeepProgram::recur_body(), "emit");
}
