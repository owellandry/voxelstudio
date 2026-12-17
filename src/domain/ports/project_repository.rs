use crate::domain::entities::voxel::VoxelProject;
use std::path::Path;

pub trait ProjectRepositoryPort {
    fn save_vxls(&self, path: &Path, project: &VoxelProject) -> Result<(), String>;
    fn load_vxls(&self, path: &Path) -> Result<VoxelProject, String>;
    fn save_vxst(&self, path: &Path, project: &VoxelProject) -> Result<(), String>;
    fn load_vxst(&self, path: &Path) -> Result<VoxelProject, String>;
    fn import_vox(&self, path: &Path) -> Result<VoxelProject, String>;
    fn export_vox(&self, path: &Path, project: &VoxelProject) -> Result<(), String>;
    fn export_obj_mtl(&self, path: &Path, project: &VoxelProject) -> Result<(), String>;
    fn export_ply(&self, path: &Path, project: &VoxelProject) -> Result<(), String>;
}
