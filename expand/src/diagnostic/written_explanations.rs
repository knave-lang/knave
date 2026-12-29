macro_rules! written_explanations {
    ($owner:ident: $($code:literal,)*) => {
        impl $owner {
            pub(super) const WRITTEN: &[(&str, &str)] =
                &[$(($code, include_str!(concat!("explanations/", $code, ".md")))),*];
        }
    };
}

pub(super) use written_explanations;
