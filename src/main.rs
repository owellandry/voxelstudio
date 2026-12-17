#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod application;
mod domain;
mod infrastructure;
mod mcp;
mod routes;
mod shared;
mod ui;

use eframe::egui;
use ui::app::VoxelStudioApp;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return;
    }

    if is_mcp_mode(&args) {
        let project = project_arg(&args);
        if let Err(err) = mcp::run(project.as_deref().map(std::path::Path::new)) {
            eprintln!("MCP server error: {err}");
            std::process::exit(1);
        }
        return;
    }

    if let Err(err) = run_gui() {
        eprintln!("VoxelStudio error: {err}");
        std::process::exit(1);
    }
}

fn run_gui() -> eframe::Result<()> {
    let boot = routes::bootstrap_kernel();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(boot.window_title)
            .with_inner_size(boot.initial_size)
            .with_min_inner_size(boot.min_size),
        depth_buffer: boot.depth_bits,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "VoxelStudio",
        options,
        Box::new(move |cc| Ok(Box::new(VoxelStudioApp::new(cc, boot)))),
    )
}

fn is_mcp_mode(args: &[String]) -> bool {
    args.iter()
        .any(|a| a == "mcp" || a == "--mcp" || a == "--stdio")
}

fn project_arg(args: &[String]) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--project" => return args.get(i + 1).cloned(),
            _ => {}
        }
        if let Some(rest) = args[i].strip_prefix("--project=") {
            if !rest.is_empty() {
                return Some(rest.to_string());
            }
        }
        i += 1;
    }
    None
}

fn print_help() {
    println!(
        "{}",
        r#"VoxelStudio 0.1.0 - Voxel Art and Character Modeling Studio

Usage:
  voxelstudio                         Open the GUI
  voxelstudio mcp                     Run the MCP server on stdio (JSON-RPC 2.0)
  voxelstudio --mcp                   Same as above
  voxelstudio mcp --project <path>    Start with a .vxst, .vxls or .vox file

MCP tools:
  voxel_create_project, voxel_generate, voxel_edit, voxel_add_part,
  voxel_set_parent, voxel_transform_part, voxel_duplicate_part,
  voxel_remove_part, voxel_get_project, voxel_export, voxel_import,
  voxel_undo, voxel_redo

Examples:
  voxelstudio mcp
  voxelstudio mcp --project assets/templates/personaje_base.vxls
  echo '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' | voxelstudio mcp
"#
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::entities::voxel::{VoxelPart, VoxelProject};
    use domain::ports::project_repository::ProjectRepositoryPort;
    use domain::services::{mesher, raycaster, sculpt_ops};
    use glam::Vec3;
    use infrastructure::{repository_fs::FsProjectRepository, vxls_codec};
    use shared::types::MirrorAxes;

    #[test]
    fn test_vxls_template_loads_and_compresses() {
        let public = routes::public::PublicRoutes::resolve();
        let repo = FsProjectRepository;
        let proj = repo
            .load_vxls(&public.humanoid_template)
            .expect("should load personaje_base.vxls");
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
        let public = routes::public::PublicRoutes::resolve();
        let repo = FsProjectRepository;
        let mut proj = repo
            .load_vxls(&public.humanoid_template)
            .expect("should load personaje_base.vxls");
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
        let public = routes::public::PublicRoutes::resolve();
        let repo = FsProjectRepository;
        let proj = repo
            .load_vxls(&public.humanoid_template)
            .expect("load template");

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
