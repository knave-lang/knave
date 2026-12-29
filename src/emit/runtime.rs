mod number_trait;
mod part_names;
mod runtime_function;
mod runtime_source;
mod test_marker_variable;

use std::collections::BTreeSet;

use number_trait::NumberTrait;
pub use part_names::PartNames;
use runtime_function::RuntimeFunction;
pub use runtime_source::RuntimeSource;
pub use test_marker_variable::TestMarkerVariable;

use super::emitted_code::EmittedCode;
use super::runtime_part::RuntimePart;
use super::scanned_part::ScannedPart;

pub struct RuntimeModule {
    parts: BTreeSet<RuntimePart>,
}

impl RuntimeModule {
    const START_UP_FUNCTION: &'static str =
        RuntimeFunction::first_public_function_in(RuntimeSource::SIGNAL);
    const INSTALL_PANIC_REPORT: &'static str = "PanicReport::install";

    pub fn of(code: &str) -> Option<RuntimeModule> {
        let code = EmittedCode::new(code);
        let named = Self::with_required(code.named_parts());
        let scanned = ScannedPart::ALL
            .iter()
            .filter(|scanned| scanned.found_in(&code, &named))
            .map(ScannedPart::part)
            .chain(Self::panic_message_part(&named));
        let parts = Self::with_required(named.iter().copied().chain(scanned).collect());
        (!parts.is_empty()).then_some(RuntimeModule { parts })
    }

    fn panic_message_part(named: &BTreeSet<RuntimePart>) -> Option<RuntimePart> {
        if !named.contains(&RuntimePart::RunTest) {
            None
        } else if named.contains(&RuntimePart::PanicReport) {
            Some(RuntimePart::HookPanicMessage)
        } else {
            Some(RuntimePart::PanicMessage)
        }
    }

    fn with_required(mut parts: BTreeSet<RuntimePart>) -> BTreeSet<RuntimePart> {
        let mut unchecked: Vec<RuntimePart> = parts.iter().copied().collect();
        while let Some(part) = unchecked.pop() {
            for required in part.required() {
                if parts.insert(*required) {
                    unchecked.push(*required);
                }
            }
        }
        parts
    }

    pub fn panic_report_call() -> String {
        Self::call(Self::INSTALL_PANIC_REPORT)
    }

    pub fn start_up_call(&self) -> Option<String> {
        self.parts
            .contains(&RuntimePart::Signal)
            .then(|| Self::call(Self::START_UP_FUNCTION))
    }

    fn call(function: &str) -> String {
        format!("{}{function}();", EmittedCode::RUNTIME_PATH)
    }

    pub fn source(&self) -> String {
        let sections: Vec<String> = self
            .parts
            .iter()
            .filter_map(|part| self.section(*part))
            .collect();
        sections.join("\n\n")
    }

