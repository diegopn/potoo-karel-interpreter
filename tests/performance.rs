use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use potoo_karel_interpreter::{Direction, World, execute, parse};

struct CountingAllocator;

static TRACK_ALLOCATIONS: AtomicBool = AtomicBool::new(false);
static ALLOCATION_COUNT: AtomicUsize = AtomicUsize::new(0);

// SAFETY: all allocation operations are forwarded unchanged to the system allocator.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count_allocation();
        // SAFETY: the layout is forwarded to the allocator that owns this allocation.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count_allocation();
        // SAFETY: the layout is forwarded to the allocator that owns this allocation.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        // SAFETY: the pointer and layout came from the system allocator through this wrapper.
        unsafe { System.dealloc(pointer, layout) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count_allocation();
        // SAFETY: the pointer and layout came from the system allocator through this wrapper.
        unsafe { System.realloc(pointer, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn count_allocation() {
    if TRACK_ALLOCATIONS.load(Ordering::Relaxed) {
        ALLOCATION_COUNT.fetch_add(1, Ordering::Relaxed);
    }
}

#[test]
fn repeated_empty_method_calls_keep_runtime_allocations_bounded() {
    let program = parse(
        "public class MethodLoop extends Karel {\n\
            private void rotate() { turnLeft(); }\n\
            public void run() {\n\
                for (int i = 0; i < 20000; i++) { rotate(); }\n\
            }\n\
        }",
    )
    .expect("method-call allocation probe should parse");
    let mut world = World::new(1, 1).expect("allocation probe world should initialize");
    ALLOCATION_COUNT.store(0, Ordering::Relaxed);
    TRACK_ALLOCATIONS.store(true, Ordering::Relaxed);
    let result = execute(&program, &mut world);
    TRACK_ALLOCATIONS.store(false, Ordering::Relaxed);

    result.expect("method-call allocation probe should execute");
    assert_eq!(world.direction(), Direction::East);
    let allocations = ALLOCATION_COUNT.load(Ordering::Relaxed);
    assert!(
        allocations < 100,
        "20,000 calls to a method without parameters or locals allocated {allocations} times"
    );

    let source = "class Markers extends SuperKarel { public void run() { for(int i=0;i<10000;i++){paintCorner(RED);if(cornerColorIs(RED)){putBeeper();pickBeeper();}paintCorner(NO_COLOR);} } }";
    let program = parse(source).unwrap();
    let mut world = World::new(1, 1).unwrap();
    ALLOCATION_COUNT.store(0, Ordering::Relaxed);
    TRACK_ALLOCATIONS.store(true, Ordering::Relaxed);
    let result = execute(&program, &mut world);
    TRACK_ALLOCATIONS.store(false, Ordering::Relaxed);
    result.unwrap();
    assert_eq!(world.beepers_at(world.robot_position()), 0);
    assert_eq!(world.color_at(world.robot_position()), None);
    let allocations = ALLOCATION_COUNT.load(Ordering::Relaxed);
    assert!(
        allocations < 100,
        "repeated marker operations allocated {allocations} times"
    );

    let source = format!(
        "class Parse extends Karel {{ public void run() {{ {} }} }}",
        "turnLeft();\n".repeat(10000)
    );
    ALLOCATION_COUNT.store(0, Ordering::Relaxed);
    TRACK_ALLOCATIONS.store(true, Ordering::Relaxed);
    let parsed = parse(&source);
    TRACK_ALLOCATIONS.store(false, Ordering::Relaxed);
    parsed.unwrap();
    let allocations = ALLOCATION_COUNT.load(Ordering::Relaxed);
    assert!(
        allocations < 85_000,
        "parsing repeated calls allocated {allocations} times"
    );
}
