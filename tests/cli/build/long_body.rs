use std::fs;
use std::path::Path;

use knave::build::EmittedFormatting;

use crate::support::emitted_rust::EmittedRust;
use crate::support::outcome::Outcome;
use crate::support::sandbox::Sandbox;
use crate::support::sequential_lets::SequentialLets;
use crate::support::stack_limits::StackLimits;

#[test]
fn build_formats_a_hundred_thousand_lets_below_a_larger_hard_stack_limit() {
    const UNHURRIED_RUSTFMT_MILLISECONDS: &str = "120000";
    let lets = SequentialLets { count: 100_000 };
    let sandbox =
        Sandbox::admitted("build_long_body").with_file(SequentialLets::FILE, &lets.source());
    let mut build = sandbox.command(
        Path::new(Sandbox::COMPILER),
        &["build", SequentialLets::FILE],
    );
    build.env(
        EmittedFormatting::time_limit_variable(),
        UNHURRIED_RUSTFMT_MILLISECONDS,
    );
    let limits = StackLimits::default_below(StackLimits::GIBIBYTE);
    Outcome::of(limits.imposed_on(&mut build)).assert_silent_success();

    let main_file = sandbox
        .directory
        .join(Sandbox::built_path(SequentialLets::FILE))
        .join("main.rs");
    let emitted = fs::read_to_string(main_file).expect("the build writes Rust");
    let program = EmittedRust::new(&emitted).program();
    let mut check = sandbox.command(Path::new("rustfmt"), &["--check", "--edition", "2024"]);
    Sandbox::reading(StackLimits::LARGE.imposed_on(&mut check), program).assert_silent_success();
}
