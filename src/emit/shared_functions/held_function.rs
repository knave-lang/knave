use super::sources::FunctionSource;

#[derive(Clone)]
pub(super) struct HeldFunction {
    place: Vec<usize>,
    source: FunctionSource,
    form: HeldForm,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HeldForm {
    Item,
    ItemTypedByArguments,
    Pointer,
}

impl From<FunctionSource> for HeldFunction {
    fn from(source: FunctionSource) -> Self {
        let form = match source {
            FunctionSource::ParameterType => HeldForm::Pointer,
            _ => HeldForm::Item,
        };
        Self {
            place: Vec::new(),
            source,
            form,
        }
    }
}

impl HeldFunction {
    pub(super) fn into_pointer(self) -> Self {
        Self {
            form: HeldForm::Pointer,
            ..self
        }
    }

    pub(super) fn typed_by_arguments(self) -> Self {
        match self.form {
            HeldForm::Item => Self {
                form: HeldForm::ItemTypedByArguments,
                ..self
            },
            HeldForm::ItemTypedByArguments | HeldForm::Pointer => self,
        }
    }

    pub(super) fn is_pointer(&self) -> bool {
        self.form == HeldForm::Pointer
    }

    pub(super) fn takes_expected_type(&self) -> bool {
        self.form == HeldForm::Item
    }

    pub(super) fn place(&self) -> &[usize] {
        &self.place
    }

    pub(super) fn moved_to(&self, place: Vec<usize>) -> Self {
        Self {
            place,
            ..self.clone()
        }
    }

    pub(super) fn clashes_with(&self, other: &Self) -> bool {
        self.place == other.place && self.source != other.source
    }
}
