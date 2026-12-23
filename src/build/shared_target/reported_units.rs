use std::collections::BTreeSet;

pub enum ReportedUnits {
    All(BTreeSet<String>),
    Some(BTreeSet<String>),
}
