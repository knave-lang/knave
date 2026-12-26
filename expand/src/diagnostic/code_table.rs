macro_rules! diagnostic_codes {
    ($($constant:ident = $code:literal,)*) => {
        impl DiagnosticCode {
            $(pub const $constant: Self = Self(Cow::Borrowed($code));)*

            pub(super) fn named() -> impl Iterator<Item = (&'static str, Self)> {
                const NAMED: &[(&str, &str)] = &[$((stringify!($constant), $code)),*];
                NAMED.iter().map(|(constant, code)| (*constant, Self(Cow::Borrowed(code))))
            }
        }
    };
}

pub(super) use diagnostic_codes;
