use crate::domain::entities::voxel::VoxelProject;
use crate::domain::services::mesher::{PartMesh, VoxelVertex, build_part_mesh};
use glam::{Mat3, Vec3};
use image::{Rgba, RgbaImage};
use std::path::Path;

const VIEWS: [CameraView; 8] = [
    CameraView {
        label: "SUPERIOR",
        eye: [0.0, 1.0, 0.0],
        up: [0.0, 0.0, -1.0],
    },
    CameraView {
        label: "3/4 FRENTE DERECHA",
        eye: [1.0, 0.85, 1.0],
        up: [0.0, 1.0, 0.0],
    },
    CameraView {
        label: "FRENTE",
        eye: [0.0, 0.0, 1.0],
        up: [0.0, 1.0, 0.0],
    },
    CameraView {
        label: "DERECHA",
        eye: [1.0, 0.0, 0.0],
        up: [0.0, 1.0, 0.0],
    },
    CameraView {
        label: "INFERIOR",
        eye: [0.0, -1.0, 0.0],
        up: [0.0, 0.0, 1.0],
    },
    CameraView {
        label: "3/4 FRENTE IZQUIERDA",
        eye: [-1.0, 0.85, 1.0],
        up: [0.0, 1.0, 0.0],
    },
    CameraView {
        label: "ATRAS",
        eye: [0.0, 0.0, -1.0],
        up: [0.0, 1.0, 0.0],
    },
    CameraView {
        label: "IZQUIERDA",
        eye: [-1.0, 0.0, 0.0],
        up: [0.0, 1.0, 0.0],
    },
];

#[derive(Clone, Copy)]
struct CameraView {
    label: &'static str,
    eye: [f32; 3],
    up: [f32; 3],
}

#[derive(Clone, Copy)]
struct Triangle {
    points: [Vec3; 3],
    normal: Vec3,
    color: [f32; 3],
    ao: [f32; 3],
}

#[derive(Clone, Copy)]
struct ScreenVertex {
    x: f32,
    y: f32,
    depth: f32,
    ao: f32,
}

pub fn render_multiview_png(
    project: &VoxelProject,
    path: &Path,
    width: u32,
    height: u32,
) -> Result<(), String> {
    if width < 800 || height < 450 || width > 4096 || height > 4096 {
        return Err("Preview dimensions must be between 800x450 and 4096x4096".to_string());
    }
    if u64::from(width) * u64::from(height) > 16_777_216 {
        return Err("Preview image may not exceed 16,777,216 pixels".to_string());
    }

    let triangles = collect_triangles(project);
    if triangles.is_empty() {
        return Err("Cannot render a preview: the project has no visible voxels".to_string());
    }

    let (bounds_min, bounds_max) = triangle_bounds(&triangles);
    let target = (bounds_min + bounds_max) * 0.5;
    let mut image = RgbaImage::from_pixel(width, height, rgba([14, 19, 29, 255]));

    let margin = 24;
    let header_height = 56;
    let footer_height = 26;
    let gutter = 16;
    let tile_width = (width - margin * 2 - gutter * 3) / 4;
    let tile_height = (height - margin - header_height - footer_height - gutter) / 2;
    let first_row_y = margin + header_height;

    fill_rect(&mut image, 0, 0, width, 1, rgba([36, 50, 68, 255]));
    draw_text(
        &mut image,
        margin,
        17,
        "VOXELSTUDIO / VISTAS DEL MODELO",
        2,
        rgba([231, 238, 248, 255]),
    );
    let project_label = ascii_text(&project.name);
    draw_text(
        &mut image,
        margin,
        43,
        &project_label,
        1,
        rgba([144, 162, 184, 255]),
    );
    let metadata = format!(
        "{} VOXELES  |  {} CM/VOXEL",
        project.total_voxels(),
        format_resolution(project.voxel_size_cm)
    );
    let metadata_width = text_width(&metadata, 1);
    draw_text(
        &mut image,
        width.saturating_sub(margin + metadata_width),
        44,
        &metadata,
        1,
        rgba([144, 162, 184, 255]),
    );

    for (index, view) in VIEWS.iter().enumerate() {
        let row = index as u32 / 4;
        let column = index as u32 % 4;
        let x = margin + column * (tile_width + gutter);
        let y = first_row_y + row * (tile_height + gutter);
        draw_card(&mut image, x, y, tile_width, tile_height);
        draw_text(
            &mut image,
            x + 16,
            y + 13,
            view.label,
            2,
            rgba([208, 221, 237, 255]),
        );

        let viewport_x = x + 12;
        let viewport_y = y + 39;
        let viewport_width = tile_width - 24;
        let viewport_height = tile_height - 51;
        fill_rect(
            &mut image,
            viewport_x,
            viewport_y,
            viewport_width,
            viewport_height,
            rgba([17, 24, 35, 255]),
        );
        render_view(
            &mut image,
            &triangles,
            target,
            *view,
            viewport_x,
            viewport_y,
            viewport_width,
            viewport_height,
        );
    }

    let footer = "8 VISTAS  |  6 ORTOGRAFICAS + 2 ANGULOS 3/4";
    draw_text(
        &mut image,
        margin,
        height - 18,
        footer,
        1,
        rgba([112, 132, 157, 255]),
    );

    image
        .save(path)
        .map_err(|error| format!("Could not save preview PNG: {error}"))
}

