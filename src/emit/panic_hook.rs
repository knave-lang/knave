use super::indented_source::IndentedSource;
use super::runtime_source::RuntimeSource;

pub struct PanicHook;

impl PanicHook {
    const RUNTIME_END: &'static str = "}\n";
    const SOURCE: &'static str = Self::utf8(&IndentedSource::of::<
        { IndentedSource::length_of(RuntimeSource::PANIC_HOOK) },
    >(RuntimeSource::PANIC_HOOK));
    const MESSAGE: &'static str = Self::utf8(&IndentedSource::of::<
        { IndentedSource::length_of(RuntimeSource::PANIC_MESSAGE) },
    >(RuntimeSource::PANIC_MESSAGE));

    pub fn write_at_the_end_of_the_runtime(code: &mut String) {
        let runtime = code
            .strip_suffix(Self::RUNTIME_END)
            .expect("the runtime ends the emitted Rust");
        code.truncate(runtime.len());
        code.extend([
            "\n    mod panic_hook {\n",
            Self::MESSAGE,
            "\n",
            Self::SOURCE,
            "    }\n",
            Self::RUNTIME_END,
            "\n",
        ]);
    }

    const fn utf8(source: &'static [u8]) -> &'static str {
        match std::str::from_utf8(source) {
            Ok(text) => text,
            Err(_) => panic!("indenting keeps the source valid UTF-8"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PanicHook;

    #[test]
    fn the_hook_is_the_last_module_of_the_runtime() {
        let mut code = "mod rt {\n    struct PanicReport;\n}\n".to_string();
        PanicHook::write_at_the_end_of_the_runtime(&mut code);
        assert!(code.starts_with("mod rt {\n    struct PanicReport;\n\n    mod panic_hook {\n"));
        assert!(code.ends_with("\n        }\n    }\n}\n\n"));
    }

    #[test]
    fn indented_bytes_read_as_the_same_text() {
        assert_eq!(PanicHook::utf8("    \"é\"".as_bytes()), "    \"é\"");
    }
}
