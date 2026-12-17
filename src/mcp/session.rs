//! Sesión de trabajo del servidor MCP.
//!
//! Reutiliza `StudioService` (mismo historial, plantillas, repositorio y
//! exportadores que la interfaz gráfica) y añade un estado mínimo propio:
//! la simetría que aplicarán las próximas operaciones de generación.

use crate::application::studio_service::StudioService;
use crate::domain::entities::voxel::{VoxelPart, VoxelProject};
use crate::infrastructure::repository_fs::FsProjectRepository;
use crate::routes::public::PublicRoutes;
use serde_json::{Value, json};
use std::path::Path;

pub struct McpSession {
    pub service: StudioService,
}

impl Default for McpSession {
    fn default() -> Self {
        Self::new()
    }
}

impl McpSession {
    pub fn new() -> Self {
        Self {
            service: StudioService::new(PublicRoutes::resolve(), Box::new(FsProjectRepository)),
        }
    }

    pub fn project(&self) -> &VoxelProject {
        &self.service.project
    }

    pub fn project_mut(&mut self) -> &mut VoxelProject {
        &mut self.service.project
    }

    /// Información completa de la escena, pensada para que una IA decida qué hacer.
    pub fn info(&self) -> Value {
        let project = self.project();
        let parts: Vec<Value> = project.parts.iter().map(|p| self.part_info(p)).collect();
        json!({
            "name": project.name,
            "voxel_size_cm": project.voxel_size_cm,
            "total_voxels": project.total_voxels(),
            "active_part_idx": project.active_part_idx,
            "active_part": project.active_part().map(|p| self.part_info(p)),
            "parts": parts,
            "symmetry": {
                "x": self.service.mirror.x,
                "y": self.service.mirror.y,
                "z": self.service.mirror.z
            },
            "palette_colors": project.palette.iter().filter(|c| c[3] != 0).count(),
            "current_file": self.service.current_file.as_ref().map(|p| p.to_string_lossy())
        })
    }

    pub fn part_info(&self, part: &VoxelPart) -> Value {
        json!({
            "id": part.id,
            "name": part.name,
            "parent_id": part.parent_id,
            "size": part.size,
            "voxel_count": part.voxels.len(),
            "visible": part.visible,
            "locked": part.locked,
            "offset": part.offset,
            "pivot": part.pivot,
            "rotation_deg": part.rotation_deg,
            "size_cm": part.size.map(|axis| axis as f32 * self.project().voxel_size_cm),
            "offset_cm": part.offset.map(|axis| axis * self.project().voxel_size_cm),
            "pivot_cm": part.pivot.map(|axis| axis * self.project().voxel_size_cm)
        })
    }

    pub fn rgba_hex(rgba: [u8; 4]) -> String {
        format!(
            "#{:02x}{:02x}{:02x}{:02x}",
            rgba[0], rgba[1], rgba[2], rgba[3]
        )
    }

    /// Acepta un índice de paleta (número, `0` = borrar) o un color hex
    /// (`#rrggbb` / `#rrggbbaa`). Los hex nuevos se registran en la paleta.
    pub fn resolve_color(&mut self, value: Option<&Value>) -> Result<u8, String> {
        let Some(value) = value else {
            return Err("Falta el parámetro 'color'".to_string());
        };

        if let Some(index) = value.as_u64() {
            if index > 255 {
                return Err("Índice de color fuera de rango (0..=255)".to_string());
            }
            return Ok(index as u8);
        }

        let raw = value
            .as_str()
            .ok_or_else(|| "'color' debe ser un índice o una cadena '#rrggbb'".to_string())?
            .trim();
        let lower = raw.to_ascii_lowercase();
        if lower == "none" || lower == "erase" || lower == "transparent" || lower == "0" {
            return Ok(0);
        }
        if let Ok(index) = lower.parse::<u8>() {
            return Ok(index);
        }

        let hex = raw.strip_prefix('#').unwrap_or(raw);
        if hex.len() != 6 && hex.len() != 8 {
            return Err(format!(
                "Color hex inválido: '{raw}' (usa #rrggbb o #rrggbbaa)"
            ));
        }
        let r = u8::from_str_radix(&hex[0..2], 16).map_err(|_| "Color hex inválido".to_string())?;
        let g = u8::from_str_radix(&hex[2..4], 16).map_err(|_| "Color hex inválido".to_string())?;
        let b = u8::from_str_radix(&hex[4..6], 16).map_err(|_| "Color hex inválido".to_string())?;
        let a = if hex.len() == 8 {
            u8::from_str_radix(&hex[6..8], 16).map_err(|_| "Color hex inválido".to_string())?
        } else {
            255
        };
        let rgba = [r, g, b, a];

        // Reutiliza el índice si el color ya existe en la paleta.
        for (i, entry) in self.project().palette.iter().enumerate().skip(1) {
            if *entry == rgba {
                return Ok(i as u8);
            }
        }
        // Si no, registra el color en el primer hueco libre.
        for (i, entry) in self.project_mut().palette.iter_mut().enumerate().skip(1) {
            if *entry == [0, 0, 0, 0] {
                *entry = rgba;
                return Ok(i as u8);
            }
        }
        Err("La paleta está llena (255 colores)".to_string())
    }

    /// Deshace la última mutación fallida sin dejar rastro en `redo`.
    pub fn discard_last_undo(&mut self) {
        self.service.undo_stack.pop();
    }

    pub fn ensure_parent_dir(path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("No se pudo crear '{}': {e}", parent.display()))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn color_resolution_accepts_indices_and_hex() {
        let mut s = McpSession::new();
        assert_eq!(s.resolve_color(Some(&json!(0))).unwrap(), 0);
        assert_eq!(s.resolve_color(Some(&json!(12))).unwrap(), 12);
        let c = s.resolve_color(Some(&json!("#ff8800"))).unwrap();
        assert!(c > 0);
        assert_eq!(s.project().color_rgba(c), [255, 136, 0, 255]);
        // La segunda vez reutiliza el mismo índice.
        assert_eq!(s.resolve_color(Some(&json!("#ff8800"))).unwrap(), c);
        assert_eq!(s.resolve_color(Some(&json!("none"))).unwrap(), 0);
    }

    #[test]
    fn info_reports_active_part_and_symmetry() {
        let s = McpSession::new();
        let info = s.info();
        assert_eq!(info["parts"].as_array().unwrap().len(), 1);
        assert_eq!(info["active_part"]["name"], "Modelo");
        assert_eq!(info["symmetry"]["x"], false);
    }
}
