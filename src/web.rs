//! Single-threaded browser adapter. Build in chunks to keep the UI responsive.
use super::Index;
use std::cell::RefCell;

struct Lab {
    index: Index<32>,
    state: u64,
    truth: Vec<usize>,
    hits: Vec<usize>,
}
thread_local! {
 static LAB:RefCell<Lab>=RefCell::new(Lab{index:Index::new(12),state:42,truth:vec![],hits:vec![]});
}
#[no_mangle]
pub extern "C" fn build(count: usize) {
    LAB.with_borrow_mut(|lab| {
        for _ in 0..count {
            lab.index.insert(super::vector(&mut lab.state));
        }
    })
}
#[no_mangle]
pub extern "C" fn search(number: usize, ef: usize) -> usize {
    LAB.with_borrow_mut(|lab| {
        let mut state = lab.state;
        let mut q = super::vector(&mut state);
        for _ in 0..number {
            q = super::vector(&mut state);
        }
        lab.truth = lab.index.exact(&q, 10);
        let result = lab.index.search(&q, 10, ef);
        lab.hits = result.ids;
        result.distances_evaluated
    })
}
#[no_mangle]
pub extern "C" fn item(exact: bool, rank: usize) -> usize {
    LAB.with_borrow(|lab| {
        if exact {
            lab.truth[rank]
        } else {
            lab.hits[rank]
        }
    })
}
