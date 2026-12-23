//! Matching rows, comparing values and naming the reasons, on data already in memory.
//!
//! This crate has no `std` on purpose. The compiler then refuses a file, a console, a
//! clock or a thread here, so a result can depend only on the data and the settings.
#![no_std]
