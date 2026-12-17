use serde::{Deserialize, Serialize};

pub type VoxelCoord = [i32; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StudioMode {
    Modeling,
    Rig,
    Animation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    Add,
    Erase,
    Paint,
    Fill,
    BoxAdd,
    BoxErase,
    Eyedropper,
}

impl ToolKind {
    pub fn label(self) -> &'static str {
        match self {
            ToolKind::Add => "Añadir (1)",
            ToolKind::Erase => "Borrar (2)",
            ToolKind::Paint => "Pintar (3)",
            ToolKind::Fill => "Relleno (4)",
            ToolKind::BoxAdd => "Caja + (5)",
            ToolKind::BoxErase => "Caja - (6)",
            ToolKind::Eyedropper => "Cuentagotas (7)",
        }
    }

    pub fn short_desc(self) -> &'static str {
        match self {
            ToolKind::Add => "Coloca vóxeles sobre la cara apuntada",
            ToolKind::Erase => "Elimina el vóxel apuntado",
            ToolKind::Paint => "Cambia el color de vóxeles existentes",
            ToolKind::Fill => "Rellena vóxeles conectados del mismo color",
            ToolKind::BoxAdd => "Arrastra de un punto a otro para crear un bloque 3D",
            ToolKind::BoxErase => "Arrastra de un punto a otro para borrar un bloque 3D",
            ToolKind::Eyedropper => "Copia el color del vóxel apuntado",
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MirrorAxes {
    pub x: bool,
    pub y: bool,
    pub z: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Interpolation {
    Linear,
    EaseInOut,
    Step,
}

impl Interpolation {
    pub fn label(self) -> &'static str {
        match self {
            Interpolation::Linear => "Lineal",
            Interpolation::EaseInOut => "Suave",
            Interpolation::Step => "Paso",
        }
    }
}
