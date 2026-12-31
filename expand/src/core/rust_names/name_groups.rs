#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum NameGroup {
    Code,
    Types,
    TypeArguments { first_name: usize },
    ImportTree,
}

pub(super) struct NameGroups {
    outermost: NameGroup,
    open: Vec<NameGroup>,
}

impl NameGroups {
    pub fn within(outermost: NameGroup) -> Self {
        Self {
            outermost,
            open: Vec::new(),
        }
    }

    pub fn hold_types(&self) -> bool {
        matches!(
            self.innermost(),
            NameGroup::Types | NameGroup::TypeArguments { .. }
        )
    }

    pub fn hold_an_import_tree(&self) -> bool {
        self.innermost() == NameGroup::ImportTree
    }

    pub fn open(&mut self, group: NameGroup) {
        self.open.push(group);
    }

    pub fn open_nested(&mut self) {
        let group = match self.hold_types() {
            true => NameGroup::Types,
            false => NameGroup::Code,
        };
        self.open(group);
    }

    pub fn close_type_arguments(&mut self) -> Option<usize> {
        let NameGroup::TypeArguments { first_name } = self.innermost() else {
            return None;
        };
        self.open.pop();
        Some(first_name)
    }

    pub fn close_delimited(&mut self) {
        while self.close_type_arguments().is_some() {}
        self.open.pop();
    }

    fn innermost(&self) -> NameGroup {
        self.open.last().copied().unwrap_or(self.outermost)
    }
}
