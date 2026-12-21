//! Cache categories shared between settings, scanner, and cleaner.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum CacheCategory {
    #[serde(rename = "directx")]
    DirectX,
    Nvidia,
    Amd,
    Steam,
    WindowsTemp,
    GameTemp,
}
