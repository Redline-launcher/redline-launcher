//! Safe wrappers around the Win32 APIs. All `unsafe` blocks for process,
//! power, memory, registry, GPU and shell operations live under this module.

pub mod process;
pub mod topology;
