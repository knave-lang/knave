use super::assoc_entry::AssocEntry;
use super::converted_argument::ConvertedArgument;
use super::fragment::{Code, Fragment};

pub(super) struct AssocBlock {
    name: String,
    value: Code,
    entry: AssocEntry,
}

impl AssocBlock {
    pub(super) fn new(name: String, value: Code, entry: AssocEntry) -> Self {
        Self { name, value, entry }
    }

    pub(super) fn changed_through(self, conversion: Option<ConvertedArgument>) -> Code {
        match conversion {
            Some(converted) => self.indexed_by(&converted),
            None => self.inserted(),
        }
    }

    fn inserted(self) -> Code {
        let insert = Fragment::Text(format!("{}.insert(", self.name));
        self.assigned_by(|keys, item| {
            let mut call = vec![insert];
            call.extend(
                keys.into_iter()
                    .next()
                    .into_iter()
                    .flat_map(|key| key.fragments),
            );
            call.push(Fragment::Text(", ".to_string()));
            call.extend(item.fragments);
            call.push(Fragment::Text(");".to_string()));
            call
        })
    }

    fn indexed_by(self, converted: &ConvertedArgument) -> Code {
        let name = Fragment::Text(self.name.clone());
        self.assigned_by(|keys, item| {
            let mut assignment = vec![name];
            for key in keys {
                assignment.push(Fragment::Text("[".to_string()));
                assignment.extend(converted.code(&key).fragments);
                assignment.push(Fragment::Text("]".to_string()));
            }
            assignment.push(Fragment::Text(" = ".to_string()));
            assignment.extend(item.fragments);
            assignment.push(Fragment::Text(";".to_string()));
            assignment
        })
    }

    fn assigned_by(self, assignment: impl FnOnce(Vec<Code>, Code) -> Vec<Fragment>) -> Code {
        let mut inner = vec![
            Fragment::Newline,
            Fragment::Text(format!("let mut {} = ", self.name)),
        ];
        inner.extend(self.value.fragments);
        inner.push(Fragment::Text(";".to_string()));
        inner.push(Fragment::Newline);
        inner.extend(assignment(self.entry.keys, self.entry.item));
        inner.push(Fragment::Newline);
        inner.push(Fragment::Text(self.name));
        Code::block(Fragment::braced(inner))
    }
}
