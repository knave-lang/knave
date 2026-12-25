use crate::support::programs::PRELUDE_MODULE_BEFORE_PRELUDE;
use crate::support::projects::PROJECT;
use crate::support::sandbox::Sandbox;

#[test]
fn each_stage_command_takes_a_user_prelude_entry_that_imports_a_prelude_module_first() {
    let sandbox = Sandbox::admitted("user_prelude_entry_import_order")
        .with_project(PROJECT)
        .with_file("src/prelude/hints.knv", PRELUDE_MODULE_BEFORE_PRELUDE);
    for command in ["check", "emit", "expand", "types"] {
        let outcome = sandbox.compiler(&[command, "src/prelude/hints.knv"]);
        outcome.assert_exit_code(0);
        assert_eq!(outcome.stderr(), "", "{command}");
    }
}
