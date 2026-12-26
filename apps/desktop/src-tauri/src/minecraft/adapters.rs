//! Extensible mod-loader adapter trait for Vanilla, Forge, Fabric, and NeoForge.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ModLoaderType {
    Vanilla,
    Forge,
    Fabric,
    NeoForge,
}

#[derive(Debug, Clone)]
pub struct LaunchPlan {
    pub main_class: String,
    pub jvm_args: Vec<String>,
    pub game_args: Vec<String>,
    pub classpath_entries: Vec<String>,
}

/// Trait implemented by each loader adapter so loaders stay decoupled.
pub trait LoaderAdapter: Send + Sync {
    fn loader_type(&self) -> ModLoaderType;
    fn display_name(&self) -> &'static str;
    fn supports_version(&self, mc_version: &str, loader_version: &str) -> bool;
}

pub struct VanillaAdapter;
impl LoaderAdapter for VanillaAdapter {
    fn loader_type(&self) -> ModLoaderType {
        ModLoaderType::Vanilla
    }
    fn display_name(&self) -> &'static str {
        "Vanilla"
    }
    fn supports_version(&self, mc_version: &str, _loader_version: &str) -> bool {
        !mc_version.trim().is_empty()
    }
}

pub struct ForgeAdapter;
impl LoaderAdapter for ForgeAdapter {
    fn loader_type(&self) -> ModLoaderType {
        ModLoaderType::Forge
    }
    fn display_name(&self) -> &'static str {
        "Minecraft Forge"
    }
    fn supports_version(&self, mc_version: &str, loader_version: &str) -> bool {
        !mc_version.trim().is_empty() && !loader_version.trim().is_empty()
    }
}

pub struct FabricAdapter;
impl LoaderAdapter for FabricAdapter {
    fn loader_type(&self) -> ModLoaderType {
        ModLoaderType::Fabric
    }
    fn display_name(&self) -> &'static str {
        "Fabric Loader"
    }
    fn supports_version(&self, mc_version: &str, loader_version: &str) -> bool {
        !mc_version.trim().is_empty() && !loader_version.trim().is_empty()
    }
}

pub struct NeoForgeAdapter;
impl LoaderAdapter for NeoForgeAdapter {
    fn loader_type(&self) -> ModLoaderType {
        ModLoaderType::NeoForge
    }
    fn display_name(&self) -> &'static str {
        "NeoForge"
    }
    fn supports_version(&self, mc_version: &str, loader_version: &str) -> bool {
        !mc_version.trim().is_empty() && !loader_version.trim().is_empty()
    }
}

pub fn get_adapter(loader: ModLoaderType) -> Box<dyn LoaderAdapter> {
    match loader {
        ModLoaderType::Vanilla => Box::new(VanillaAdapter),
        ModLoaderType::Forge => Box::new(ForgeAdapter),
        ModLoaderType::Fabric => Box::new(FabricAdapter),
        ModLoaderType::NeoForge => Box::new(NeoForgeAdapter),
    }
}
