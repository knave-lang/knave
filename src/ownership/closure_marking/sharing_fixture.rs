use crate::ownership::OwnershipChecker;
use crate::ownership::lambda_source::LambdaSource;
use crate::types::{CaptureMode, InstantiationReport, TypedExpr, TypedExprKind};

pub struct SharingFixture;

impl SharingFixture {
    const DECLARATIONS: &str = r#"
        (deftype (thunk result) (rust "impl Fn() -> {0}"))
        (def delay (rust "{0}" (where (a) (fn ((fn () a)) (thunk a)))))
        (def run-once (rust "{{ let value = {0}(); move || value }}" (where (a) (fn ((fn () a)) (thunk a)))))
        (def matched (rust "match {0} {{ work => work }}" (where (a) (fn ((fn () a)) (thunk a)))))
        (def cloned (rust "{0}.clone()" (where (a) (fn ((fn () a)) (thunk a)))))
        (def inside (rust "move || {0}()" (where (a) (fn ((fn () a)) (thunk a)))))
        (def in-a-loop (rust "{{ let mut kept = None; for _ in 0..2 {{ kept = Some({0}()); }} let value = kept.unwrap(); move || value }}" (where (a) (fn ((fn () a)) (thunk a)))))
        (def matched-pair (rust "match {0} {{ (work, _) => work }}" (where (a) (fn ((pair (fn () a) int)) (thunk a)))))
        (def passed-on (rust "{0} as _" (where (a) (fn ((thunk a)) (thunk a)))))
        (def run-once-kind (rust "{{ let value = {0}(); move || value }}" (where (a) (fn ((fn-once () a)) (thunk a)))))
        (def called (rust "{0}()" (fn ((ref (fn () int))) int)))
        (def bound-and-called (rust "{{ let work = {0}; work() }}" (fn ((ref (fn () int))) int)))
        (def count-up (rust "{0}" (where (a) (fn ((fn-mut () a)) (thunk a)))))
        (def force (rust "{0}()" (where (a) (fn ((thunk a)) a))))
        (def peek (rust "{0}()" (where (a) (fn ((ref (thunk a))) a))))
        (def beside (rust "{1}" (where (a) (fn ((ref str) (fn () a)) (thunk a)))))
        (defstruct car :make string :year int)
        (defstruct (labeled first-part second-part) :label first-part :value second-part)
        (defstruct sign :make string :year int)
        (impl destructor sign (drop (self) (println "drop sign")))
        (defstruct tag :view (ref str))
        (impl destructor tag (drop (self) (println "drop tag")))
        (def beside-any (rust "{{ {0}; {1} }}" (where (a) (fn (int (fn () a)) (thunk a)))))
        (def around (rust "{0}" (where (a) (fn ((thunk a) (ref str)) (thunk a)))))
        (deftype (cell item) (rust "std::cell::RefCell<{0}>"))
        (deftype (guard item) (rust "std::cell::Ref<'_, {0}>"))
        (def new-cell (rust "std::cell::RefCell::new({0})" (where (a) (fn (a) (cell a)))))
        (def look (rust "{0}.borrow()" (where (a) (fn ((ref (cell a))) (guard a)))))
        (def read (rust "*{0}.borrow()" (fn ((ref (cell int))) int)))
        (def stash (rust "{0}.borrow_mut().push({1})" (fn ((ref (cell (vec (ref str)))) (ref str)) unit)))
        (def both-sizes (rust "({0}.len() + {1}.len()) as i64" (fn ((ref (vec (ref str))) (ref str)) int)))
        (defstruct glimpse :view (ref str))
        (defstruct flag :view (ref str) :year int)
        (defstruct counter :count (mut int))
        (impl destructor counter (drop (self) (println "drop counter")))
        (defn add-view! (views view) (push! views view))
        (defstruct plot :count (cell int) :year int)
        (defstruct holding-a-guard :guard (guard int))
        (defenum maybe-guard (held (guard int)) not-held)
        (defenum chain (link int (box chain)) done)
        (defn size-of-tag ((tag (ref tag))) (len (:view tag)))
        (defn size-of-glimpse ((glimpse (ref glimpse))) (len (:view glimpse)))
        (defn add-size! (sizes text) (push! sizes (len text)))
        (defn guarding ((number (ref (cell int)))) (->holding-a-guard :guard (look number)))
        (defn count-guards ((held (ref holding-a-guard))) 1)
        (defn maybe-guarding ((number (ref (cell int)))) (maybe-guard/held (look number)))
        (defn chain-of ((number (ref (cell int)))) (chain/link (read number) (box chain/done)))
        (deftype (sink item) (rust "impl Fn({0}) -> usize"))
        (def collecting (rust "{{ let kept = std::cell::RefCell::new(Vec::new()); move |item| {{ kept.borrow_mut().push(item); kept.borrow().len() }} }}" (where (a) (fn () (sink a)))))
        (def send (rust "{0}({1}) as i64" (where (a) (fn ((ref (sink a)) a) int))))
        (deftrait shown (show (fn ((ref self)) int)))
        (impl shown glimpse (show (self) (len (:view self))))
        (def measured-by (rust "{0}({1})" (fn ((ref (fn ((ref str)) int)) (ref str)) int)))
        (def gone (rust "drop({0})" (where (a) (fn (a) unit))))
        (defstruct noted :view (ref str) :note string)
        (impl destructor noted (drop (self) (println "drop noted")))
        (defstruct noted-numbers :tag noted :numbers (vec int))
        (defenum noted-parts (both noted noted))
        (defn called-by (work) (work))
        (defn same (work) work)
        (defn use-once ((work (fn-once () (thunk int)))) (work))
        (defn use-freely ((work (fn () (thunk int)))) (work))
        (defn dispose (value) (gone value))
        (defn text-of ((text (ref string))) (as-str text))
        (defn length-of ((text (ref string))) (len text))
        (defn read-cell ((number (ref (cell int)))) (read number))
        (def lend (rust "&*{0}.borrow()" (where ('a) (fn ((ref 'a (cell int))) (ref 'a int)))))
        (defn measuring (name) (delay (fn () (len name))))
        (defn measured (name) (fn () (len name)))"#;

    pub fn moves(parameters: &str, body: &str) -> Vec<bool> {
        let declarations = Self::DECLARATIONS;
        let mut source = LambdaSource::new(&format!(
            "{declarations}\n(defn make ({parameters}) {body})\n(defn main () (println 1))"
        ));
        OwnershipChecker::waived(source.program_mut(), &InstantiationReport::default());
        let mut moves = Vec::new();
        for expr in source.function("make").body.expressions() {
            Self::collect_moves(expr, &mut moves);
        }
        moves
    }

    fn collect_moves(expr: &TypedExpr, moves: &mut Vec<bool>) {
        if let TypedExprKind::Fn(closure) = &expr.kind {
            moves.push(closure.facts.capture_mode == CaptureMode::ByMove);
        }
        for child in expr.children() {
            Self::collect_moves(child, moves);
        }
    }
}
