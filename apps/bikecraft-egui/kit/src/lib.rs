//! BikeCraft's egui kit: SolidCraft-style tokens and widgets, the two-level
//! ribbon, the document tabs, toasts, the floating-panel rules of the UI plan (§3.7), the bottom bar and the
//! start page parts. See `NOTICE` at the repository root for the parts adapted
//! from SolidCraft (MIT OR Apache-2.0) and the open icon set (Lucide, ISC).

pub mod app_bar;
pub mod focus;
pub mod history_bar;
pub mod icons;
pub mod panels;
pub mod ribbon;
pub mod start_page;
pub mod theme;
pub mod toast;
pub mod widgets;

pub use theme::{tokens, Accent, Tokens};
