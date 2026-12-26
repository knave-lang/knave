macro_rules! diagnostic_codes {
    ($($constant:ident = $code:literal,)*) => {
        impl DiagnosticCode {
            $(pub const $constant: Self = Self(Cow::Borrowed($code));)*

            const NAMED: &[(&str, &str)] = &[$((stringify!($constant), $code)),*];

            pub(super) fn named() -> impl Iterator<Item = (&'static str, Self)> {
                Self::NAMED.iter().map(|(constant, code)| (*constant, Self(Cow::Borrowed(code))))
            }

            pub(super) fn named_by(text: &str) -> Option<(&'static str, Self)> {
                let position = Self::NAMED.binary_search_by_key(&text, |(_, code)| code).ok()?;
                let (constant, code) = Self::NAMED[position];
                Some((constant, Self(Cow::Borrowed(code))))
            }
        }
    };
}

pub(super) use diagnostic_codes;

#[cfg(test)]
mod tests {
    use crate::diagnostic::DiagnosticCode;

    #[test]
    fn the_table_lists_each_code_after_the_one_below_it() {
        let codes: Vec<DiagnosticCode> = DiagnosticCode::named().map(|(_, code)| code).collect();
        assert!(codes.is_sorted_by(|lower, higher| lower.as_str() < higher.as_str()));
    }

    #[test]
    fn a_code_is_found_with_its_constant() {
        assert!(
            DiagnosticCode::named().all(|entry| {
                DiagnosticCode::named_by(entry.1.as_str()).as_ref() == Some(&entry)
            })
        );
    }
}
