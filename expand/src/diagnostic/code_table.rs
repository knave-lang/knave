macro_rules! diagnostic_codes {
    ($($constant:ident = $code:literal,)*) => {
        #[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
        pub struct DiagnosticCode(std::borrow::Cow<'static, str>);

        impl DiagnosticCode {
            $(pub const $constant: Self = Self(std::borrow::Cow::Borrowed($code));)*
            const NAMED: &[(&str, &str)] = &[$((stringify!($constant), $code)),*];

            pub(super) fn named() -> impl Iterator<Item = (&'static str, Self)> {
                Self::NAMED.iter().map(Self::named_entry)
            }

            pub(super) fn named_by_text(text: &str) -> Option<(&'static str, Self)> {
                let position = Self::NAMED.binary_search_by_key(&text, |(_, code)| code).ok()?;
                Some(Self::named_entry(&Self::NAMED[position]))
            }

            fn named_entry(
                (constant, code): &(&'static str, &'static str),
            ) -> (&'static str, Self) {
                (*constant, Self(std::borrow::Cow::Borrowed(*code)))
            }
        }
    };
}

pub(super) use diagnostic_codes;
