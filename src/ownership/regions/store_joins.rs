use std::cell::OnceCell;

use rustc_hash::{FxHashMap, FxHashSet};

use super::body_flows::BodyFlows;
use super::nested_aliases::NestedAliases;
use super::received_values::ReceivedValues;
use super::region_rules::RegionRules;
use super::restored_place::RestoredPlace;
use super::store_sites::StoreSite;
use super::storing_types::StoringTypes;
use crate::core::BindingId;
use crate::types::{StoreTargets, StoredFlows, Type, TypedLambda};

pub(super) struct StoreJoins<'r, 'e> {
    rules: &'r dyn RegionRules,
    lambda: &'e TypedLambda,
    body: BodyFlows<'r>,
    received: OnceCell<ReceivedValues<'r, 'e>>,
}

impl<'r, 'e> StoreJoins<'r, 'e> {
    pub(super) fn at(
        rules: &'r dyn RegionRules,
        lambda: &'e TypedLambda,
        sites: &[StoreSite],
    ) -> StoredFlows {
        let mut body = BodyFlows::new(rules, lambda, None);
        NestedAliases::collected_by(&mut body).block(&lambda.body);
        let mut joins = Self {
            rules,
            lambda,
            body,
            received: OnceCell::new(),
        };
        let mut stored = StoredFlows::default();
        for site in sites {
            stored.extend(joins.joined_by(site));
        }
        stored
    }

    fn joined_by(&mut self, site: &StoreSite) -> StoredFlows {
        let sources = self.body.bound(site.value);
        if sources.is_empty() {
            return StoredFlows::default();
        }
        let targets = self.body.bound(site.target.expr());
        match site.target.expr().field_place() {
            Some(place) if !self.reaches_the_caller(place.root_type) => {
                self.kept_in_the_function(site, sources, targets.get(&place.root).copied())
            }
            _ if targets.is_empty() => Self::tied(site, sources, FxHashMap::default()),
            _ => self.stored_in_each(site, &sources, targets),
        }
    }

    fn reaches_the_caller(&self, changed: &Type) -> bool {
        StoringTypes::new(self.rules).include(changed)
    }

    fn kept_in_the_function(
        &self,
        site: &StoreSite,
        mut sources: FxHashSet<BindingId>,
        changed_parameter: Option<BindingId>,
    ) -> StoredFlows {
        match changed_parameter {
            Some(parameter) if Self::is_alone_in(&sources, parameter) => {
                self.put_back(site, parameter)
            }
            _ => {
                sources.extend(changed_parameter);
                Self::tied(site, sources, FxHashMap::default())
            }
        }
    }

    fn is_alone_in(sources: &FxHashSet<BindingId>, parameter: BindingId) -> bool {
        sources.iter().all(|source| *source == parameter)
    }

    fn stored_in_each(
        &self,
        site: &StoreSite,
        sources: &FxHashSet<BindingId>,
        targets: FxHashSet<BindingId>,
    ) -> StoredFlows {
        let mut stored = StoredFlows::default();
        for target in targets {
            stored.extend(if Self::is_alone_in(sources, target) {
                self.put_back(site, target)
            } else {
                let mut others = sources.clone();
                others.remove(&target);
                let crossed = site.target.crossed_from(target);
                Self::tied(site, others, FxHashMap::from_iter([(target, crossed)]))
            });
        }
        stored
    }

    fn tied(
        site: &StoreSite,
        sources: FxHashSet<BindingId>,
        targets: FxHashMap<BindingId, usize>,
    ) -> StoredFlows {
        let (looked_up_keys, values) =
            (sources.into_iter()).partition(|source| site.looked_up_through == Some(*source));
        StoredFlows::new(values, looked_up_keys, StoreTargets::tied(targets))
    }

    fn put_back(&self, site: &StoreSite, parameter: BindingId) -> StoredFlows {
        if !self.holds_several_lifetimes(parameter)
            || (self.is_restored_at(site) && !self.flows_to_result(parameter))
        {
            return StoredFlows::default();
        }
        let crossed = site.target.crossed_from(parameter);
        StoredFlows::new(
            FxHashSet::default(),
            FxHashSet::default(),
            StoreTargets::of_one_rearranged(parameter, crossed),
        )
    }

    fn holds_several_lifetimes(&self, parameter: BindingId) -> bool {
        (self.lambda.params.iter())
            .find(|param| param.binding == parameter)
            .is_some_and(|param| self.rules.program().borrow_lifetimes(param.ty.referent()) > 1)
    }

    fn flows_to_result(&self, parameter: BindingId) -> bool {
        BodyFlows::of(self.rules, self.lambda, None)
            .flows
            .contains(&parameter)
    }

    fn is_restored_at(&self, site: &StoreSite) -> bool {
        let received = (self.received)
            .get_or_init(|| ReceivedValues::in_body_of(self.rules.program(), self.lambda));
        RestoredPlace::of(&site.target, self.rules, received)
            .is_some_and(|place| place.is_restored_by(site.value))
    }
}

#[cfg(test)]
mod tests {
    use super::super::checked_program::CheckedProgram;
    use crate::types::ParameterRole;

    struct ChangedPlace {
        ty: &'static str,
        value: &'static str,
    }

