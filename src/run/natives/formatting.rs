use std::io;

use super::native_call::NativeCall;
use crate::run::panic::Panic;
use crate::run::value::Value;

pub struct Formatting;

impl Formatting {
    pub fn format(call: &mut NativeCall<'_>) -> Result<Value, Panic> {
        Ok(Value::Text(Self::text(call).into()))
    }

    pub fn print(call: &mut NativeCall<'_>) -> Result<Value, Panic> {
        let text = Self::text(call);
        Self::printed("stdout", call.output.write_output(&text))
    }

    pub fn print_line(call: &mut NativeCall<'_>) -> Result<Value, Panic> {
        let text = Self::text(call) + "\n";
        Self::printed("stdout", call.output.write_output(&text))
    }

    pub fn print_error(call: &mut NativeCall<'_>) -> Result<Value, Panic> {
        let text = Self::text(call);
        Self::printed("stderr", call.output.write_error(&text))
    }

    pub fn print_error_line(call: &mut NativeCall<'_>) -> Result<Value, Panic> {
        let text = Self::text(call) + "\n";
        Self::printed("stderr", call.output.write_error(&text))
    }

    fn text(call: &NativeCall<'_>) -> String {
        call.text.filled(&call.arguments)
    }

    fn printed(stream: &str, written: io::Result<()>) -> Result<Value, Panic> {
        match written {
            Ok(()) => Ok(Value::Unit),
            Err(error) => Err(Panic::new(format!("failed printing to {stream}: {error}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::Formatting;

    #[test]
    fn a_print_that_fails_panics_with_the_words_of_rust() {
        let failed = Formatting::printed("stdout", Err(io::Error::other("the disk is full")));
        assert_eq!(
            failed.err().map(|panic| panic.message().to_string()),
            Some("failed printing to stdout: the disk is full".to_string())
        );
    }
}
