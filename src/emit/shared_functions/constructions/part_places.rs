use crate::emit::shared_functions::function_places::FunctionPlaces;
use crate::types::{GenericId, Type};

pub(in crate::emit) struct PartPlaces {
    open: Vec<OpenPlace>,
    known: Vec<Vec<usize>>,
}

struct OpenPlace {
    generic: usize,
    place: Vec<usize>,
}

impl PartPlaces {
    pub(in crate::emit) fn between(generics: &[GenericId], declared: &Type, actual: &Type) -> Self {
        let mut places = Self {
            open: Vec::new(),
            known: Vec::new(),
        };
        places.collect(generics, (declared, actual), &[]);
        places
    }

    fn collect(&mut self, generics: &[GenericId], types: (&Type, &Type), place: &[usize]) {
        let (declared, actual) = types;
        if !actual.holds_function() {
            return;
        }
        match (declared, actual) {
            (Type::Generic(generic), _) => {
                let position = generics.iter().position(|declared| declared == generic);
                self.open.extend(position.map(|generic| OpenPlace {
                    generic,
                    place: place.to_vec(),
                }));
            }
            (Type::Function(..), Type::Function(..)) => self.known.push(place.to_vec()),
            _ if Self::have_one_shape(declared, actual) => {
                let parts = declared.parts().into_iter().zip(actual.parts());
                for (position, part) in parts.enumerate() {
                    self.collect(generics, part, &[place, &[position]].concat());
                }
            }
            (Type::Ref(_, referent) | Type::Mut(_, referent), _) => {
                self.collect(generics, (referent, actual), place);
            }
            _ => {}
        }
    }

    fn have_one_shape(declared: &Type, actual: &Type) -> bool {
        match (declared, actual) {
            (Type::Named(declared, _), Type::Named(actual, _)) => declared == actual,
            (Type::Ref(..) | Type::Mut(..), Type::Ref(..) | Type::Mut(..)) => true,
            _ => false,
        }
    }

    pub(in crate::emit) fn known(&self) -> &[Vec<usize>] {
        &self.known
    }

    pub(in crate::emit) fn open(&self) -> FunctionPlaces {
        let open = self.open.iter().map(|open| open.place.clone());
        FunctionPlaces::from(open.collect::<Vec<_>>())
    }

    pub(in crate::emit) fn open_generics(&self) -> impl Iterator<Item = Vec<usize>> + '_ {
        self.open.iter().map(|open| vec![open.generic])
    }

    pub(in crate::emit) fn among_generics(&self, place: &[usize]) -> Vec<Vec<usize>> {
        let reached = self.open.iter().filter_map(|open| {
            let inner = place.strip_prefix(open.place.as_slice());
            let covers = open.place.starts_with(place).then_some(&[][..]);
            Some([&[open.generic], inner.or(covers)?].concat())
        });
        reached.collect()
    }

    pub(in crate::emit) fn within_part(&self, place: &[usize]) -> Vec<Vec<usize>> {
        let reached = self.open.iter().filter_map(|open| {
            let inner = place.strip_prefix(&[open.generic])?;
            Some([&open.place, inner].concat())
        });
        reached.collect()
    }
}
