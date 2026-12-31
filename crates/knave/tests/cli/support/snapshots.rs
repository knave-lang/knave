macro_rules! assert_snapshot {
    ($($argument:tt)*) => {
        insta::with_settings!(
            { snapshot_path => concat!(env!("CARGO_MANIFEST_DIR"), "/tests/snapshots") },
            { insta::assert_snapshot!($($argument)*) }
        )
    };
}

pub(crate) use assert_snapshot;
