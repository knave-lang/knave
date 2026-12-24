use std::iter;

use super::call_site::CallSite;
use super::holdings::{Holdings, OutermostLayer};
use super::loan_rules::LoanRules;
use super::part_placement::PartPlacement;
use super::type_parts::TypeParts;
use super::value_part::ValuePart;
use crate::types::Type;

pub struct OutlivedBorrows<'r> {
    rules: &'r LoanRules<'r>,
}

struct NestedReference {
    layer: usize,
    part: ValuePart,
    layers_beneath: usize,
}

impl<'r> OutlivedBorrows<'r> {
    pub fn new(rules: &'r LoanRules<'r>) -> Self {
        Self { rules }
    }

    pub fn kept_by_an_argument(
        &self,
        site: &CallSite<'_>,
        position: usize,
        held: Holdings,
    ) -> Holdings {
        let argument = &site.arguments()[position].value.ty;
        match site.parameter(position) {
            Some(parameter) if !self.rules.ties().reads_a_field(site.callee()) => {
                self.kept_as(Self::with_most_references(parameter, argument), held)
            }
            _ => held,
        }
    }

    fn with_most_references<'t>(parameter: &'t Type, argument: &'t Type) -> &'t Type {
        if argument.depth_of_references_and_muts() > parameter.depth_of_references_and_muts() {
            argument
        } else {
            parameter
        }
    }

    pub fn kept_as(&self, ty: &Type, held: Holdings) -> Holdings {
        if held == Holdings::default() || !self.nests_told_parts(ty) {
            return held;
        }
        (NestedReference::all_in(ty).iter())
            .map(|reference| reference.outliving(&held))
            .fold(held.clone(), Holdings::merged)
    }

    fn nests_told_parts(&self, ty: &Type) -> bool {
        self.rules.kept_borrows().parts_are_told_apart() && TypeParts::exist_in(ty)
    }
}

impl NestedReference {
    fn all_in(ty: &Type) -> Vec<Self> {
        let mut found = Vec::new();
        Self::collect(&TypeParts::of(ty), 0, &mut found);
        found
    }

    fn collect(parts: &TypeParts<'_>, layer: usize, found: &mut Vec<Self>) -> usize {
        let own = usize::from(parts.ty().is_reference());
        let beneath = (parts.inner().iter())
            .map(|inner| Self::collect(inner, layer + own, found))
            .max()
            .unwrap_or_default();
        if own > 0 {
            found.push(Self {
                layer,
                part: parts.part(),
                layers_beneath: beneath + 1,
            });
        }
        own + beneath
    }

    fn outliving(&self, held: &Holdings) -> Holdings {
        let own = (0..self.layer).fold(held.clone(), |held, _| held.referent());
        let onto_the_reference = PartPlacement::gathering(self.part).into();
        let outlived = self.beneath(&own).moved(&onto_the_reference);
        (0..self.layer).fold(outlived, |outlived, _| outlived.within())
    }

    fn beneath(&self, own: &Holdings) -> Holdings {
        iter::successors(Some(own.referent()), |layer| Some(layer.referent()))
            .take(self.layers_beneath)
            .map(|layer| Holdings::from(OutermostLayer(&layer)))
            .fold(Holdings::default(), Holdings::merged)
    }
}

#[cfg(test)]
mod tests {
    use crate::ownership::loans::loan_source::LoanSource;

    struct PairFixture;

    impl PairFixture {
        fn change_of_y_after(read: &str) -> String {
            let text = format!(
                "(defn main ()\n  (local x (str \"a\"))\n  (local y (str \"b\"))\n  (local w (pair 7 (ref y)))\n  (local v (vec w))\n  (local r {read})\n  (set! y (str \"c\"))\n  (println r x))"
            );
            LoanSource::new(&text).line_of("change `y`")
        }
    }

    #[test]
    fn a_borrow_into_what_a_call_lent_keeps_the_other_part() {
        let line = PairFixture::change_of_y_after("(ref (first (at v 0)))");
        assert!(line.contains("held by `r`"), "{line}");
    }

    #[test]
    fn a_borrow_through_a_written_dereference_keeps_the_other_part() {
        let line = PairFixture::change_of_y_after("(ref (first (deref (at v 0))))");
        assert!(line.contains("held by `r`"), "{line}");
    }
}
