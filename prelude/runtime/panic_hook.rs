struct PanicSpan {
    is_arithmetic: bool,
    start: (usize, usize),
    end: (usize, usize),
    file: &'static str,
    source: (usize, usize),
}

impl super::PanicReport {
    const PAYLOAD_BITS: usize = 5;
    const CONTINUES: usize = 1 << Self::PAYLOAD_BITS;
    const FIRST_SYMBOL: u8 = b'#';
    const ARITHMETIC_PANICS: [&'static str; 6] = [
        "attempt to add ",
        "attempt to subtract ",
        "attempt to multiply ",
        "attempt to divide ",
        "attempt to calculate the remainder ",
        "attempt to shift ",
    ];

    pub fn install() {
        std::panic::set_hook(Box::new(Self::print));
    }

    fn print(panic: &std::panic::PanicHookInfo) {
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("<unnamed>");
        let message = panic_message(panic.payload());
        let location = panic
            .location()
            .map(|location| Self::source_of(location, message))
            .unwrap_or_default();
        Self::write(&format!(
            "thread '{name}' panicked at {location}:\n{message}\n"
        ));
        if std::env::var_os("RUST_BACKTRACE").is_some_and(|value| value != "0") {
            let backtrace = std::backtrace::Backtrace::force_capture();
            Self::write(&format!("stack backtrace:\n{backtrace}"));
        }
    }

    fn write(report: &str) {
        std::io::Write::write_all(&mut std::io::stderr(), report.as_bytes()).unwrap_or(());
    }

    fn source_of(location: &std::panic::Location, message: &str) -> String {
        let position = (location.line() as usize, location.column() as usize);
        if location.file() != file!() {
            return location.to_string();
        }
        let is_arithmetic = Self::ARITHMETIC_PANICS
            .iter()
            .any(|panic| message.starts_with(panic));
        match Self::span_at(position, is_arithmetic) {
            Some(PanicSpan {
                file,
                source: (line, column),
                ..
            }) => format!("{file}:{line}:{column}"),
            None => location.to_string(),
        }
    }

    fn span_at(position: (usize, usize), is_arithmetic: bool) -> Option<PanicSpan> {
        let starting = || Self::spans().filter(|span| span.start == position);
        starting()
            .filter(|span| span.is_arithmetic == is_arithmetic)
            .last()
            .or_else(|| starting().last())
            .or_else(|| Self::spans().find(|span| span.start < position && position < span.end))
    }

    fn spans() -> impl Iterator<Item = PanicSpan> {
        let mut numbers = Self::numbers();
        let mut end_line = 1;
        std::iter::from_fn(move || {
            let is_arithmetic = numbers.next()? == 1;
            end_line += numbers.next()?;
            Some(PanicSpan {
                is_arithmetic,
                start: (end_line - numbers.next()?, numbers.next()?),
                end: (end_line, numbers.next()?),
                file: Self::FILES[numbers.next()?],
                source: (numbers.next()?, numbers.next()?),
            })
        })
    }

    fn numbers() -> impl Iterator<Item = usize> {
        let mut symbols = Self::ENCODED
            .bytes()
            .map(|symbol| usize::from(symbol - Self::FIRST_SYMBOL));
        std::iter::from_fn(move || {
            let mut number = 0;
            for shift in (0..).step_by(Self::PAYLOAD_BITS) {
                let symbol = symbols.next()?;
                number |= (symbol % Self::CONTINUES) << shift;
                if symbol < Self::CONTINUES {
                    break;
                }
            }
            Some(number)
        })
    }
}
