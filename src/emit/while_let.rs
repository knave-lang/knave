use super::fragment::{Code, Fragment};

pub(super) struct WhileLet {
    pub pattern: Code,
    pub value: Code,
    pub body: Vec<Fragment>,
}

impl WhileLet {
    pub(super) fn fragments(self) -> Vec<Fragment> {
        let mut fragments = vec![Fragment::Text("while let ".to_string())];
        fragments.extend(self.pattern.fragments);
        fragments.push(Fragment::Text(" = ".to_string()));
        fragments.extend(self.value.fragments);
        fragments.push(Fragment::Text(" ".to_string()));
        fragments.extend(Fragment::braced(self.body));
        fragments
    }
}
