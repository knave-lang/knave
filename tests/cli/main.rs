mod add;
mod build;
mod check;
#[path = "../support/child_input.rs"]
mod child_input;
mod created_project_files;
#[cfg(target_os = "linux")]
mod deep_program;
mod doc;
mod emit;
#[allow(dead_code)]
#[path = "../ending_process/mod.rs"]
mod ending_process;
mod eval;
mod every_command;
mod exact_name;
mod expand;
mod expected_diagnostics;
mod exporting_project;
mod fake_tools;
mod fmt;
mod git_libraries;
#[path = "../heavy_run/mod.rs"]
mod heavy_run;
mod heavy_run_guard;
mod keys;
mod lending_libraries;
mod library_project;
mod lint;
mod lints_fixture;
mod new;
mod outcome;
mod panicking_program;
mod placed_tests_fixture;
mod programs;
mod projects;
mod remove;
mod repl;
mod run;
mod sandbox;
mod shelf_library;
mod snapshots;
mod task;
mod terminal_screen;
mod test;
mod types;
mod upgrade;
mod value_colors;
mod versions;
mod whole_project;
mod written_lib;
