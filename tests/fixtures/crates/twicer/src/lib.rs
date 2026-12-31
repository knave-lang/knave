pub fn twice<F: Fn() -> i64 + Copy>(work: F) -> i64 {
    let again = work;
    work() + again()
}
