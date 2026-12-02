//! Locally simulated server rules (F4).
//!
//! The server root ships the AI and spawn behaviour that the original ran
//! server-side. This crate reads that data; it never invents a rule. The first
//! slice covers the plain Lua AI scripts under `9Data/Shine/AIScript`.

pub mod ai;
