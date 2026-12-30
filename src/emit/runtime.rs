mod emitted_code;
mod runtime_part;
mod scanned_part;

pub(super) use emitted_code::EmittedCode;
pub(super) use runtime_part::RuntimePart;

use std::collections::BTreeSet;

use self::scanned_part::ScannedPart;
use super::runtime_function::RuntimeFunction;
use super::runtime_source::RuntimeSource;
use crate::language::Language;

struct Conversion {
    part: RuntimePart,
    name: &'static str,
    input: &'static str,
}

pub struct RuntimeModule {
    parts: BTreeSet<RuntimePart>,
}

impl RuntimeModule {
    const START_UP_FUNCTION: &'static str =
        RuntimeFunction::first_public_function_in(RuntimeSource::SIGNAL);
    const INSTALL_PANIC_REPORT: &'static str = "PanicReport::install";
    const FIXED_PARTS: [(RuntimePart, &'static str); 43] = [
        (RuntimePart::Signed, RuntimeSource::SIGNED),
        (RuntimePart::Float, RuntimeSource::FLOAT),
        (RuntimePart::Integer, RuntimeSource::INTEGER),
        (RuntimePart::Sequence, RuntimeSource::SEQUENCE),
        (RuntimePart::Contains, RuntimeSource::CONTAINS),
        (RuntimePart::Join, RuntimeSource::JOIN),
        (RuntimePart::StartsWith, RuntimeSource::STARTS_WITH),
        (RuntimePart::MapSequence, RuntimeSource::MAP_SEQUENCE),
        (RuntimePart::Io, RuntimeSource::IO),
        (RuntimePart::Exit, RuntimeSource::EXIT),
        (RuntimePart::Seconds, RuntimeSource::SECONDS),
        (RuntimePart::Millis, RuntimeSource::MILLIS),
        (RuntimePart::Micros, RuntimeSource::MICROS),
        (RuntimePart::Nanos, RuntimeSource::NANOS),
        (RuntimePart::DurationCount, RuntimeSource::DURATION_COUNT),
        (RuntimePart::Source, RuntimeSource::SOURCE),
        (RuntimePart::Separator, RuntimeSource::SEPARATOR),
        (RuntimePart::Lines, RuntimeSource::LINES),
        (RuntimePart::Signal, RuntimeSource::SIGNAL),
        (RuntimePart::Show, RuntimeSource::SHOW),
        (RuntimePart::ShowDuration, RuntimeSource::SHOW_DURATION),
        (RuntimePart::UnwrapOk, RuntimeSource::UNWRAP_OK),
        (RuntimePart::UnwrapErr, RuntimeSource::UNWRAP_ERR),
        (RuntimePart::ExpectOk, RuntimeSource::EXPECT_OK),
        (RuntimePart::FailedRecord, RuntimeSource::FAILED_RECORD),
        (RuntimePart::CheckFailure, RuntimeSource::CHECK_FAILURE),
        (RuntimePart::CheckTrue, RuntimeSource::CHECK_TRUE),
        (RuntimePart::CheckEqual, RuntimeSource::CHECK_EQUAL),
        (RuntimePart::CheckTrueWith, RuntimeSource::CHECK_TRUE_WITH),
        (RuntimePart::CheckEqualWith, RuntimeSource::CHECK_EQUAL_WITH),
        (RuntimePart::NoteUntested, RuntimeSource::NOTE_UNTESTED),
        (RuntimePart::RunMarker, RuntimeSource::RUN_MARKER),
        (RuntimePart::TestRun, RuntimeSource::TEST_RUN),
        (RuntimePart::PanicMessage, RuntimeSource::PANIC_MESSAGE),
        (RuntimePart::PanicReport, RuntimeSource::PANIC_REPORT),
        (RuntimePart::RunTest, RuntimeSource::RUN_TEST),
        (RuntimePart::Max, RuntimeSource::MAX),
        (RuntimePart::Min, RuntimeSource::MIN),
        (RuntimePart::IsEven, RuntimeSource::IS_EVEN),
        (RuntimePart::Index, RuntimeSource::INDEX),
        (RuntimePart::Convert, RuntimeSource::CONVERT),
        (RuntimePart::Length, RuntimeSource::LENGTH),
        (RuntimePart::Count, RuntimeSource::COUNT),
    ];
    const HOOK_PANIC_MESSAGE: &'static str = "use panic_hook::panic_message;";
    const CONVERSIONS: &'static [Conversion] = &[
        Conversion {
            part: RuntimePart::FromLiteral,
            name: "from_literal",
            input: "i128",
        },
        Conversion {
            part: RuntimePart::FromFloatLiteral,
            name: "from_float_literal",
            input: "f64",
        },
    ];
    const NUMBER_TRAIT: &'static str = "pub trait Number:\n    Copy + PartialOrd + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> + Div<Output = Self> + Rem<Output = Self>\n    + AddAssign + SubAssign + MulAssign + DivAssign + RemAssign\n";
    const NUMBER_IMPLEMENTATIONS: &'static str = "macro_rules! numbers {\n    ($($number:ty),*) => {\n        $(\n            impl Number for $number ";
    const NUMBER_IMPLEMENTATIONS_END: &'static str = "\n        )*\n    };\n}\n\nnumbers!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64);";
    const IMPLEMENTATION_INDENT: &'static str = "            ";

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

