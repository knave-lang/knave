mod add;
mod agent_skill;
mod announced_write;
mod broken_form;
mod build;
mod build_directory;
mod build_options;
mod build_route;
mod build_routes;
mod built_crate;
mod cargo_route;
mod check;
mod check_arguments;
mod check_flag;
mod checking;
mod checkout_bounds;
mod color_when;
mod command;
mod compiler_check;
mod counted_folder;
mod counter_report;
mod crate_build;
mod crate_name;
mod crate_section;
mod definition_buffer;
mod definition_rounds;
mod diagnostic_output;
mod direct_library;
mod distinct_output;
mod doc;
mod doc_arguments;
mod doc_folder;
mod doc_pages;
mod doc_write;
mod dropped_definitions;
mod dropped_documents;
mod edited_lines;
mod embedded_prelude;
mod emission;
mod emit;
mod emit_arguments;
mod enter_key;
mod entry_argument;
mod entry_span;
mod entry_tree;
mod error_location;
mod error_pages;
mod errors_only_output;
mod eval;
mod evaluation_inputs;
mod evaluation_output;
mod evaluation_request;
mod evaluation_round;
mod evaluation_rounds;
mod exit_status;
mod expand;
mod expanded_evaluation;
mod expanded_forms;
mod expanded_page;
mod expansion;
mod explanation_lookup;
mod explanation_page;
mod exported_task_names;
#[cfg(test)]
mod fake_crates;
#[cfg(test)]
mod fake_programs;
#[cfg(test)]
mod fake_stages;
mod fetched_checkout;
mod finished_program;
mod fmt;
mod folder_census;
mod folder_lint;
mod form_block;
mod forms_text;
mod front_end_stack;
mod git_setup;
mod github_checks;
mod held_files;
mod input_helper;
mod inspection_command;
mod interpret;
mod interpreted_output;
mod interruptible_formatting;
mod interruption;
mod json_replies;
mod lender_arguments;
mod lending_libraries;
mod lent_tasks;
mod leveled_diagnostics;
mod library_crate;
mod library_task;
mod library_task_run;
mod library_tasks;
mod library_walk;
mod line_ending;
mod lint;
mod lint_arguments;
mod lint_levels;
mod lint_report;
mod lint_setting;
mod linted_programs;
mod loaded_programs;
mod loan_report_command;
mod located_program;
mod located_project;
mod misread_patterns;
mod module_alone;
mod module_names;
mod module_of_sources;
mod module_text;
mod name_records;
mod new;
mod new_components;
mod new_file;
mod open_input;
mod own_tasks;
mod owned_file;
mod owned_line;
mod painted_program;
mod path_scope;
mod pending_writes;
mod probe_mode;
mod program_binary;
mod program_command;
mod program_file;
mod program_signal;
mod program_stream;
mod project_build;
mod project_command;
mod project_component;
mod project_crates;
mod project_file_edit;
mod project_inspection;
mod project_output;
mod project_program;
mod project_programs;
mod project_roles;
mod project_task;
mod prompt_diagnostics;
mod prompt_history;
mod prompt_lines;
mod prompt_module;
#[cfg(test)]
mod recorded_output;
mod reference_pages;
mod release_flag;
mod remove;
mod repl;
mod round_errors;
mod run;
mod rustc_route;
mod rustfmt_time_limit;
mod separated_batches;
mod set_aside_drop;
mod set_aside_notes;
mod set_aside_source;
mod shown_warnings;
mod skip_reason;
mod skipped_directory;
mod source_files;
mod source_paths;
mod source_report;
mod source_walk;
mod sources_survey;
mod stage_work;
mod standard_error;
mod standard_output;
mod streamed_program;
mod taken_module_paths;
mod task;
mod task_address;
mod task_build;
mod task_catalog;
mod task_invocation;
mod task_lookup_call;
mod task_name;
mod task_name_lookup;
mod task_runners;
mod task_target;
mod temporary_directory;
mod term_pages;
mod term_parser;
mod terminal;
mod terminal_settings;
mod test;
mod test_binary;
mod test_entries;
mod test_record;
mod test_report;
mod test_run;
mod test_runner_program;
mod text_report_command;
mod token_colors;
mod tree_bounds;
mod tree_file;
mod tree_kind;
mod tree_modules;
mod tree_walk;
mod trial_runs;
mod trial_stages;
mod types;
mod unreadable_file;
mod upgrade;
mod user_label_output;
mod value_marker;
mod versioned_text;
mod walk_start;
mod walked_files;
mod whole_characters;
mod working_directory;
mod written_printer;

pub use embedded_prelude::EmbeddedPrelude;
pub use front_end_stack::FrontEndStack;
pub use module_alone::ModuleAlone;
pub use reference_pages::ReferencePages;
pub use trial_stages::TrialStages;

use std::env;
use std::ffi::OsString;
use std::io;
use std::process::ExitCode;
use std::rc::Rc;

use anstream::AutoStream;
use clap::{CommandFactory, FromArgMatches, Parser};

use crate::counters::CountingAllocator;
use crate::language::Language;
use color_when::ColorWhen;
use command::Command;
use counter_report::CounterReport;
use diagnostic_output::RenderedDiagnostics;
use doc::DocCommand;
use terminal::Terminal;
use terminal_settings::TerminalSettings;

#[derive(Parser)]
#[command(
    name = Language::NAME,
    version,
    about = "Compile Lisp source files to Rust",
    after_help = "With no command, start the prompt as repl does."
)]
pub struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
    #[arg(long, global = true, hide = true)]
    counters: bool,
    #[arg(
        long,
        global = true,
        value_enum,
        value_name = "WHEN",
        default_value_t,
        help = "When to color the output"
    )]
    color: ColorWhen,
}

impl Cli {
    pub fn parse_arguments() -> Self {
        let arguments: Vec<OsString> = env::args_os().collect();
        let mut command = Self::command()
            .color(ColorWhen::written_in(&arguments).into())
            .mut_subcommand(DocCommand::NAME, |doc| {
                doc.override_usage(DocCommand::usage())
            });
        Self::parse_with(&mut command, arguments).unwrap_or_else(|error| error.exit())
    }

    fn parse_with(
        command: &mut clap::Command,
        arguments: Vec<OsString>,
    ) -> Result<Self, clap::Error> {
        let mut matches = command.try_get_matches_from_mut(arguments)?;
        Self::from_arg_matches_mut(&mut matches).map_err(|error| error.format(command))
    }

    pub fn run(self, allocator: Option<&CountingAllocator>) -> ExitCode {
        FrontEndStack::run(move || self.run_on_this_stack(allocator))
    }

    fn run_on_this_stack(self, allocator: Option<&CountingAllocator>) -> ExitCode {
        anstream::ColorChoice::from(self.color).write_global();
        let rendered = RenderedDiagnostics::new(AutoStream::choice(&io::stderr()));
        let mut terminal = Terminal::new(TerminalSettings::reporting_to(Rc::new(rendered)));
        let command = self.command.unwrap_or_else(Command::prompt);
        let status = command.execute(&mut terminal);
        if self.counters {
            let mut report = CounterReport::new(allocator);
            report.add_stage_work(terminal.work());
            report.print();
        }
        status.die_by_the_program_signal();
        status.into()
    }
}
