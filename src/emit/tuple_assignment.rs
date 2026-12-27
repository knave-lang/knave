use super::fragment::Fragment;

#[derive(Default)]
pub(super) struct TupleAssignment {
    targets: Vec<String>,
    values: Vec<Fragment>,
}

impl TupleAssignment {
    pub(super) fn assign(&mut self, target: String, value: Vec<Fragment>) {
        if !self.targets.is_empty() {
            self.values.push(Fragment::Text(", ".to_string()));
        }
        self.targets.push(target);
        self.values.extend(value);
    }

    pub(super) fn fragments(self) -> Vec<Fragment> {
        let targets = self.targets.join(", ");
        let mut fragments = vec![
            Fragment::Newline,
            Fragment::Text(format!("({targets}) = (")),
        ];
        fragments.extend(self.values);
        fragments.push(Fragment::Text(");".to_string()));
        fragments
    }
}
