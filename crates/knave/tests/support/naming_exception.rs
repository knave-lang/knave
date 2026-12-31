pub struct NamingException {
    pub name: &'static str,
    pub reason: &'static str,
}

impl NamingException {
    pub const ALL: &[NamingException] = &[
        Self::of("<", "a comparison operator returns `bool` without `?`"),
        Self::of("<=", "a comparison operator returns `bool` without `?`"),
        Self::of("=", "a comparison operator returns `bool` without `?`"),
        Self::of(">", "a comparison operator returns `bool` without `?`"),
        Self::of(">=", "a comparison operator returns `bool` without `?`"),
        Self::of("not=", "a comparison operator returns `bool` without `?`"),
        Self::of("not", "the logical operator returns `bool` without `?`"),
        Self::of("set!", "a macro: no value type shows its `mut` place"),
        Self::of("sort!", "a macro: no value type shows its `mut` vector"),
        Self::of(
            "push-at!",
            "a kernel form: no value type shows its `mut` target",
        ),
    ];

    const fn of(name: &'static str, reason: &'static str) -> Self {
        Self { name, reason }
    }

    pub fn excuses(name: &str) -> bool {
        Self::ALL.iter().any(|exception| exception.name == name)
    }
}
