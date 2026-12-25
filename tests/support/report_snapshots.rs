macro_rules! assert_report_snapshots {
    ($fixtures:literal, $report_of:expr) => {
        let mut paths = Vec::new();
        insta::glob!($fixtures, |path| paths.push(PathBuf::from(path)));
        FixtureGlob::from_environment().assert_kept(&paths);
        let reports = FixtureReports::compute(paths, $report_of);
        insta::glob!($fixtures, |path| {
            if let Some(report) = reports.report(path) {
                insta::assert_snapshot!(report);
            }
        });
    };
}

pub(crate) use assert_report_snapshots;
