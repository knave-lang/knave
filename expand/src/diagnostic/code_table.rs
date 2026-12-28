macro_rules! diagnostic_codes {
    ($table:ident: $($constant:ident = $code:literal,)*) => {
        impl DiagnosticCode {
            $(pub const $constant: Self = Self(std::borrow::Cow::Borrowed($code));)*

            pub(in crate::diagnostic) const $table: &[(&str, &str)] =
                &[$((stringify!($constant), $code)),*];
        }
    };
}

pub(super) use diagnostic_codes;