fn collect_triangles(project: &VoxelProject) -> Vec<Triangle> {
    let mut triangles = Vec::new();
    for part in &project.parts {
        if !part.visible || part.voxels.is_empty() {
            continue;
        }

        let mesh = build_part_mesh(part, &project.palette);
        let world = project.part_world_matrix(part.id, None);
        let normal_matrix = Mat3::from_mat4(world).inverse().transpose();
        append_mesh_triangles(&mut triangles, &mesh, world, normal_matrix);
    }
    triangles
}

fn append_mesh_triangles(
    out: &mut Vec<Triangle>,
    mesh: &PartMesh,
    world: glam::Mat4,
    normal_matrix: Mat3,
) {
    out.reserve(mesh.indices.len() / 3);
    for indices in mesh.indices.chunks_exact(3) {
        let vertices = [
            mesh.vertices[indices[0] as usize],
            mesh.vertices[indices[1] as usize],
            mesh.vertices[indices[2] as usize],
        ];
        out.push(make_triangle(vertices, world, normal_matrix));
    }
}

fn make_triangle(vertices: [VoxelVertex; 3], world: glam::Mat4, normal_matrix: Mat3) -> Triangle {
    let points = vertices.map(|vertex| world.transform_point3(Vec3::from(vertex.position)));
    let normal = (normal_matrix * Vec3::from(vertices[0].normal)).normalize_or_zero();
    Triangle {
        points,
        normal,
        color: [
            vertices[0].color[0],
            vertices[0].color[1],
            vertices[0].color[2],
        ],
        ao: vertices.map(|vertex| vertex.ao),
    }
}

fn triangle_bounds(triangles: &[Triangle]) -> (Vec3, Vec3) {
    let mut min = Vec3::splat(f32::INFINITY);
    let mut max = Vec3::splat(f32::NEG_INFINITY);
    for triangle in triangles {
        for point in triangle.points {
            min = min.min(point);
            max = max.max(point);
        }
    }
    (min, max)
}

