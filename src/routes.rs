use crate::domain::ports::project_repository::ProjectRepositoryPort;
use crate::infrastructure::repository_fs::FsProjectRepository;
use std::path::PathBuf;

/// Rutas públicas de la aplicación: visibles para la capa UI y flujos del usuario.
pub mod public {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum TemplateId {
        HumanoidVxls,
        BlankScene,
        SmallProp,
    }

    #[derive(Clone, Debug)]
    pub struct PublicRoutes {
        pub templates_dir: PathBuf,
        pub humanoid_template: PathBuf,
        pub default_export_name: &'static str,
    }

    impl PublicRoutes {
        pub fn resolve() -> Self {
            let templates_dir = resolve_assets_templates_dir();
            let humanoid_template = templates_dir.join("personaje_base.vxls");
            Self {
                templates_dir,
                humanoid_template,
                default_export_name: "modelo_voxel",
            }
        }
    }

    fn resolve_assets_templates_dir() -> PathBuf {
        // 1. Relative to current working directory
        let cwd_candidate = PathBuf::from("assets").join("templates");
        if cwd_candidate.exists() {
            return cwd_candidate;
        }
        // 2. Relative to executable (target/release or installed bundle)
        if let Ok(exe) = std::env::current_exe() {
            for anc in exe.ancestors().skip(1).take(4) {
                let candidate = anc.join("assets").join("templates");
                if candidate.exists() {
                    return candidate;
                }
            }
        }
        cwd_candidate
    }
}

/// Rutas e infraestructura privada nativa: encapsulada aquí, inaccesible desde fuera de `routes.rs`.
mod private {
    use std::path::PathBuf;

    pub(super) struct NativeRuntimeSpec {
        pub window_title: String,
        pub initial_size: [f32; 2],
        pub min_size: [f32; 2],
        pub depth_bits: u8,
        pub internal_cache_dir: PathBuf,
    }

    pub(super) fn native_runtime_spec() -> NativeRuntimeSpec {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let i18n = crate::shared::i18n::I18n::load();
        NativeRuntimeSpec {
            window_title: i18n.t("app.window_title").to_string(),
            initial_size: [1380.0, 860.0],
            min_size: [960.0, 600.0],
            depth_bits: 24,
            internal_cache_dir: base.join("VoxelStudio").join(".native_kernel"),
        }
    }
}

/// Contexto de arranque ensamblado para `main.rs` sin exponer el módulo `private`.
pub struct KernelBootContext {
    pub window_title: String,
    pub initial_size: [f32; 2],
    pub min_size: [f32; 2],
    pub depth_bits: u8,
    pub public_routes: public::PublicRoutes,
    pub repository: Box<dyn ProjectRepositoryPort>,
}

pub fn bootstrap_kernel() -> KernelBootContext {
    let spec = private::native_runtime_spec();
    let _ = std::fs::create_dir_all(&spec.internal_cache_dir);
    KernelBootContext {
        window_title: spec.window_title,
        initial_size: spec.initial_size,
        min_size: spec.min_size,
        depth_bits: spec.depth_bits,
        public_routes: public::PublicRoutes::resolve(),
        repository: Box::new(FsProjectRepository),
    }
}
