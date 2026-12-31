use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

thread_local! {
    static COUNTS: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
}
struct CountingAllocator;
fn record(size: usize) {
    let _ = COUNTS.try_with(|counts| {
        if let Some((calls, bytes)) = counts.get() {
            counts.set(Some((calls + 1, bytes + size)));
        }
    });
}
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record(layout.size());
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        record(size);
        unsafe { System.realloc(pointer, layout, size) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}
#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;
fn measure<T>(work: impl FnOnce() -> T) -> (T, (usize, usize)) {
    COUNTS.with(|counts| counts.set(Some((0, 0))));
    let value = work();
    let counts = COUNTS.with(|counts| counts.replace(None).unwrap());
    (value, counts)
}

use potoo_karel_interpreter::{World, execute, parse};
#[test]
fn validating_branches_does_not_copy_initialized_locals() {
    let mut source = String::from("class Test extends Karel { public void run() {\n");
    for i in 0..500 {
        source.push_str(&format!("int value{i} = 1;\n"));
    }
    for _ in 0..500 {
        source.push_str("if (true) { }\n");
    }
    source.push_str("} }");
    let program = parse(&source).unwrap();
    let mut world = World::new(1, 1).unwrap();
    let (result, counts) = measure(|| execute(&program, &mut world));
    result.unwrap();
    eprintln!("Karel validation and execution: {counts:?}");
    assert!(counts.0 < 10_000, "validation allocated {} times", counts.0);
}