fn render_view(
    image: &mut RgbaImage,
    triangles: &[Triangle],
    target: Vec3,
    view: CameraView,
    viewport_x: u32,
    viewport_y: u32,
    viewport_width: u32,
    viewport_height: u32,
) {
    let eye_direction = Vec3::from(view.eye).normalize_or_zero();
    let forward = -eye_direction;
    let right = forward.cross(Vec3::from(view.up)).normalize_or_zero();
    let up = right.cross(forward).normalize_or_zero();

    let mut projected_bounds = [
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ];
    for triangle in triangles {
        for point in triangle.points {
            let relative = point - target;
            let x = relative.dot(right);
            let y = relative.dot(up);
            projected_bounds[0] = projected_bounds[0].min(x);
            projected_bounds[1] = projected_bounds[1].max(x);
            projected_bounds[2] = projected_bounds[2].min(y);
            projected_bounds[3] = projected_bounds[3].max(y);
        }
    }

    let span_x = (projected_bounds[1] - projected_bounds[0]).max(1.0);
    let span_y = (projected_bounds[3] - projected_bounds[2]).max(1.0);
    let inset = 18.0;
    let scale = ((viewport_width as f32 - inset * 2.0) / span_x)
        .min((viewport_height as f32 - inset * 2.0) / span_y);
    let center_x = (projected_bounds[0] + projected_bounds[1]) * 0.5;
    let center_y = (projected_bounds[2] + projected_bounds[3]) * 0.5;
    let rect = (
        viewport_x,
        viewport_y,
        viewport_x + viewport_width,
        viewport_y + viewport_height,
    );
    let mut depth = vec![f32::INFINITY; (viewport_width * viewport_height) as usize];
    // Keep the face shown by each camera lit, with a soft world-space fill.
    let fill_light = Vec3::new(-0.3, 0.8, 0.45).normalize();
    let light = (eye_direction * 0.68 + fill_light * 0.32).normalize();

    for triangle in triangles {
        let vertices = triangle.points.map(|point| {
            let relative = point - target;
            ScreenVertex {
                x: viewport_x as f32
                    + viewport_width as f32 * 0.5
                    + (relative.dot(right) - center_x) * scale,
                y: viewport_y as f32 + viewport_height as f32 * 0.5
                    - (relative.dot(up) - center_y) * scale,
                depth: relative.dot(forward),
                ao: 1.0,
            }
        });
        let mut vertices = vertices;
        for i in 0..3 {
            vertices[i].ao = triangle.ao[i];
        }
        rasterize_triangle(
            image,
            &mut depth,
            rect,
            vertices,
            triangle.normal,
            triangle.color,
            light,
            viewport_width,
        );
    }
}

fn rasterize_triangle(
    image: &mut RgbaImage,
    depth_buffer: &mut [f32],
    rect: (u32, u32, u32, u32),
    vertices: [ScreenVertex; 3],
    normal: Vec3,
    color: [f32; 3],
    light: Vec3,
    buffer_width: u32,
) {
    let area = edge(vertices[0], vertices[1], vertices[2].x, vertices[2].y);
    if area.abs() < 0.0001 {
        return;
    }

    let min_x = vertices
        .iter()
        .map(|vertex| vertex.x.floor() as i32)
        .min()
        .unwrap_or(0)
        .max(rect.0 as i32);
    let max_x = vertices
        .iter()
        .map(|vertex| vertex.x.ceil() as i32)
        .max()
        .unwrap_or(0)
        .min(rect.2 as i32 - 1);
    let min_y = vertices
        .iter()
        .map(|vertex| vertex.y.floor() as i32)
        .min()
        .unwrap_or(0)
        .max(rect.1 as i32);
    let max_y = vertices
        .iter()
        .map(|vertex| vertex.y.ceil() as i32)
        .max()
        .unwrap_or(0)
        .min(rect.3 as i32 - 1);

    let diffuse = normal.dot(light).max(0.0);
    let light_amount = 0.36 + diffuse * 0.64;
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let weights = [
                edge(vertices[1], vertices[2], px, py) / area,
                edge(vertices[2], vertices[0], px, py) / area,
                edge(vertices[0], vertices[1], px, py) / area,
            ];
            if weights.iter().any(|weight| *weight < -0.0001) {
                continue;
            }

            let buffer_index = ((y as u32 - rect.1) * buffer_width + (x as u32 - rect.0)) as usize;
            let pixel_depth = weights[0] * vertices[0].depth
                + weights[1] * vertices[1].depth
                + weights[2] * vertices[2].depth;
            if pixel_depth >= depth_buffer[buffer_index] {
                continue;
            }
            depth_buffer[buffer_index] = pixel_depth;

            let ao = (weights[0] * vertices[0].ao
                + weights[1] * vertices[1].ao
                + weights[2] * vertices[2].ao)
                .clamp(0.0, 1.0);
            let shade = light_amount * (0.55 + ao * 0.45);
            let pixel = [
                channel(color[0] * shade),
                channel(color[1] * shade),
                channel(color[2] * shade),
                255,
            ];
            image.put_pixel(x as u32, y as u32, rgba(pixel));
        }
    }
}

