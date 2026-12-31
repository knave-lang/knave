mod failure;
mod github;
mod job_outputs;
#[cfg(test)]
mod recorded_github;
mod repeated_checks;

use std::process::ExitCode;

use clap::{Parser, Subcommand};

use repeated_checks::RepeatedChecksTask;

#[derive(Parser)]
#[command(about = "The decisions of this repository's GitHub workflows")]
struct Workflow {
    #[command(subcommand)]
    task: Task,
}

#[derive(Subcommand)]
enum Task {
    #[command(about = "Tell whether a passing pull request run tested the pushed commit's tree")]
    RepeatedChecks(RepeatedChecksTask),
}

fn main() -> ExitCode {
    let Task::RepeatedChecks(task) = Workflow::parse().task;
    task.run().unwrap_or_else(|failure| failure.report())
}
