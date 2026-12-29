use std::rc::Rc;

#[derive(Clone, PartialEq, Eq, Hash)]
struct HeldPart {
    variant: usize,
    name: Rc<str>,
}

#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub(super) struct PlacePath {
    parts: Vec<HeldPart>,
}

impl PlacePath {
    const ONLY_VARIANT: usize = 0;

    pub(super) fn of_field(name: &Rc<str>) -> Self {
        Self::of_part(Self::ONLY_VARIANT, Rc::clone(name))
    }

    pub(super) fn of_payload(variant: usize, position: usize) -> Self {
        Self::of_part(variant, Rc::from(position.to_string()))
    }

    fn of_part(variant: usize, name: Rc<str>) -> Self {
        Self {
            parts: vec![HeldPart { variant, name }],
        }
    }

    pub(super) fn is_whole(&self) -> bool {
        self.parts.is_empty()
    }

    pub(super) fn join(&self, inner: &Self) -> Self {
        Self {
            parts: [self.parts.as_slice(), &inner.parts].concat(),
        }
    }

    pub(super) fn owner_of(&self, part: &Self) -> Option<Self> {
        let owner = self.parts.strip_suffix(part.parts.as_slice())?;
        Some(Self {
            parts: owner.to_vec(),
        })
    }
}
