use std::cell::RefCell;
use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::declared_parts::{DeclaredPart, DeclaredParts};
use super::depth_set::DepthSet;
use super::lent_lifetimes::LentLifetimes;
use super::lent_positions::LentPositions;
use super::loan_depth::LoanDepth;
use super::loan_layer::LoanLayer;
use super::loan_shape::{DeclaredShape, LoanShape, ReferenceLoan};
use super::shape_id::ShapeId;
use crate::types::{Type, TypedProgram};

pub struct LoanShapes<'p> {
    program: &'p TypedProgram,
    layers: RefCell<FxHashMap<Rc<LoanShape>, LoanLayer>>,
    shapes: RefCell<Vec<Rc<LoanShape>>>,
}

impl<'p> LoanShapes<'p> {
    const DEEPEST_NESTING: usize = 24;

    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            layers: RefCell::default(),
            shapes: RefCell::default(),
        }
    }

    pub fn parts(&self) -> DeclaredParts<'p> {
        DeclaredParts::new(self.program)
    }

    pub fn of_type(&self, ty: &Type, lent: &LentPositions) -> LoanShape {
        match ty {
            Type::Ref(lifetime, inner) | Type::Mut(lifetime, inner) => {
                LoanShape::reference(lent.reference(*lifetime), self.of_type(inner, lent))
            }
            Type::Generic(generic) => lent.generic(*generic),
            Type::Named(named, arguments) => {
                let arguments = arguments
                    .iter()
                    .map(|argument| self.of_type(argument, lent))
                    .collect();
                if self.parts().type_parameters(*named).is_none() {
                    return LoanShape::contained(arguments);
                }
                let lent = if self.parts().hides_a_lifetime(*named) {
                    lent.hidden()
                } else {
                    LentLifetimes::None
                };
                LoanShape::declared(DeclaredShape {
                    owner: *named,
                    lent,
                    arguments,
                })
            }
            _ => LoanShape::Free,
        }
    }

    pub fn of_part(&self, part: DeclaredPart<'p>, owner: &DeclaredShape) -> LoanShape {
        let parameters = self.parts().type_parameters(part.owner).unwrap_or_default();
        let generics = parameters
            .iter()
            .map(|parameter| parameter.id)
            .zip(owner.arguments.iter().cloned());
        let elided = self.parts().elided_lifetime(part.owner);
        let lent = LentPositions::of_lifetimes(owner.lent, elided).with_generics(generics);
        self.of_type(part.ty, &lent)
    }

    pub fn shape_of(&self, layer: LoanLayer) -> Option<Rc<LoanShape>> {
        let shape = layer.shape()?;
        Some(Rc::clone(&self.shapes.borrow()[shape.index()]))
    }

    pub fn located(&self, layer: LoanLayer, ty: &Type) -> Option<Vec<LoanShape>> {
        if let Some(shape) = self.shape_of(layer) {
            return Some(vec![shape.as_ref().clone().shifted(layer.offset())?]);
        }
        layer
            .depths()
            .depths()
            .map(|depth| self.lent_at(depth, ty))
            .collect()
    }

    fn lent_at(&self, depth: LoanDepth, ty: &Type) -> Option<LoanShape> {
        match ty {
            Type::Ref(..) | Type::Mut(..) if depth == LoanDepth::TOP => {
                Some(LoanShape::reference(ReferenceLoan::Lent, LoanShape::Free))
            }
            Type::Ref(_, inner) | Type::Mut(_, inner) => {
                let referent = self.lent_at(depth.shifted(-1)?, inner)?;
                Some(LoanShape::reference(ReferenceLoan::Free, referent))
            }
            Type::Named(named, arguments) if self.parts().type_parameters(*named).is_none() => {
                let parts: Vec<Option<LoanShape>> = arguments
                    .iter()
                    .map(|argument| self.lent_at(depth, argument))
                    .collect();
                parts.iter().any(Option::is_some).then(|| {
                    LoanShape::contained(
                        parts
                            .into_iter()
                            .map(|part| part.unwrap_or(LoanShape::Free))
                            .collect(),
                    )
                })
            }
            _ => None,
        }
    }

    pub fn layer_of(&self, shape: LoanShape) -> Option<LoanLayer> {
        if let Some(known) = self.layers.borrow().get(&shape) {
            return Some(*known);
        }
        let depths = self.depths_of(&shape);
        if depths.is_empty() {
            return None;
        }
        if shape.nesting() > Self::DEEPEST_NESTING {
            return Some(LoanLayer::from(depths));
        }
        Some(self.remembered(Rc::new(shape), depths))
    }

    fn remembered(&self, shape: Rc<LoanShape>, depths: DepthSet) -> LoanLayer {
        let mut shapes = self.shapes.borrow_mut();
        let layer = LoanLayer::shaped(ShapeId::at(shapes.len()), depths);
        shapes.push(Rc::clone(&shape));
        self.layers.borrow_mut().insert(shape, layer);
        layer
    }

    fn depths_of(&self, shape: &LoanShape) -> DepthSet {
        ShapeDepths {
            shapes: self,
            visited: FxHashSet::default(),
        }
        .within(shape, LoanDepth::TOP)
    }
}