    fn section(&self, part: RuntimePart) -> Option<String> {
        let source = RuntimeSource::of(part);
        match part {
            RuntimePart::Number => Some(NumberTrait::new(&self.parts).source()),
            RuntimePart::RunMarker => {
                source.map(|source| format!("{}\n\n{source}", TestMarkerVariable::declaration()))
            }
            _ => source.map(str::to_string),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_standard_stream_write_restores_the_default_sigpipe() {
        for code in [
            "print!(\"a\")",
            "println!(\"a\")",
            "std::io::stdout()",
            "eprint!(\"a\")",
            "eprintln!(\"a\")",
            "std::io::stderr()",
        ] {
            let module = RuntimeModule::of(code).expect("the code needs the runtime");
            assert!(module.start_up_call().is_some(), "{code}");
        }
    }

    #[test]
    fn the_start_up_call_restores_the_default_sigpipe() {
        let module = RuntimeModule::of("println!(\"a\")").expect("the code needs the runtime");
        let call = module
            .start_up_call()
            .expect("a write restores the default sigpipe");
        let function = call
            .strip_prefix(EmittedCode::RUNTIME_PATH)
            .and_then(|call| call.strip_suffix("();"))
            .expect("the start-up call is a runtime call");
        let (_, definition) = RuntimeSource::SIGNAL
            .split_once(&format!("pub fn {function}() {{\n"))
            .expect("the signal source defines the start-up function");
        let (body, _) = definition.split_once("\n}").expect("the definition ends");
        assert!(body.contains("signal(SIGPIPE, DEFAULT_HANDLER)"));
    }

    #[test]
    fn the_io_prelude_read_call_brings_the_io_part() {
        let io_prelude = include_str!("../../prelude/io.knv");
        let parts = EmittedCode::new(io_prelude).named_parts();
        assert!(parts.contains(&RuntimePart::Io));
    }

    #[test]
    fn an_exit_call_brings_the_exit_function() {
        let module =
            RuntimeModule::of("crate::rt::exit(3_i32)").expect("the code needs the runtime");
        assert!(module.source().contains("pub fn exit(code: i32)"));
    }

    #[test]
    fn an_is_even_call_brings_the_literal_conversion_it_uses() {
        let module =
            RuntimeModule::of("crate::rt::is_even(x)").expect("the code needs the runtime");
        let source = module.source();
        assert!(source.contains("pub fn is_even<N: Integer>"));
        assert!(source.contains("fn from_literal(value: i128) -> Self;"));
    }

    #[test]
    fn an_index_conversion_brings_the_index_function() {
        let module =
            RuntimeModule::of("items[crate::rt::index(i)]").expect("the code needs the runtime");
        assert!(
            module
                .source()
                .contains("pub fn index(value: i64) -> usize")
        );
        assert!(module.start_up_call().is_none());
    }

    #[test]
    fn a_length_conversion_brings_the_length_function() {
        let module = RuntimeModule::of("crate::rt::length(items.len())")
            .expect("the code needs the runtime");
        assert!(
            module
                .source()
                .contains("pub fn length(value: usize) -> i64")
        );
    }

    #[test]
    fn a_counted_iterator_brings_the_count_function() {
        let module = RuntimeModule::of("crate::rt::count(items.iter())")
            .expect("the code needs the runtime");
        assert!(
            module
                .source()
                .contains("pub fn count(items: impl Iterator) -> i64")
        );
    }

    #[test]
    fn a_concrete_conversion_brings_the_integer_trait_it_bounds() {
        let module = RuntimeModule::of("crate::rt::convert::<i64, _>(count)")
            .expect("the code needs the runtime");
        let source = module.source();
        assert!(source.contains("pub fn convert<To: Integer, From: Integer>"));
        assert!(source.contains("pub trait Integer:"));
    }

    #[test]
    fn a_runtime_name_brings_its_part_only_when_whole() {
        let shown = RuntimeModule::of("crate::rt::Shown(value).to_string()")
            .expect("the code needs the runtime");
        assert!(shown.source().contains("pub trait Show"));
        assert!(RuntimeModule::of("crate::rt::exit_code").is_none());
    }

    #[test]
    fn a_map_brings_the_map_sequence_only_beside_a_sequence() {
        let map_alone = "std::collections::BTreeMap::new()";
        let measured = "<std::collections::HashMap<i64, i64> as crate::rt::Sequence>::len(&m)";
        assert!(RuntimeModule::of(map_alone).is_none());
        let module = RuntimeModule::of(measured).expect("the code needs the runtime");
        assert!(module.source().contains("HashMap"));
    }

    #[test]
    fn a_test_runner_without_the_panic_report_defines_the_panic_message() {
        let module =
            RuntimeModule::of("crate::rt::run_test()").expect("the code needs the runtime");
        let source = module.source();
        assert_eq!(source.matches("fn panic_message(").count(), 1);
        assert!(!source.contains("panic_hook"));
        assert!(!source.contains("PanicReport"));
    }

    #[test]
    fn a_test_runner_with_the_panic_report_takes_the_panic_message_of_the_hook() {
        let code = format!(
            "{} crate::rt::run_test()",
            RuntimeModule::panic_report_call()
        );
        let module = RuntimeModule::of(&code).expect("the code needs the runtime");
        let source = module.source();
        assert!(source.starts_with("use panic_hook::panic_message;"));
        assert!(!source.contains("fn panic_message("));
    }

    #[test]
    fn the_panic_report_call_brings_the_report() {
        let call = RuntimeModule::panic_report_call();
        let module = RuntimeModule::of(&call).expect("the call needs the runtime");
        assert_eq!(module.source(), "pub struct PanicReport;");
        assert!(module.start_up_call().is_none());
    }
}
