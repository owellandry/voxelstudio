use crate::domain::entities::voxel::VoxelProject;
use crate::domain::ports::viewport_renderer::RenderOverlayState;
use crate::domain::services::mesher::{VoxelVertex, build_part_mesh};
use bytemuck::{Pod, Zeroable};
use eframe::glow::{self, HasContext};
use glam::{Mat3, Mat4, Vec3};
use std::collections::{HashMap, HashSet};

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct LineVertex {
    pub position: [f32; 3],
    pub color: [f32; 4],
}

struct GpuPartMesh {
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    ebo: glow::Buffer,
    index_count: i32,
}

pub struct GlVoxelRenderer {
    bg_program: glow::Program,
    bg_vao: glow::VertexArray,
    voxel_program: glow::Program,
    line_program: glow::Program,
    part_meshes: HashMap<u64, GpuPartMesh>,
    dirty_parts: HashSet<u64>,
    line_vao: glow::VertexArray,
    line_vbo: glow::Buffer,
}

const BG_VERT_SRC: &str = r#"#version 330 core
out vec2 v_uv;
void main() {
    vec2 pos = vec2(
        (gl_VertexID == 1) ? 3.0 : -1.0,
        (gl_VertexID == 2) ? 3.0 : -1.0
    );
    v_uv = pos * 0.5 + 0.5;
    gl_Position = vec4(pos, 0.9999, 1.0);
}
"#;

const BG_FRAG_SRC: &str = r#"#version 330 core
in vec2 v_uv;
out vec4 frag_color;
void main() {
    vec3 top_col = vec3(0.086, 0.102, 0.133);
    vec3 mid_col = vec3(0.118, 0.137, 0.176);
    vec3 bot_col = vec3(0.067, 0.078, 0.102);

    vec3 grad = mix(bot_col, top_col, smoothstep(0.0, 1.0, v_uv.y));
    float radial = 1.0 - smoothstep(0.0, 0.78, length(v_uv - vec2(0.5, 0.48)));
    vec3 col = mix(grad, mid_col * 1.18, radial * 0.55);
    frag_color = vec4(col, 1.0);
}
"#;

const VOXEL_VERT_SRC: &str = r#"#version 330 core
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec4 a_color;
layout(location = 3) in vec3 a_local_pos;
layout(location = 4) in float a_ao;

uniform mat4 u_mvp;
uniform mat4 u_model;
uniform mat3 u_normal_mat;

out vec3 v_world_pos;
out vec3 v_world_normal;
out vec3 v_local_normal;
out vec4 v_color;
out vec3 v_local_pos;
out float v_ao;

void main() {
    vec4 wp = u_model * vec4(a_pos, 1.0);
    gl_Position = u_mvp * vec4(a_pos, 1.0);
    v_world_pos = wp.xyz;
    v_world_normal = normalize(u_normal_mat * a_normal);
    v_local_normal = a_normal;
    v_color = a_color;
    v_local_pos = a_local_pos;
    v_ao = a_ao;
}
"#;

const VOXEL_FRAG_SRC: &str = r#"#version 330 core
in vec3 v_world_pos;
in vec3 v_world_normal;
in vec3 v_local_normal;
in vec4 v_color;
in vec3 v_local_pos;
in float v_ao;

uniform vec3 u_camera_pos;
uniform float u_show_edges;
uniform float u_dim_factor;

out vec4 frag_color;