struct ShapeDepths<'s, 'p> {
    shapes: &'s LoanShapes<'p>,
    visited: FxHashSet<(DeclaredShape, LoanDepth)>,
}

impl ShapeDepths<'_, '_> {
    const MOST_VISITED: usize = 1024;

    fn within(&mut self, shape: &LoanShape, depth: LoanDepth) -> DepthSet {
        match shape {
            LoanShape::Free => DepthSet::default(),
            LoanShape::Reference(loan, referent) => {
                let own = match loan {
                    ReferenceLoan::Lent => DepthSet::from(depth),
                    ReferenceLoan::Free => DepthSet::default(),
                };
                let beneath = depth.shifted(1).unwrap_or(LoanDepth::DEEPEST);
                own.union(self.within(referent, beneath))
            }
            LoanShape::Contained(parts) => self.within_each(parts, depth),
            LoanShape::Declared(shape) => self.within_declared(shape, depth),
        }
    }

    fn within_each(&mut self, shapes: &[LoanShape], depth: LoanDepth) -> DepthSet {
        shapes
            .iter()
            .map(|shape| self.within(shape, depth))
            .fold(DepthSet::default(), DepthSet::union)
    }

    fn within_declared(&mut self, shape: &DeclaredShape, depth: LoanDepth) -> DepthSet {
        if self.visited.len() >= Self::MOST_VISITED {
            return DepthSet::at_or_beneath(depth);
        }
        if !self.visited.insert((shape.clone(), depth)) {
            return DepthSet::default();
        }
        let parts: Vec<LoanShape> = self
            .shapes
            .parts()
            .of_owner(shape.owner)
            .into_iter()
            .map(|part| self.shapes.of_part(part, shape))
            .collect();
        self.within_each(&parts, depth)
    }
}

#[cfg(test)]
mod tests {
    use super::LoanShapes;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::lent_lifetimes::LentLifetimes;
    use crate::ownership::loans::lent_positions::LentPositions;
    use crate::ownership::loans::loan_depth::LoanDepth;
    use crate::types::Lifetime;

    struct ShapesFixture {
        source: LambdaSource,
    }

    impl ShapesFixture {
        fn new() -> Self {
            Self {
                source: LambdaSource::new(
                    "(struct view (text (ref str)))\n(defn main ()\n  (local v (new view (text \"a\")))\n  (println (:text v)))",
                ),
            }
        }

        fn depths_of_a_view_lent_at_every_lifetime(&self) -> Vec<LoanDepth> {
            let shapes = LoanShapes::new(self.source.program());
            let every = LentPositions::of_lifetimes(LentLifetimes::Every, Lifetime::Elided);
            let shape = shapes.of_type(&self.source.binder("v").ty, &every);
            shapes
                .layer_of(shape)
                .into_iter()
                .flat_map(|layer| layer.depths().depths().collect::<Vec<_>>())
                .collect()
        }
    }

    #[test]
    fn a_loan_in_a_declared_type_lies_only_where_a_field_holds_a_reference() {
        let fixture = ShapesFixture::new();
        assert_eq!(
            fixture.depths_of_a_view_lent_at_every_lifetime(),
            [LoanDepth::TOP]
        );
    }
}
