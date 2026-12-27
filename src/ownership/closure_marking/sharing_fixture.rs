use crate::ownership::OwnershipChecker;
use crate::ownership::lambda_source::LambdaSource;
use crate::types::{InstantiationReport, TypedExpr, TypedExprKind};

pub struct SharingFixture;

impl SharingFixture {
    const DECLARATIONS: &str = r#"
        (deftype (thunk result) (rust "impl Fn() -> {0}"))
        (def delay (rust "{0}" (where (a) (fn ((fn () a)) (thunk a)))))
        (def count-up (rust "{0}" (where (a) (fn ((fn-mut () a)) (thunk a)))))
        (def force (rust "{0}()" (where (a) (fn ((thunk a)) a))))
        (def peek (rust "{0}()" (where (a) (fn ((ref (thunk a))) a))))
        (def beside (rust "{1}" (where (a) (fn ((ref str) (fn () a)) (thunk a)))))
        (defstruct car :make string :year int)
        (defstruct sign :make string :year int)
        (impl destructor sign (drop (self) (println "drop sign")))
        (defstruct tag :view (ref str))
        (impl destructor tag (drop (self) (println "drop tag")))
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
            moves.push(closure.facts.is_move());
        }
        for child in expr.children() {
            Self::collect_moves(child, moves);
        }
    }
}