void main() {
    vec3 n = normalize(v_world_normal);
    vec3 v = normalize(u_camera_pos - v_world_pos);

    vec3 key_dir = normalize(vec3(0.58, 0.85, 0.52));
    vec3 fill_dir = normalize(vec3(-0.62, 0.28, -0.45));

    float ndotl_key = max(dot(n, key_dir), 0.0);
    float ndotl_fill = max(dot(n, fill_dir), 0.0);

    vec3 sky_col = vec3(0.80, 0.86, 0.96);
    vec3 ground_col = vec3(0.32, 0.31, 0.38);
    vec3 hemi = mix(ground_col, sky_col, n.y * 0.5 + 0.5);

    float fresnel = pow(1.0 - max(dot(n, v), 0.0), 3.0);
    vec3 rim = vec3(0.45, 0.62, 0.95) * (fresnel * 0.14);

    vec3 light = hemi * 0.52
        + vec3(1.0, 0.97, 0.92) * (ndotl_key * 0.62)
        + vec3(0.55, 0.70, 0.92) * (ndotl_fill * 0.20);
    light *= mix(0.60, 1.0, v_ao);

    float edge_factor = 1.0;
    if (u_show_edges > 0.5) {
        vec3 f = fract(v_local_pos);
        vec3 d3 = min(f, 1.0 - f) + abs(v_local_normal) * 2.0;
        float d = min(d3.x, min(d3.y, d3.z));
        edge_factor = mix(0.86, 1.0, smoothstep(0.0, 0.042, d));
    }

    vec3 rgb = (v_color.rgb * light * edge_factor + rim * v_ao) * u_dim_factor;
    frag_color = vec4(clamp(rgb, 0.0, 1.0), v_color.a);
}
"#;

const LINE_VERT_SRC: &str = r#"#version 330 core
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec4 a_color;

uniform mat4 u_vp;

out vec4 v_color;

void main() {
    gl_Position = u_vp * vec4(a_pos, 1.0);
    v_color = a_color;
}
"#;

const LINE_FRAG_SRC: &str = r#"#version 330 core
in vec4 v_color;
out vec4 frag_color;

void main() {
    frag_color = v_color;
}
"#;

unsafe fn compile_program(
    gl: &glow::Context,
    vert_src: &str,
    frag_src: &str,
) -> Result<glow::Program, String> {
    unsafe {
        let program = gl.create_program()?;
        let vert = gl.create_shader(glow::VERTEX_SHADER)?;
        gl.shader_source(vert, vert_src);
        gl.compile_shader(vert);
        if !gl.get_shader_compile_status(vert) {
            let err = gl.get_shader_info_log(vert);
            return Err(format!("Vertex shader error: {err}"));
        }

        let frag = gl.create_shader(glow::FRAGMENT_SHADER)?;
        gl.shader_source(frag, frag_src);
        gl.compile_shader(frag);
        if !gl.get_shader_compile_status(frag) {
            let err = gl.get_shader_info_log(frag);
            return Err(format!("Fragment shader error: {err}"));
        }

        gl.attach_shader(program, vert);
        gl.attach_shader(program, frag);
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            let err = gl.get_program_info_log(program);
            return Err(format!("Program link error: {err}"));
        }

        gl.detach_shader(program, vert);
        gl.detach_shader(program, frag);
        gl.delete_shader(vert);
        gl.delete_shader(frag);
        Ok(program)
    }
}

impl GlVoxelRenderer {
    pub fn new(gl: &glow::Context) -> Result<Self, String> {
        unsafe {
            let bg_program = compile_program(gl, BG_VERT_SRC, BG_FRAG_SRC)?;
            let bg_vao = gl.create_vertex_array()?;
            let voxel_program = compile_program(gl, VOXEL_VERT_SRC, VOXEL_FRAG_SRC)?;
            let line_program = compile_program(gl, LINE_VERT_SRC, LINE_FRAG_SRC)?;

            let line_vao = gl.create_vertex_array()?;
            let line_vbo = gl.create_buffer()?;
            gl.bind_vertex_array(Some(line_vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(line_vbo));
            let stride = std::mem::size_of::<LineVertex>() as i32;
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 4, glow::FLOAT, false, stride, 12);
            gl.bind_vertex_array(None);

            Ok(Self {
                bg_program,
                bg_vao,
                voxel_program,
                line_program,
                part_meshes: HashMap::new(),
                dirty_parts: HashSet::new(),
                line_vao,
                line_vbo,
            })
        }
    }

