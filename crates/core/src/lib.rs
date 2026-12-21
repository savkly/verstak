//! Ядро «Верстака»: домен, хранилище, чекбоксы, сроки, шаблоны и синхронизация.
//!
//! Не зависит ни от Tauri, ни от EventKit: внешний мир описан в [`gateway`].

pub mod actions;
pub mod checklist;
pub mod due;
pub mod error;
pub mod gateway;
pub mod model;
pub mod store;
pub mod sync;
pub mod template;

pub use due::Due;
pub use error::{Error, Result};
pub use model::*;
pub use store::Store;
