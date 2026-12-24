    type ProtoTest = (&'static str, &'static str, Box<dyn Fn() + Send + Sync>);
    static PROTO_TESTS: std::sync::Mutex<Vec<ProtoTest>> = std::sync::Mutex::new(Vec::new());
    std::thread_local! {
        static THREAD_RECORD: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    }
    pub fn start_run(marker: &str, names: Vec<&str>) {
        std::panic::set_hook(Box::new(|_| {}));
        let _ = marker;
        let _ = names.iter().filter(|name| is_selected(name)).count();
    }
    pub fn run_test(_marker: &str, name: &'static str, _summary: &str, location: &'static str, test: impl Fn() + Send + Sync + 'static) {
        if is_selected(name) {
            PROTO_TESTS.lock().unwrap().push((name, location, Box::new(test)));
        }
    }
    fn proto_run(test: &ProtoTest, threads: bool) -> String {
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (test.2)()));
        let global = if threads { None } else { FAILED_RECORD.lock().unwrap().take() };
        let failed = global.or_else(|| THREAD_RECORD.take());
        match caught.err() {
            None => "ok".to_string(),
            Some(payload) => failed.unwrap_or_else(|| format!("panic {} {}", Shown(test.1), Shown(panic_message(&*payload)))),
        }
    }
    pub fn finish_run(_marker: &str) {
        let tests = std::mem::take(&mut *PROTO_TESTS.lock().unwrap());
        let mode = std::env::var("PROTO_MODE").unwrap_or_default();
        if mode == "list" {
            for (index, test) in tests.iter().enumerate() {
                println!("{index} {}", test.0);
            }
        } else if mode == "worker" {
            use std::io::{BufRead, Write};
            use std::os::fd::FromRawFd;
            let fd = |name: &str| std::env::var(name).unwrap().parse::<i32>().unwrap();
            let picks = std::io::BufReader::new(unsafe { std::fs::File::from_raw_fd(fd("PROTO_IN")) });
            let mut results = unsafe { std::fs::File::from_raw_fd(fd("PROTO_OUT")) };
            for line in picks.lines() {
                let index: usize = line.unwrap().trim().parse().unwrap();
                let record = proto_run(&tests[index], false);
                std::io::stdout().flush().unwrap_or(());
                writeln!(results, "{}", record.replace('\n', "\\n")).unwrap();
            }
        } else {
            let jobs: usize = std::env::var("PROTO_JOBS").unwrap().parse().unwrap();
            let mut order: Vec<usize> = (0..tests.len()).collect();
            if let Ok(seed) = std::env::var("PROTO_SHUFFLE") {
                let seed: u64 = seed.parse().unwrap();
                order.sort_by_key(|index| (*index as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15 ^ (seed << 17)).rotate_left(23).wrapping_mul(seed * 2 + 1));
            }
            let next = std::sync::atomic::AtomicUsize::new(0);
            let results = std::sync::Mutex::new((0..tests.len()).map(|_| None).collect::<Vec<Option<(String, f64, f64)>>>());
            let began = std::time::Instant::now();
            std::thread::scope(|scope| {
                for _ in 0..jobs {
                    std::thread::Builder::new().stack_size(8 << 20).spawn_scoped(scope, || loop {
                        let place = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if place >= tests.len() { break; }
                        let index = order[place];
                        let start = began.elapsed().as_secs_f64();
                        let record = proto_run(&tests[index], true);
                        results.lock().unwrap()[index] = Some((record, start, began.elapsed().as_secs_f64()));
                    }).unwrap();
                }
            });
            let mut failed = 0;
            for (test, result) in tests.iter().zip(results.into_inner().unwrap()) {
                let (record, start, end) = result.unwrap();
                failed += usize::from(record != "ok");
                println!("RESULT {} {start:.3} {end:.3} {}", test.0, record.replace('\n', "\\n"));
            }
            println!("SUMMARY wall {:.1} tests {} failed {failed}", began.elapsed().as_secs_f64(), tests.len());
        }
    }
