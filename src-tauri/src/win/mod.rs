//! Safe wrappers around the Win32 APIs. All `unsafe` blocks for process,
//! power, memory, registry, GPU and shell operations live under this module.

pub mod fileinfo;
pub mod icon;
pub mod process;
pub mod gpu;
pub mod memory;
pub mod monitor;
pub mod power;
pub mod recycle;
pub mod sysstate;
pub mod temp;
pub mod topology;
