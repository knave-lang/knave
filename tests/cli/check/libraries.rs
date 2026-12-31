use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn a_program_cannot_use_a_library_its_project_does_not_list() {
    let check = Sandbox::check_fixture("libraries/unlisted");
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_library_named_as_the_entry_module_leaves_the_entry_in_the_program() {
    Sandbox::check_fixture("libraries/main-library").assert_silent_success();
}

#[test]
fn a_library_at_two_sources_stops_the_command() {
    let check = Sandbox::check_fixture("libraries/two-sources");
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_library_that_hides_a_local_module_warns_once() {
    let check = Sandbox::check_fixture("libraries/hidden-file");
    assert_snapshot!(check.assert_exit_code(0).stderr());
}

#[test]
fn a_library_macro_cannot_import_the_prelude_only_require_module() {
    let check = Sandbox::check_fixture("libraries/loader-app");
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_library_that_hides_a_local_directory_warns() {
    let check = Sandbox::check_fixture("libraries/hidden-directory");
    assert_snapshot!(check.assert_exit_code(0).stderr());
}

#[test]
fn a_library_type_that_hides_a_kernel_type_warns_only_at_the_app_import() {
    let check = Sandbox::check_fixture("libraries/money-app");
    assert_snapshot!(check.assert_exit_code(0).stderr());
}

#[test]
fn a_program_macro_around_a_library_macro_warns_only_at_its_own_binder() {
    let check = Sandbox::check_fixture("libraries/money-wrap-app");
    assert_snapshot!(check.assert_exit_code(0).stderr());
}

#[test]
fn a_macro_that_a_library_macro_generates_leaves_its_binder_silent() {
    Sandbox::check_fixture("libraries/money-generate-app").assert_silent_success();
}

#[test]
fn a_binder_the_app_passes_to_a_library_generator_names_no_macro() {
    let check = Sandbox::check_fixture("libraries/money-generate-with-app");
    assert_snapshot!(check.assert_exit_code(0).stderr());
}

#[test]
fn a_program_macro_that_a_library_macro_calls_warns_at_its_own_binder() {
    let check = Sandbox::check_fixture("libraries/money-apply-app");
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_library_checked_alone_warns_at_its_types_that_hide_kernel_types() {
    let check = Sandbox::compiler_in_fixture("libraries/money", &["check", "src/lib.knv"]);
    assert_snapshot!(check.assert_exit_code(0).stderr());
}

#[test]
fn a_library_without_a_project_file_names_the_entry() {
    let check = Sandbox::check_fixture("libraries/missing-project");
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_library_without_its_root_module_loads_while_no_use_reaches_it() {
    Sandbox::check_fixture("libraries/missing-lib").assert_exit_code(0);
}

#[test]
fn a_library_without_its_root_module_still_lends_its_other_modules() {
    Sandbox::check_fixture("libraries/rootless-app").assert_exit_code(0);
}

#[test]
fn a_missing_module_of_a_rootless_library_is_not_its_root_module() {
    let check = Sandbox::check_fixture("libraries/rootless-missing-module");
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_use_of_a_missing_root_module_names_the_file() {
    let check = Sandbox::check_fixture("libraries/missing-lib-used");
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_library_module_never_falls_back_to_a_local_file() {
    let check = Sandbox::check_fixture("libraries/hidden-directory-module");
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_local_module_that_shares_a_library_path_is_an_error() {
    let check = Sandbox::check_fixture("libraries/local-keymap");
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_value_that_a_library_function_lends_is_cloned_at_the_call() {
    let check = Sandbox::check_fixture("libraries/lend-app");
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_value_that_a_project_function_passes_to_a_library_lender_is_cloned_at_the_call() {
    let check = Sandbox::check_fixture("libraries/lend-through-app");
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_value_that_an_imported_project_function_lends_is_borrowed_in_its_module() {
    let check = Sandbox::check_fixture("libraries/lend-import-app");
    assert_snapshot!(check.assert_exit_code(1).stderr());
}
