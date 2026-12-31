use std::fmt;

use super::collection_toggles::CollectionToggles;
use super::gated_counters::GatedCounters;
use super::growth_policy::GrowthPolicy;
use super::measured_command::MeasuredCommand;
use super::measurement::Measurement;

pub struct MethodDescription;

impl fmt::Display for MethodDescription {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "Callgrind counts each corpus program under the compiler's `{emit}` command, which reads, expands, checks, \
             emits and formats the program but never runs `rustc`. \
             On each thread, callgrind collects only inside the thread's entry function, \
             `{thread_entry}`, and nothing inside Rust's allocator functions, `{rust_allocator}`. \
             The one exception is the allocator work that std's thread setup and teardown start \
             outside every entry function. It counts in `{other}` and is nearly the same in every \
             run.\n\n\
             A stage is the inclusive cost of the calls the command-line module makes into one \
             compiler module, and of the calls the standard library makes for it into a stage's \
             entry function. The cost of a stage that runs inside another stage counts once, in the \
             outer stage. `{other}` holds the rest: argument parsing, \
             reading the entry file, printing, dropping each stage's result, and the threads \
             that read `rustfmt`'s output. \
             `rustfmt` runs as a child process that callgrind does not trace, so the `build` stage \
             counts only the compiler's side of formatting.\n\n\
             Callgrind also counts each corpus program under the compiler's `{lint}` command, in a run of \
             its own whose results are named `{lint_result}`. The run reads, expands and checks the \
             program, then applies the lint rules in the `lint` stage. A program with lint warnings \
             is measured with the cost of printing them. The `{lint_result}` results pass the same \
             checks as `<program>`, and a trailer accepts their rises only by that name.\n\n\
             The compiler hashes with a fixed seed, so its hash maps lay out the same way in \
             every run. Identical runs still differ by a few hundred instructions at most.\n\n\
             The compiler runs with glibc's fastbins turned off \
             (`GLIBC_TUNABLES=glibc.malloc.mxfast=0`), so glibc merges freed memory when it is \
             freed, and no stage pays to merge memory that an earlier stage freed.\n\n\
             The bench then builds each compiler's binary again with the `counters` feature and \
             runs it once for each command on each corpus program, without valgrind, as \
             `--counters {emit}` and `--counters {lint}` on the program's file name from the \
             program's directory, with only `PATH` set. Each counter \
             of that run is recorded. The check fails when a program's {gated} rises more \
             than {tolerance} above the base commit, unless a commit of \
             the pull request names the program in a `{counter_trailer}` trailer. \
             It also fails when a stage's instruction count of a program rises above the \
             base commit by more than {instruction_tolerance}, unless a commit of the pull request \
             names the program in an `{instruction_trailer}` trailer.\n",
            emit = MeasuredCommand::Emit.name(),
            lint = MeasuredCommand::Lint.name(),
            lint_result = MeasuredCommand::Lint.result_name("<program>"),
            other = Measurement::OTHER,
            thread_entry = CollectionToggles::THREAD_ENTRY,
            rust_allocator = CollectionToggles::RUST_ALLOCATOR,
            gated = GatedCounters::listed(),
            tolerance = GrowthPolicy::COUNTERS.tolerance(),
            counter_trailer = GrowthPolicy::COUNTERS.trailer(),
            instruction_tolerance = GrowthPolicy::INSTRUCTIONS.tolerance(),
            instruction_trailer = GrowthPolicy::INSTRUCTIONS.trailer(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_both_toggled_functions_in_the_method() {
        let method = MethodDescription.to_string();
        assert!(method.contains(CollectionToggles::THREAD_ENTRY), "{method}");
        assert!(
            method.contains(CollectionToggles::RUST_ALLOCATOR),
            "{method}"
        );
    }

    #[test]
    fn names_the_results_of_each_command_in_the_method() {
        let method = MethodDescription.to_string();
        for command in MeasuredCommand::ALL {
            let result = format!("`{}`", command.result_name("<program>"));
            assert!(method.contains(&result), "{method}");
        }
    }
}