    pub fn mark_part_dirty(&mut self, part_id: u64) {
        self.dirty_parts.insert(part_id);
    }

    pub fn mark_all_dirty(&mut self) {
        self.part_meshes.keys().for_each(|&id| {
            self.dirty_parts.insert(id);
        });
    }

    fn sync_parts(&mut self, gl: &glow::Context, project: &VoxelProject) {
        let live_ids: HashSet<u64> = project.parts.iter().map(|p| p.id).collect();
        let stale: Vec<u64> = self
            .part_meshes
            .keys()
            .copied()
            .filter(|id| !live_ids.contains(id))
            .collect();
        unsafe {
            for id in stale {
                self.dirty_parts.remove(&id);
                if let Some(m) = self.part_meshes.remove(&id) {
                    gl.delete_vertex_array(m.vao);
                    gl.delete_buffer(m.vbo);
                    gl.delete_buffer(m.ebo);
                }
            }
        }

        for part in &project.parts {
            let needs_rebuild =
                !self.part_meshes.contains_key(&part.id) || self.dirty_parts.contains(&part.id);
            if !needs_rebuild {
                continue;
            }
            self.dirty_parts.remove(&part.id);

            let mesh = build_part_mesh(part, &project.palette);
            unsafe {
                if !self.part_meshes.contains_key(&part.id) {
                    let Ok(vao) = gl.create_vertex_array() else {
                        continue;
                    };
                    let Ok(vbo) = gl.create_buffer() else {
                        gl.delete_vertex_array(vao);
                        continue;
                    };
                    let Ok(ebo) = gl.create_buffer() else {
                        gl.delete_vertex_array(vao);
                        gl.delete_buffer(vbo);
                        continue;
                    };
                    gl.bind_vertex_array(Some(vao));
                    gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
                    gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
                    let stride = std::mem::size_of::<VoxelVertex>() as i32;
                    gl.enable_vertex_attrib_array(0);
                    gl.vertex_attrib_pointer_f32(0, 3, glow::FLOAT, false, stride, 0);
                    gl.enable_vertex_attrib_array(1);
                    gl.vertex_attrib_pointer_f32(1, 3, glow::FLOAT, false, stride, 12);
                    gl.enable_vertex_attrib_array(2);
                    gl.vertex_attrib_pointer_f32(2, 4, glow::FLOAT, false, stride, 24);
                    gl.enable_vertex_attrib_array(3);
                    gl.vertex_attrib_pointer_f32(3, 3, glow::FLOAT, false, stride, 40);
                    gl.enable_vertex_attrib_array(4);
                    gl.vertex_attrib_pointer_f32(4, 1, glow::FLOAT, false, stride, 52);
                    gl.bind_vertex_array(None);

                    self.part_meshes.insert(
                        part.id,
                        GpuPartMesh {
                            vao,
                            vbo,
                            ebo,
                            index_count: 0,
                        },
                    );
                }
                let Some(gpu) = self.part_meshes.get_mut(&part.id) else {
                    continue;
                };

                gl.bind_vertex_array(Some(gpu.vao));
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(gpu.vbo));
                gl.buffer_data_u8_slice(
                    glow::ARRAY_BUFFER,
                    bytemuck::cast_slice(&mesh.vertices),
                    glow::DYNAMIC_DRAW,
                );
                gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(gpu.ebo));
                gl.buffer_data_u8_slice(
                    glow::ELEMENT_ARRAY_BUFFER,
                    bytemuck::cast_slice(&mesh.indices),
                    glow::DYNAMIC_DRAW,
                );
                gl.bind_vertex_array(None);
                gpu.index_count = mesh.indices.len() as i32;
            }
        }
    }

    pub fn paint(
        &mut self,
        gl: &glow::Context,
        project: &VoxelProject,
        view_proj: Mat4,
        camera_pos: Vec3,
        overlay: &RenderOverlayState,
    ) {
        self.sync_parts(gl, project);

        unsafe {
            gl.clear(glow::DEPTH_BUFFER_BIT);

            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.depth_mask(false);
            gl.use_program(Some(self.bg_program));
            gl.bind_vertex_array(Some(self.bg_vao));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            gl.bind_vertex_array(None);
            gl.depth_mask(true);

            gl.enable(glow::DEPTH_TEST);
            gl.depth_func(glow::LESS);
            gl.enable(glow::CULL_FACE);
            gl.cull_face(glow::BACK);
            gl.front_face(glow::CCW);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);

            gl.use_program(Some(self.voxel_program));
            let u_mvp = gl.get_uniform_location(self.voxel_program, "u_mvp");
            let u_model = gl.get_uniform_location(self.voxel_program, "u_model");
            let u_nmat = gl.get_uniform_location(self.voxel_program, "u_normal_mat");
            let u_cam = gl.get_uniform_location(self.voxel_program, "u_camera_pos");
            let u_edges = gl.get_uniform_location(self.voxel_program, "u_show_edges");
            let u_dim = gl.get_uniform_location(self.voxel_program, "u_dim_factor");

            gl.uniform_3_f32(u_cam.as_ref(), camera_pos.x, camera_pos.y, camera_pos.z);
            gl.uniform_1_f32(
                u_edges.as_ref(),
                if overlay.show_voxel_edges { 1.0 } else { 0.0 },
            );

            let pose = overlay
                .pose_frame
                .and_then(|f| project.active_animation().map(|c| (c, f)));

            for (idx, part) in project.parts.iter().enumerate() {
                if !part.visible {
                    continue;
                }
                let Some(gpu) = self.part_meshes.get(&part.id) else {
                    continue;
                };
                if gpu.index_count == 0 {
                    continue;
                }

                let model = project.part_world_matrix_cm(part.id, pose);
                let mvp = view_proj * model;
                let nmat = Mat3::from_mat4(model).inverse().transpose();
                let dim = if overlay.focus_active_part && idx != project.active_part_idx {
                    0.50
                } else {
                    1.0
                };

                gl.uniform_matrix_4_f32_slice(u_mvp.as_ref(), false, &mvp.to_cols_array());
                gl.uniform_matrix_4_f32_slice(u_model.as_ref(), false, &model.to_cols_array());
                gl.uniform_matrix_3_f32_slice(u_nmat.as_ref(), false, &nmat.to_cols_array());
                gl.uniform_1_f32(u_dim.as_ref(), dim);

                gl.bind_vertex_array(Some(gpu.vao));
                gl.draw_elements(glow::TRIANGLES, gpu.index_count, glow::UNSIGNED_INT, 0);
            }
            gl.bind_vertex_array(None);

            let mut lines: Vec<LineVertex> = Vec::with_capacity(4096);

            if overlay.show_grid {
                let extent = project
                    .scene_bounds_cm()
                    .map(|(min, max)| ((max.x - min.x).max(max.z - min.z) * 0.75).round() as i32)
                    .unwrap_or(28)
                    .max(28)
                    .min(1000);
                let segs = 7i32;
                let step = (extent * 2) as f32 / segs as f32;
                for i in -extent..=extent {
                    let is_major = i % 4 == 0;
                    let base_rgb = if is_major {
                        [0.38, 0.43, 0.54]
                    } else {
                        [0.24, 0.27, 0.34]
                    };
                    let base_a = if is_major { 0.46 } else { 0.24 };
                    let f = i as f32;

                    for s in 0..segs {
                        let a0 = -extent as f32 + s as f32 * step;
                        let a1 = a0 + step;
                        let fade = |px: f32, pz: f32| -> f32 {
                            let r = (px * px + pz * pz).sqrt() / (extent as f32);
                            (1.0 - r * r).clamp(0.0, 1.0) * base_a
                        };

                        if !(overlay.show_axes && i == 0) {
                            lines.push(LineVertex {
                                position: [f, 0.0, a0],
                                color: [base_rgb[0], base_rgb[1], base_rgb[2], fade(f, a0)],
                            });
                            lines.push(LineVertex {
                                position: [f, 0.0, a1],
                                color: [base_rgb[0], base_rgb[1], base_rgb[2], fade(f, a1)],
                            });
                            lines.push(LineVertex {
                                position: [a0, 0.0, f],
                                color: [base_rgb[0], base_rgb[1], base_rgb[2], fade(a0, f)],
                            });
                            lines.push(LineVertex {
                                position: [a1, 0.0, f],
                                color: [base_rgb[0], base_rgb[1], base_rgb[2], fade(a1, f)],
                            });
                        }
                    }
                }
            }

            if overlay.show_axes {
                let len = project
                    .scene_bounds_cm()
                    .map(|(min, max)| (max.x - min.x).max(max.y - min.y).max(max.z - min.z) * 0.75)
                    .unwrap_or(28.0)
                    .max(28.0)
                    .min(1000.0);
                lines.push(LineVertex {
                    position: [-len, 0.015, 0.0],
                    color: [0.85, 0.28, 0.30, 0.0],
                });
                lines.push(LineVertex {
                    position: [0.0, 0.015, 0.0],
                    color: [0.92, 0.32, 0.34, 0.85],
                });
                lines.push(LineVertex {
                    position: [0.0, 0.015, 0.0],
                    color: [0.95, 0.34, 0.36, 0.95],
                });
                lines.push(LineVertex {
                    position: [len, 0.015, 0.0],
                    color: [0.95, 0.34, 0.36, 0.0],
                });
                lines.push(LineVertex {
                    position: [0.0, 0.0, 0.0],
                    color: [0.30, 0.86, 0.44, 0.90],
                });
                lines.push(LineVertex {
                    position: [0.0, len * 0.93, 0.0],
                    color: [0.30, 0.86, 0.44, 0.0],
                });
                lines.push(LineVertex {
                    position: [0.0, 0.015, -len],
                    color: [0.28, 0.56, 0.96, 0.0],
                });
                lines.push(LineVertex {
                    position: [0.0, 0.015, 0.0],
                    color: [0.30, 0.60, 0.98, 0.85],
                });
                lines.push(LineVertex {
                    position: [0.0, 0.015, 0.0],
                    color: [0.32, 0.64, 1.0, 0.95],
                });
                lines.push(LineVertex {
                    position: [0.0, 0.015, len],
                    color: [0.32, 0.64, 1.0, 0.0],
                });
            }

            if overlay.show_part_bounds {
                if let Some(part) = project.active_part() {
                    let mat = project.part_world_matrix_cm(part.id, pose);
                    let min = Vec3::ZERO;
                    let max = Vec3::new(
                        part.size[0] as f32,
                        part.size[1] as f32,
                        part.size[2] as f32,
                    );
                    push_transformed_box(&mut lines, mat, min, max, [0.96, 0.65, 0.18, 0.65]);

                    let frame_mat = project.part_frame_matrix_cm(part.id, pose);
                    let p = frame_mat.transform_point3(Vec3::ZERO);
                    let ax = frame_mat.transform_vector3(Vec3::X).normalize_or_zero() * 2.0;
                    let ay = frame_mat.transform_vector3(Vec3::Y).normalize_or_zero() * 2.0;
                    let az = frame_mat.transform_vector3(Vec3::Z).normalize_or_zero() * 2.0;

                    lines.push(LineVertex {
                        position: p.to_array(),
                        color: [0.95, 0.30, 0.30, 0.95],
                    });
                    lines.push(LineVertex {
                        position: (p + ax).to_array(),
                        color: [0.95, 0.30, 0.30, 0.95],
                    });
                    lines.push(LineVertex {
                        position: p.to_array(),
                        color: [0.30, 0.88, 0.42, 0.95],
                    });
                    lines.push(LineVertex {
                        position: (p + ay).to_array(),
                        color: [0.30, 0.88, 0.42, 0.95],
                    });
                    lines.push(LineVertex {
                        position: p.to_array(),
                        color: [0.32, 0.62, 0.98, 0.95],
                    });
                    lines.push(LineVertex {
                        position: (p + az).to_array(),
                        color: [0.32, 0.62, 0.98, 0.95],
                    });
                }
            }

            if let Some((mat, col, coords)) = &overlay.hover_box {
                for c in coords {
                    let eps = 0.028;
                    let min = Vec3::new(c[0] as f32 - eps, c[1] as f32 - eps, c[2] as f32 - eps);
                    let max = Vec3::new(
                        c[0] as f32 + 1.0 + eps,
                        c[1] as f32 + 1.0 + eps,
                        c[2] as f32 + 1.0 + eps,
                    );
                    push_transformed_box(&mut lines, *mat, min, max, *col);
                }
            }

            if let Some((mat, a, b, col)) = &overlay.box_drag_preview {
                let min = Vec3::new(
                    a[0].min(b[0]) as f32 - 0.03,
                    a[1].min(b[1]) as f32 - 0.03,
                    a[2].min(b[2]) as f32 - 0.03,
                );
                let max = Vec3::new(
                    a[0].max(b[0]) as f32 + 1.03,
                    a[1].max(b[1]) as f32 + 1.03,
                    a[2].max(b[2]) as f32 + 1.03,
                );
                push_transformed_box(&mut lines, *mat, min, max, *col);
            }

            if !lines.is_empty() {
                gl.disable(glow::CULL_FACE);
                gl.use_program(Some(self.line_program));
                let u_vp = gl.get_uniform_location(self.line_program, "u_vp");
                gl.uniform_matrix_4_f32_slice(u_vp.as_ref(), false, &view_proj.to_cols_array());
                gl.bind_vertex_array(Some(self.line_vao));
                gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.line_vbo));
                gl.buffer_data_u8_slice(
                    glow::ARRAY_BUFFER,
                    bytemuck::cast_slice(&lines),
                    glow::DYNAMIC_DRAW,
                );
                gl.draw_arrays(glow::LINES, 0, lines.len() as i32);
                gl.bind_vertex_array(None);
            }

            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.use_program(None);
        }
    }
}

