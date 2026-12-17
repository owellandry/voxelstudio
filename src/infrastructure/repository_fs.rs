use crate::domain::entities::voxel::VoxelProject;
use crate::domain::ports::project_repository::ProjectRepositoryPort;
use crate::infrastructure::{legacy_io, vxls_codec};
use std::fs;
use std::path::Path;

pub struct FsProjectRepository;

impl ProjectRepositoryPort for FsProjectRepository {
    fn save_vxls(&self, path: &Path, project: &VoxelProject) -> Result<(), String> {
        let compressed = vxls_codec::encode_vxls(project)?;
        fs::write(path, compressed).map_err(|e| format!("Error guardando .vxls: {e}"))
    }

    fn load_vxls(&self, path: &Path) -> Result<VoxelProject, String> {
        let bytes = fs::read(path).map_err(|e| format!("Error leyendo .vxls: {e}"))?;
        vxls_codec::decode_vxls(&bytes)
    }

    fn save_vxst(&self, path: &Path, project: &VoxelProject) -> Result<(), String> {
        legacy_io::save_vxst(path, project)
    }

    fn load_vxst(&self, path: &Path) -> Result<VoxelProject, String> {
        legacy_io::load_vxst(path)
    }

    fn import_vox(&self, path: &Path) -> Result<VoxelProject, String> {
        legacy_io::import_vox(path)
    }

    fn export_vox(&self, path: &Path, project: &VoxelProject) -> Result<(), String> {
        legacy_io::export_vox(path, project)
    }

    fn export_obj_mtl(&self, path: &Path, project: &VoxelProject) -> Result<(), String> {
        legacy_io::export_obj_mtl(path, project)
    }

    fn export_ply(&self, path: &Path, project: &VoxelProject) -> Result<(), String> {
        legacy_io::export_ply(path, project)
    }
}
