#![forbid(unsafe_code)]

mod implementation {
    use std::{
        collections::{HashMap, HashSet},
        fmt,
        sync::Arc,
    };

    const NONZERO_RANDOM_SEED: u64 = 0x9e37_79b9_7f4a_7c15;

    include!("implementation/world.rs");
    include!("implementation/syntax.rs");
    include!("implementation/runtime.rs");
}

pub use implementation::*;