    pub(super) fn fixed_source(part: RuntimePart) -> Option<&'static str> {
        Self::FIXED_PARTS
            .iter()
            .find(|(fixed, _)| *fixed == part)
            .map(|(_, source)| *source)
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
        let mut sections = Vec::new();
        if self.parts.contains(&RuntimePart::HookPanicMessage) {
            sections.push(Self::HOOK_PANIC_MESSAGE.to_string());
        }
        if self.parts.contains(&RuntimePart::Number) {
            sections.push(self.arithmetic_imports());
            sections.push(self.number_trait());
            sections.push(self.number_implementations());
        }
        for (part, text) in Self::FIXED_PARTS {
            if self.parts.contains(&part) {
                sections.push(Self::rendered(part, text));
            }
        }
        sections.join("\n\n")
    }

    pub fn test_marker_variable() -> String {
        format!("{}_TEST_MARKER", Language::NAME.to_ascii_uppercase())
    }

    fn rendered(part: RuntimePart, text: &str) -> String {
        let text = text.trim_end();
        match part {
            RuntimePart::RunMarker => format!(
                "const TEST_MARKER_VARIABLE: &str = {:?};\n\n{text}",
                Self::test_marker_variable()
            ),
            _ => text.to_string(),
        }
    }

    fn arithmetic_imports(&self) -> String {
        let negation = if self.parts.contains(&RuntimePart::Signed) {
            "Neg, "
        } else {
            ""
        };
        format!(
            "use std::ops::{{Add, AddAssign, Div, DivAssign, Mul, MulAssign, {negation}Rem, RemAssign, Sub, SubAssign}};"
        )
    }

    fn number_trait(&self) -> String {
        let declarations: Vec<String> = self
            .conversions()
            .map(|conversion| {
                format!(
                    "    fn {}(value: {}) -> Self;",
                    conversion.name, conversion.input
                )
            })
            .collect();
        format!("{}{}", Self::NUMBER_TRAIT, Self::body(&declarations, ""))
    }

    fn number_implementations(&self) -> String {
        let indent = Self::IMPLEMENTATION_INDENT;
        let definitions: Vec<String> = self
            .conversions()
            .map(|conversion| {
                format!(
                    "{indent}    fn {}(value: {}) -> Self {{\n{indent}        value as Self\n{indent}    }}",
                    conversion.name, conversion.input
                )
            })
            .collect();
        format!(
            "{}{}{}",
            Self::NUMBER_IMPLEMENTATIONS,
            Self::body(&definitions, indent),
            Self::NUMBER_IMPLEMENTATIONS_END
        )
    }

    fn conversions(&self) -> impl Iterator<Item = &'static Conversion> {
        Self::CONVERSIONS
            .iter()
            .filter(|conversion| self.parts.contains(&conversion.part))
    }

    fn body(members: &[String], indent: &str) -> String {
        if members.is_empty() {
            return "{}".to_string();
        }
        format!("{{\n{}\n{indent}}}", members.join("\n\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emit::template::Identifier;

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

    struct PanickingFunctions;

    impl PanickingFunctions {
        const PANIC: &str = "panic!(";
        const TRACKED: &str = "#[track_caller]";

        fn untracked() -> Vec<&'static str> {
            let functions: Vec<(&str, &str)> = RuntimeModule::FIXED_PARTS
                .iter()
                .flat_map(|(_, source)| Self::functions_of(source))
                .collect();
            let mut panicking: Vec<&str> = Vec::new();
            loop {
                let found: Vec<&str> = functions
                    .iter()
                    .filter(|(name, _)| !panicking.contains(name))
                    .filter(|(_, text)| Self::may_panic(text, &panicking))
                    .map(|(name, _)| *name)
                    .collect();
                if found.is_empty() {
                    break;
                }
                panicking.extend(found);
            }
            functions
                .iter()
                .filter(|(name, text)| panicking.contains(name) && !text.contains(Self::TRACKED))
                .map(|(name, _)| *name)
                .collect()
        }

        fn functions_of(
            source: &'static str,
        ) -> impl Iterator<Item = (&'static str, &'static str)> {
            source.split("\n}\n").filter_map(|text| {
                let (_, declared) = text.split_once("fn ")?;
                let name = &declared[..Identifier::leading_length(declared.as_bytes())];
                Some((name, text))
            })
        }

        fn may_panic(text: &str, panicking: &[&str]) -> bool {
            let calls = panicking.iter().any(|name| {
                [format!(" {name}("), format!(" {name}::<")]
                    .iter()
                    .any(|call| text.contains(call) && !text.contains(&format!("fn{call}")))
            });
            text.contains(Self::PANIC) || calls
        }
    }

    #[test]
    fn each_runtime_function_that_panics_names_its_caller() {
        assert_eq!(PanickingFunctions::untracked(), Vec::<&str>::new());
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
