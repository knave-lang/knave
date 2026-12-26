macro_rules! written_explanations {
    ($($code:literal,)*) => {
        impl Explanation {
            const WRITTEN: &[(&str, &str)] =
                &[$(($code, include_str!(concat!("explanations/", $code, ".md")))),*];
        }
    };
}

pub(super) use written_explanations;