    impl ChangedPlace {
        const DECLARATIONS: &str = "
            (defstruct (tin a b) :item a :other b)
            (defenum (duo a b) (both a b) neither)
            (defn same (x) x)
            (defn literal () (pair \"u\" \"v\"))";

        const PAIR: Self = Self {
            ty: "(mut (pair (ref str) (ref str)))",
            value: "(pair \"a\" \"b\")",
        };

        const TIN: Self = Self {
            ty: "(mut (tin (option (ref str)) (option (ref str))))",
            value: "(->tin (some \"a\") (some \"b\"))",
        };

        const DUO: Self = Self {
            ty: "(mut (duo (ref str) (ref str)))",
            value: "(duo/both \"a\" \"b\")",
        };

        const TEXT: Self = Self {
            ty: "(mut (option (ref str)))",
            value: "(some \"a\")",
        };

        fn is_rearranged_by(&self, body: &str) -> bool {
            let Self { ty, value } = self;
            let checked = CheckedProgram::of(&format!(
                "{}
                (defn go! ((p {ty})) {body})
                (defn main ()
                  (prn (same 1))
                  (let (m {value}) (go! m) (prn (:item (->tin 1 2))) (prn (duo/both 1 2))))",
                Self::DECLARATIONS
            ));
            let go = checked.lambda("go!");
            !(checked.program().ownership.regions)
                .of(ParameterRole::Rearranged, go)
                .is_empty()
        }

        fn assert_restored_by(&self, bodies: &[&str]) {
            for body in bodies {
                assert!(!self.is_rearranged_by(body), "{body}");
            }
        }

        fn assert_rearranged_by(&self, bodies: &[&str]) {
            for body in bodies {
                assert!(self.is_rearranged_by(body), "{body}");
            }
        }
    }

    #[test]
    fn a_whole_value_put_back_rearranges_nothing() {
        ChangedPlace::PAIR.assert_restored_by(&[
            "(set! p (deref p))",
            "(let (x (clone p)) (set! p x))",
            "(let (x (deref p)) (set! x (deref p)) (set! p x))",
            "(let (x (same (deref p))) (set! p x))",
            "(let (x (deref p)) (set! p (if (= 1 1) x (deref p))))",
            "(loop (x (deref p) n 1) (if (> n 0) (recur x (- n 1)) (set! p x)))",
            "((fn () (let (x (deref p)) (set! p x))))",
        ]);
    }

    #[test]
    fn parts_put_back_in_their_places_rearrange_nothing() {
        ChangedPlace::PAIR.assert_restored_by(&[
            "(set! p (pair (first p) (second p)))",
            "(set! p (pair \"u\" (second p)))",
            "(let (x (deref p)) (match x ((pair a b) (set! p (pair a b)))))",
        ]);
        ChangedPlace::TIN.assert_restored_by(&[
            "(let (x (:other p)) (set! (:other p) none) (set! (:other p) x))",
            "(let (x (deref p)) (set! p (->tin (:item x) (:other x))))",
            "(let (x (deref p)) (match x ((tin a b) (set! p (->tin a b)))))",
            "(let (x (deref p)) (set! p (assoc x :item (:item x))))",
            "(let (x (:item p)) (match x ((some t) (set! (:item p) (some t))) (none (do))))",
            "(set! p (->tin :item (:item p) :other (:other p)))",
        ]);
        ChangedPlace::DUO.assert_restored_by(&[
            "(let (x (deref p)) (match x ((both a b) (set! p (duo/both a b))) (_ (do))))",
        ]);
    }

    #[test]
    fn a_part_put_back_through_another_name_rearranges_nothing() {
        ChangedPlace::TIN.assert_restored_by(&[
            "(let (x (:item p) other-name p) (set! (:item other-name) x))",
            "(let (x (:item p) other-name (mut p)) (set! (:item other-name) x))",
        ]);
    }

    #[test]
    fn a_value_of_literals_rearranges_nothing() {
        ChangedPlace::PAIR.assert_restored_by(&[
            "(set! p (literal))",
            "(set! p (if (= 1 1) (literal) (deref p)))",
        ]);
        ChangedPlace::TIN.assert_restored_by(&[
            "(let (x (->tin none none)) (set! (:item x) (some \"u\")) (set! p x))",
        ]);
    }

    #[test]
    fn a_part_put_in_the_place_of_another_rearranges_the_parameter() {
        ChangedPlace::PAIR.assert_rearranged_by(&[
            "(let (x (deref p)) (match x ((pair a b) (set! p (pair b a)))))",
            "(set! p (pair (second p) (first p)))",
            "(set! p (pair (first p) (first p)))",
            "(set! p (if (= 1 1) (deref p) (pair (second p) (first p))))",
            "(let (x (deref p)) (set! x (pair \"u\" (first x))) (set! p x))",
        ]);
        ChangedPlace::TIN.assert_rearranged_by(&[
            "(let (x (:other p)) (set! (:item p) x))",
            "(let (x (deref p)) (set! (:item x) (:other x)) (set! p x))",
            "(let (x (deref p)) (set! p (assoc x :item (:other x))))",
            "(let (x (:other p)) (match x ((some t) (set! (:item p) (some t))) (none (do))))",
            "(set! p (->tin :item (:item p) :other (:item p)))",
            "(let (x (->tin (:other p) (:item p))) (set! p (assoc x :item (:item p))))",
        ]);
        ChangedPlace::DUO.assert_rearranged_by(&[
            "(let (x (deref p)) (match x ((both a b) (set! p (duo/both a a))) (_ (do))))",
        ]);
    }

    #[test]
    fn a_part_put_in_another_place_of_one_lifetime_rearranges_nothing() {
        ChangedPlace::TEXT.assert_restored_by(&[
            "(let (x (deref p)) (match x ((some t) (set! p (some t))) (none (do))))",
        ]);
    }

    #[test]
    fn a_value_put_back_in_a_returned_parameter_ties_its_parts() {
        assert!(ChangedPlace::PAIR.is_rearranged_by("(let (x (deref p)) (set! p x)) (deref p)"));
    }
}
