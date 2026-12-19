//! Reusable CPUI components for the task manager.
//!
//! This crate sits between `cpui` (the framework) and the application:
//! it owns the visual vocabulary (theme helpers, page navigation, summary
//! cards, the CPU-drawn chart) so the app crate only wires data and actions.

pub mod chart;
pub mod nav;
pub mod widgets;

pub use nav::Page;
