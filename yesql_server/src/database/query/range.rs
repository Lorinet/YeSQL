use std::ops::{Bound, RangeBounds};

#[derive(Debug, Clone, PartialEq)]
pub struct CustomRange<T> {
    start: Bound<T>,
    end: Bound<T>,
}

impl<T> CustomRange<T> {
    pub fn new(start: Bound<T>, end: Bound<T>) -> Self {
        Self { start, end }
    }

    pub fn exclusive_start_inclusive_end(start_val: T, end_val: T) -> Self {
        Self {
            start: Bound::Excluded(start_val),
            end: Bound::Included(end_val),
        }
    }

    pub fn exclusive_start_exclusive_end(start_val: T, end_val: T) -> Self {
        Self {
            start: Bound::Excluded(start_val),
            end: Bound::Excluded(end_val),
        }
    }
}

fn map_bound_ref<T>(bound: &Bound<T>) -> Bound<&T> {
    match bound {
        Bound::Included(x) => Bound::Included(x),
        Bound::Excluded(x) => Bound::Excluded(x),
        Bound::Unbounded => Bound::Unbounded,
    }
}


impl<T: Ord> RangeBounds<T> for CustomRange<T> {
    fn start_bound(&self) -> Bound<&T> {
        map_bound_ref(&self.start)
    }
    fn end_bound(&self) -> Bound<&T> {
        map_bound_ref(&self.end)
    }
}
