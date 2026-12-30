macro_rules! written_explanations {
    ($owner:ident: $($code:literal,)*) => {
        impl $owner {
            pub(super) const WRITTEN: &[(&str, &str)] =
                &[$((
                    $code,
                    include_str!(concat!(
                        env!("CARGO_MANIFEST_DIR"),
                        "/src/diagnostic/explanations/",
                        $code,
                        ".md"
                    ))
                )),*];
        }
    };
}

pub(super) use written_explanations;
