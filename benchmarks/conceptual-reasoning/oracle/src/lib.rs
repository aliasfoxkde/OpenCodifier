//! Benchmark-only independent oracle for the conceptual-reasoning experiment.
//!
//! This crate is deliberately outside the production workspace and has no
//! dependency on `opencodifier-core`, `opencodifier-engine` or
//! `opencodifier-itemgen`. It owns its latent-world types, its reference
//! semantics and its renderer, so benchmark gold labels cannot be derived
//! from the system under test.

pub mod eval;
pub mod corpus;
pub mod render;
pub mod rng;
pub mod world;
