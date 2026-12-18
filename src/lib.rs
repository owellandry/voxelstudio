//! Núcleo de VoxelStudio: dominio, aplicación, infraestructura, UI y servidor MCP.
//!
//! `src/main.rs` (launcher de escritorio) y el subcomando `mcp` comparten esta
//! biblioteca, de modo que la generación voxel y los formatos de archivo son
//! exactamente los mismos desde la interfaz gráfica y desde cualquier IA.

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod mcp;
pub mod routes;
pub mod shared;
pub mod ui;

#[cfg(test)]
mod tests {
    use crate::domain::entities::voxel::{VoxelPart, VoxelProject};
    use crate::domain::ports::project_repository::ProjectRepositoryPort;
    use crate::domain::services::{mesher, raycaster, sculpt_ops};
    use crate::infrastructure::{repository_fs::FsProjectRepository, vxls_codec};
    use crate::routes::public::PublicRoutes;
    use crate::shared::types::MirrorAxes;
    use glam::Vec3;

    #[test]
    fn test_vxls_template_loads_and_compresses() {
        let public = PublicRoutes::resolve();
        let repo = FsProjectRepository;
        let proj = if public.humanoid_template.exists() {
            repo.load_vxls(&public.humanoid_template)
                .expect("should load personaje_base.vxls")
        } else {
            VoxelProject::new_humanoid()
        };
        assert_eq!(proj.parts.len(), 6);
        assert!(proj.total_voxels() > 500);
        assert!(!proj.animations.is_empty());

        let raw_json = serde_json::to_vec(&proj).unwrap();
        let compressed = vxls_codec::encode_vxls(&proj).unwrap();
        // Verify .vxls is drastically smaller than JSON
        assert!(compressed.len() * 5 < raw_json.len());
    }

    #[test]
    fn test_parent_child_hierarchy_and_animation() {
        let public = PublicRoutes::resolve();
        let repo = FsProjectRepository;
        let mut proj = if public.humanoid_template.exists() {
            repo.load_vxls(&public.humanoid_template)
                .expect("should load personaje_base.vxls")
        } else {
            VoxelProject::new_humanoid()
        };
        let torso_id = proj.parts[0].id;
        let head_id = proj.parts[1].id;
        assert_eq!(proj.parts[1].parent_id, Some(torso_id));
        assert!(!proj.set_part_parent(torso_id, Some(head_id)));

        let clip = &proj.animations[0];
        let head_center_0 = proj.part_world_center(head_id, Some((clip, 0.0)));
        let head_center_24 = proj.part_world_center(head_id, Some((clip, 24.0)));
        assert!((head_center_24 - head_center_0).length() > 0.1);
    }

    #[test]
    fn test_mesher_culls_interior_faces() {
        let pal = VoxelProject::default_palette();
        let mut part = VoxelPart::new(1, "Cube", [4, 4, 4]);
        part.fill_box([0, 0, 0], [1, 1, 1], 1);
        let mesh = mesher::build_part_mesh(&part, &pal);
        assert_eq!(mesh.indices.len(), 144);
        assert_eq!(mesh.vertices.len(), 96);
    }

    #[test]
    fn test_raycast_hit_and_place() {
        let mut part = VoxelPart::new(1, "Test", [8, 8, 8]);
        part.pivot = [0.0, 0.0, 0.0];
        part.offset = [0.0, 0.0, 0.0];
        part.set([3, 3, 3], 5);

        let origin = Vec3::new(3.5, 3.5, 10.0);
        let dir = Vec3::new(0.0, 0.0, -1.0);
        let hit = raycaster::raycast_part(0, &part, part.model_matrix(), origin, dir, false)
            .expect("should hit");
        assert_eq!(hit.hit_voxel, [3, 3, 3]);
        assert_eq!(hit.face_normal, [0, 0, 1]);
        assert_eq!(hit.place_voxel, [3, 3, 4]);
    }

    #[test]
    fn test_symmetry_mirror_x() {
        let mut part = VoxelPart::new(1, "Sym", [10, 10, 10]);
        let mirror = MirrorAxes {
            x: true,
            y: false,
            z: false,
        };
        sculpt_ops::apply_brush(&mut part, [1, 2, 3], 12, 1, false, mirror);
        assert_eq!(part.get([1, 2, 3]), 12);
        assert_eq!(part.get([8, 2, 3]), 12);
    }

    #[test]
    fn test_vxls_and_exporters_roundtrips() {
        let public = PublicRoutes::resolve();
        let repo = FsProjectRepository;
        let proj = if public.humanoid_template.exists() {
            repo.load_vxls(&public.humanoid_template)
                .expect("load template")
        } else {
            VoxelProject::new_humanoid()
        };

        let tmp = std::env::temp_dir().join("voxelstudio_hex_test");
        let _ = std::fs::create_dir_all(&tmp);

        let vxls_path = tmp.join("test.vxls");
        repo.save_vxls(&vxls_path, &proj).expect("save vxls");
        let loaded_vxls = repo.load_vxls(&vxls_path).expect("load vxls");
        assert_eq!(loaded_vxls.parts.len(), proj.parts.len());
        assert_eq!(loaded_vxls.total_voxels(), proj.total_voxels());
        assert_eq!(loaded_vxls.animations.len(), proj.animations.len());

        let vxst_path = tmp.join("test.vxst");
        repo.save_vxst(&vxst_path, &proj).expect("save vxst");
        let loaded_vxst = repo.load_vxst(&vxst_path).expect("load vxst");
        assert_eq!(loaded_vxst.total_voxels(), proj.total_voxels());

        let vox_path = tmp.join("test.vox");
        repo.export_vox(&vox_path, &proj).expect("export vox");
        let imported = repo.import_vox(&vox_path).expect("import vox");
        assert!(imported.total_voxels() > 0);

        let obj_path = tmp.join("test.obj");
        repo.export_obj_mtl(&obj_path, &proj).expect("export obj");
        assert!(obj_path.exists());
        assert!(obj_path.with_extension("mtl").exists());

        let ply_path = tmp.join("test.ply");
        repo.export_ply(&ply_path, &proj).expect("export ply");
        assert!(ply_path.exists());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