fn edge(a: ScreenVertex, b: ScreenVertex, x: f32, y: f32) -> f32 {
    (x - a.x) * (b.y - a.y) - (y - a.y) * (b.x - a.x)
}

fn draw_card(image: &mut RgbaImage, x: u32, y: u32, width: u32, height: u32) {
    fill_rect(image, x, y, width, height, rgba([27, 36, 50, 255]));
    draw_border(image, x, y, width, height, rgba([49, 64, 84, 255]));
}

fn fill_rect(image: &mut RgbaImage, x: u32, y: u32, width: u32, height: u32, color: Rgba<u8>) {
    let right = x.saturating_add(width).min(image.width());
    let bottom = y.saturating_add(height).min(image.height());
    for py in y.min(bottom)..bottom {
        for px in x.min(right)..right {
            image.put_pixel(px, py, color);
        }
    }
}

fn draw_border(image: &mut RgbaImage, x: u32, y: u32, width: u32, height: u32, color: Rgba<u8>) {
    if width == 0 || height == 0 {
        return;
    }
    let right = x.saturating_add(width).min(image.width());
    let bottom = y.saturating_add(height).min(image.height());
    if right <= x || bottom <= y {
        return;
    }
    for px in x..right {
        image.put_pixel(px, y, color);
        image.put_pixel(px, bottom - 1, color);
    }
    for py in y..bottom {
        image.put_pixel(x, py, color);
        image.put_pixel(right - 1, py, color);
    }
}

fn draw_text(image: &mut RgbaImage, x: u32, y: u32, text: &str, scale: u32, color: Rgba<u8>) {
    let mut cursor = x;
    for character in text.chars() {
        let glyph = glyph_rows(character.to_ascii_uppercase());
        for (row, bits) in glyph.iter().enumerate() {
            for column in 0..5 {
                if bits & (1 << (4 - column)) != 0 {
                    fill_rect(
                        image,
                        cursor + column * scale,
                        y + row as u32 * scale,
                        scale,
                        scale,
                        color,
                    );
                }
            }
        }
        cursor = cursor.saturating_add(6 * scale);
    }
}

fn text_width(text: &str, scale: u32) -> u32 {
    text.chars().count() as u32 * 6 * scale
}

fn ascii_text(text: &str) -> String {
    text.chars()
        .map(|character| {
            if character.is_ascii() {
                character.to_ascii_uppercase()
            } else {
                '?'
            }
        })
        .collect()
}

fn format_resolution(size_cm: f32) -> String {
    let formatted = format!("{size_cm:.2}");
    formatted
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

fn channel(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn rgba(value: [u8; 4]) -> Rgba<u8> {
    Rgba(value)
}

fn glyph_rows(character: char) -> [u8; 7] {
    match character {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 18, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 21, 10],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 16, 30, 1, 1, 30],
        '6' => [14, 16, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 1, 14],
        '/' => [1, 2, 2, 4, 8, 8, 16],
        '.' => [0, 0, 0, 0, 0, 12, 12],
        '|' => [4, 4, 4, 4, 4, 4, 4],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        ':' => [0, 12, 12, 0, 12, 12, 0],
        '?' => [14, 17, 1, 2, 4, 0, 4],
        _ => [0; 7],
    }
}
