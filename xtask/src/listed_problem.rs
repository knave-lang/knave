use std::fmt::Display;

pub struct ListedProblem;

impl ListedProblem {
    pub fn of(heading: &str, items: impl Iterator<Item = impl Display>) -> Option<String> {
        let list: String = items.map(|item| format!("\n- {item}")).collect();
        (!list.is_empty()).then(|| format!("{heading}{list}"))
    }
}
