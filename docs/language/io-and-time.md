# Io and time

## Input and output

Program input and output use Rust's standard library through the prelude.

`stdin` names both a type, Rust's `std::io::Stdin`, and the program's standard input as a value.

`slurp` reads all of a file or of standard input and returns `(result string io-error)`, so `(slurp "cars.txt")`, `(slurp path)` and `(slurp stdin)` all work.

It takes the `source` trait, which `str`, `string` and `stdin` implement, by reference, so an owned `string` path stays usable after the read, and an unannotated `(defn load (path) (slurp path))` infers `(ref str)`.

`(slurp "cars.txt")` emits `std::fs::read_to_string("cars.txt")`, an owned `path` passes as `&path`, and `(slurp stdin)` emits `std::io::Write::flush(&mut std::io::stdout()).and_then(|()| std::io::read_to_string(&std::io::stdin()))`, through the clauses of `slurp`.

Every form that reads standard input flushes standard output first, so a prompt that `print` writes without a newline shows before the read waits.

A function generic over `source` emits `crate::rt::Source::slurp(source)`, which brings the runtime's `Source` part into the program.

`(spit path text)` replaces the contents of a file, creating it if needed, takes both arguments as `(ref str)`, returns `(result unit io-error)` and emits `std::fs::write(path, text)`.

`(line-seq stdin)` streams standard input one line at a time as an `(iterator (result string io-error))`, so a filter holds one line in memory, and emits `crate::rt::lines(&std::io::stdin())`, which brings the runtime's `Lines` part into the program.

The stream locks standard input for one line at a time, so `read-line` and `(slurp stdin)` may read between its lines.

Each line drops a trailing newline and carriage return, as `read-line` does.

A failed read, including a line that is not valid UTF-8, yields one `err` and then ends the stream, so the program sees the failure and a read that keeps failing cannot loop forever.

`line-seq` reads no line after a line that is not valid UTF-8, and a later `read-line` reads the next one.

`lines` splits a string only.

`(split text separator)` takes a separator of the `pattern` trait: a `(ref str)`, a `(ref (ref str))`, a `(ref string)`, a `char`, or a `(fn (char) bool)`.

A call whose separator has a concrete type emits `text.split(separator)`, as `(split text ",")` emits `text.split(",")`, and a function generic over `pattern` emits `crate::rt::Separator::split(separator, text)`, which brings the runtime's `Separator` part into the program and allocates nothing.

Rust's own `Pattern` trait is unstable, so the runtime part stands in for it.

`read-line` returns `(result (option string) io-error)`, returns `none` at end of input, and drops a trailing newline and carriage return.

`io-error` is Rust's `std::io::Error`, which implements `display`, `debug` and `show`.

`command-line-args` returns the arguments after the program name.

`exit` stops the process with an `i32` code.

It emits `crate::rt::exit(code)`, a runtime function that returns `()`, so a call used as a value, as in `(prn (exit 3))`, compiles as the `unit` that the type stage gives it.

## Time

Time uses Rust's `std::time` through the prelude. A `duration` is a value built from a count of one unit, and an `instant` is a moment of the clock:

- `(seconds 2)` emits `std::time::Duration::from_secs(2_u64)`. `millis`, `micros` and `nanos` emit `from_millis`, `from_micros` and `from_nanos`.
- The count is an `int` of zero or more. A negative number written as the count is `L0365`.
- A count the program computes passes through a runtime check: `(seconds n)` emits `crate::rt::seconds(n)`, which panics with `a duration cannot be negative: (seconds -3)`.
- A constructor written as a value, as in `(map (iter counts) seconds)`, is that checked function.
- `(sleep d)` emits `std::thread::sleep(d)`.
- `(now)` emits `std::time::Instant::now()`.
- `(elapsed start)` returns the `duration` since `start` and emits `start.elapsed()`.
- Durations and instants implement `copy`, `partial-eq`, `eq`, `partial-ord`, `ord`, `hash` and `debug`, so `(>= (elapsed start) (millis 5))` compares two durations and either type works as a map key. They implement no arithmetic.
- A duration prints with `show` as the call that builds it, in its largest whole unit: `(prn (millis 2000))` prints `(seconds 2)`.
- An instant has no source that rebuilds it, so it does not implement `show`.
- A duration prints with `print`, `println`, `eprint`, `eprintln` and `str` through Rust's `Debug`, as `250ms` or `1.5s`, because its `deftype` writes `(format debug)`.

  It still does not implement `display`, because Rust's `Duration` does not, so a function generic over a printed value, which takes `display`, does not take a duration: `(defn show (x) (println x))` called with a duration is `L0404`, whose help says to give the parameter a type or print the value with `prn`.

- An instant does not print with `print` or `str`.

## The result of `main`

A `main` whose inferred type is a `result` emits an inner function for its body and a `fn main()` that prints its error with `display` to standard error and exits 1.

The success path exits 0.

A success type that inference leaves open and that no bound constrains, as for a server loop that returns only on an error, is `unit`.

Any other type that stays open in `main`'s `result`, as the error type of `(ok 5)` or a bounded success type, is `L0407` at the returned form, because Rust's `main` cannot be generic.

The error type must implement `display`; a program's own enum implements it with `display`.

A `main` whose inferred type is neither `unit` nor a `result` is an error, because Rust requires `main` to return a type that implements `Termination`.
