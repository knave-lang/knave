macro_rules! written_explanations {
    ($owner:ident in $folder:literal: $($code:literal,)*) => {
        impl $owner {
            pub(super) const WRITTEN: &[(&str, &str)] =
                &[$(($code, include_str!(concat!($folder, $code, ".md")))),*];
        }
    };
}

pub(super) use written_explanations;
