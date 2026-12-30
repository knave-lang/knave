use crate::ownership::text::retyping::decided_text::DecidedText;
use crate::types::Type;

#[derive(Default)]
pub struct SharedText {
    settled: Vec<(Type, Type)>,
}

impl SharedText {
    pub fn between(checked: &[Type], settled: &[Type]) -> Self {
        let mut shared = Self::default();
        (checked.iter().zip(settled))
            .filter(|(checked, _)| DecidedText::of(checked).is_none())
            .for_each(|(checked, settled)| shared.add(checked, settled));
        shared
            .settled
            .sort_by_key(|(checked, _)| std::cmp::Reverse(checked.reference_depth()));
        shared
    }

    fn add(&mut self, checked: &Type, settled: &Type) {
        if DecidedText::of(checked).is_some() {
            let text = (checked.without_written_lifetimes(), settled.clone());
            self.settled.push(text);
            return;
        }
        (checked.parts().into_iter().zip(settled.parts()))
            .for_each(|(checked, settled)| self.add(checked, settled));
    }

    pub fn is_empty(&self) -> bool {
        self.settled.is_empty()
    }

    pub fn held_in(&self, ty: &Type) -> Type {
        match DecidedText::of(ty) {
            Some(_) => self.text_held_in(ty),
            None => ty.map_parts(|part| self.held_in(part)),
        }
    }

    fn text_held_in(&self, ty: &Type) -> Type {
        let bare = ty.without_written_lifetimes();
        (self.settled.iter())
            .find_map(|(checked, settled)| Self::replaced(&bare, (checked, settled)))
            .unwrap_or_else(|| ty.clone())
    }

    fn replaced(ty: &Type, (checked, settled): (&Type, &Type)) -> Option<Type> {
        if ty == checked {
            return Some(settled.clone());
        }
        match ty {
            Type::Ref(lifetime, inner) => {
                let inner = Self::replaced(inner, (checked, settled))?;
                Some(Type::Ref(*lifetime, Box::new(inner)))
            }
            _ => None,
        }
    }
}
