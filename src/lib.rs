//! TinyLogic's structurally neutral propositional kernel with classical
//! Boolean scalar/bit-parallel and generic finite truth-functional evaluation.
//!
//! Parsing and compilation are intentionally independent from evaluation, so
//! one syntax tree and compiled program can be interpreted by several semantic
//! backends without rewriting or recompilation.

#![forbid(unsafe_code)]

pub mod ast;
pub mod compiler;
pub mod evaluator;
pub mod fuzzy;
pub mod ir;
pub mod laboratory;
pub mod lexer;
pub mod logic;
pub mod parser;
pub mod query;
pub mod symbols;

/// Dependency-free local performance harness, excluded from normal builds.
#[cfg(feature = "benchmarks")]
pub mod benchmark;