fn push_transformed_box(
    lines: &mut Vec<LineVertex>,
    mat: Mat4,
    min: Vec3,
    max: Vec3,
    color: [f32; 4],
) {
    let corners = [
        mat.transform_point3(Vec3::new(min.x, min.y, min.z))
            .to_array(),
        mat.transform_point3(Vec3::new(max.x, min.y, min.z))
            .to_array(),
        mat.transform_point3(Vec3::new(max.x, max.y, min.z))
            .to_array(),
        mat.transform_point3(Vec3::new(min.x, max.y, min.z))
            .to_array(),
        mat.transform_point3(Vec3::new(min.x, min.y, max.z))
            .to_array(),
        mat.transform_point3(Vec3::new(max.x, min.y, max.z))
            .to_array(),
        mat.transform_point3(Vec3::new(max.x, max.y, max.z))
            .to_array(),
        mat.transform_point3(Vec3::new(min.x, max.y, max.z))
            .to_array(),
    ];
    const EDGES: [(usize, usize); 12] = [
        (0, 1),
        (1, 2),
        (2, 3),
        (3, 0),
        (4, 5),
        (5, 6),
        (6, 7),
        (7, 4),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    for (a, b) in EDGES {
        lines.push(LineVertex {
            position: corners[a],
            color,
        });
        lines.push(LineVertex {
            position: corners[b],
            color,
        });
    }
}
