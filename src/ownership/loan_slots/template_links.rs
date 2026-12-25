use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::slot_links::SlotLinks;
use crate::types::Type;

type LinksByType = Vec<(Type, Rc<SlotLinks>)>;

#[derive(Default)]
pub struct TemplateLinks {
    by_parameter: RefCell<FxHashMap<(Rc<str>, usize), LinksByType>>,
}

impl TemplateLinks {
    pub fn remembered(
        &self,
        parameter: (Rc<str>, usize),
        function: &Type,
        find: impl FnOnce() -> SlotLinks,
    ) -> Rc<SlotLinks> {
        let mut by_parameter = self.by_parameter.borrow_mut();
        let known = by_parameter.entry(parameter).or_default();
        if let Some((_, links)) = known.iter().find(|(ty, _)| ty == function) {
            return Rc::clone(links);
        }
        let links = Rc::new(find());
        known.push((function.clone(), Rc::clone(&links)));
        links
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::TemplateLinks;
    use crate::core::PrimitiveType;
    use crate::ownership::loan_slots::SlotLinks;
    use crate::types::Type;

    #[test]
    fn a_template_keeps_its_links_apart_for_each_type_and_position() {
        let templates = TemplateLinks::default();
        let text: Rc<str> = Rc::from("{0}");
        let [first, second] = [PrimitiveType::Str, PrimitiveType::Bool].map(Type::Primitive);
        let empty = SlotLinks::default;
        let whole = SlotLinks::everywhere;
        let read = |position, ty, find: fn() -> SlotLinks| {
            (*templates.remembered((Rc::clone(&text), position), ty, find)).clone()
        };
        assert_eq!(read(0, &first, empty), empty());
        assert_eq!(read(0, &first, whole), empty());
        assert_eq!(read(0, &second, whole), whole());
        assert_eq!(read(1, &first, whole), whole());
    }
}
