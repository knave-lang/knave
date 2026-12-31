use super::indented_source::IndentedSource;
use crate::emit::runtime_source::RuntimeSource;

pub struct PanicHook;

impl PanicHook {
    const RUNTIME_END: char = '}';
    const MODULE: [&'static str; 7] = [
        "\n    mod panic_hook {\n",
        Self::ENCODING,
        "\n",
        Self::SOURCE,
        "\n",
        Self::MESSAGE,
        "    }\n}\n\n",
    ];
    const SOURCE: &'static str = Self::utf8(&IndentedSource::of::<
        { IndentedSource::length_of(RuntimeSource::PANIC_HOOK) },
    >(RuntimeSource::PANIC_HOOK));
    const MESSAGE: &'static str = Self::utf8(&IndentedSource::of::<
        { IndentedSource::length_of(RuntimeSource::PANIC_MESSAGE) },
    >(RuntimeSource::PANIC_MESSAGE));
    const ENCODING: &'static str = Self::utf8(&IndentedSource::of::<
        { IndentedSource::length_of(RuntimeSource::PANIC_SPAN_ENCODING) },
    >(RuntimeSource::PANIC_SPAN_ENCODING));

    pub fn write_at_the_end_of_the_runtime(code: &mut String) {
        let ends_lines_as_windows_does = code.ends_with("\r\n");
        let runtime = code
            .trim_end()
            .strip_suffix(Self::RUNTIME_END)
            .expect("the runtime ends the emitted Rust");
        code.truncate(runtime.len());
        code.reserve(Self::MODULE.iter().map(|part| part.len()).sum());
        for part in Self::MODULE {
            if ends_lines_as_windows_does {
                code.push_str(&part.replace('\n', "\r\n"));
            } else {
                code.push_str(part);
            }
        }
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
    fn the_hook_ends_its_lines_as_the_formatted_rust_does() {
        let mut code = "mod rt {\r\n    struct PanicReport;\r\n}\r\n".to_string();
        PanicHook::write_at_the_end_of_the_runtime(&mut code);
        assert_eq!(code.matches("\r\n").count(), code.matches('\n').count());
        assert!(code.ends_with("}\r\n}\r\n\r\n"));
    }

    #[test]
    fn indented_bytes_read_as_the_same_text() {
        assert_eq!(PanicHook::utf8("    \"é\"".as_bytes()), "    \"é\"");
    }
}
