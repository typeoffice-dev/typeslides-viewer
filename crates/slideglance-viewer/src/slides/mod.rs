//! The presentation's part of the app's modules: what reads the presentation's part
//! ([`crate::SlidesPart`]) or answers the app's hooks for it.

pub(crate) mod app_data;
pub(crate) mod dispatch;
pub(crate) mod download;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod export;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod export_ui;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod following;
pub(crate) mod font_report;
pub(crate) mod gestures;
pub(crate) mod hosts;
pub(crate) mod normal;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod opening;
pub(crate) mod phone;
pub(crate) mod refusal;
pub(crate) mod settings;
pub(crate) mod settings_ui;
pub(crate) mod settings_view;
pub(crate) mod shell;
pub(crate) mod shortcuts;
pub(crate) mod stepped;
pub(crate) mod variants;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod windows;
