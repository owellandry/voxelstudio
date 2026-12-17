use crate::domain::services::generators::ShapeKind;
use serde_json::{Value, json};

pub fn tool_create_project_schema() -> Value {
    json!({
        "name": "voxel_create_project",
        "description": "Create a new project from a template and choose the physical edge length of each voxel.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "template": {
                    "type": "string",
                    "enum": ["blank", "prop", "humanoid"],
                    "description": "blank: free canvas; prop: small starting object; humanoid: anatomical character template with 6 parts and animations."
                },
                "name": {
                    "type": "string",
                    "description": "Optional project name."
                },
                "voxel_size_cm": {
                    "type": "number",
                    "enum": [0.25, 0.5, 1.0],
                    "description": "Physical edge length of each voxel in centimeters. Defaults to 0.25 cm for detailed MCP-created models. Set 0.5 or 1.0 for larger, coarser voxels."
                }
            },
            "required": ["template"],
            "additionalProperties": false
        }
    })
}

pub fn tool_generate_schema() -> Value {
    json!({
        "name": "voxel_generate",
        "description": "Generate a primitive voxel shape in a part. Specify either size in voxel counts or size_cm in physical centimeters; size_cm is converted using the project's selected voxel size. Smaller voxel sizes let the same object use more voxels and finer detail.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "part": {
                    "type": "string",
                    "description": "Part name. Created when missing."
                },
                "shape": {
                    "type": "string",
                    "enum": ShapeKind::all().map(|s| s.to_string()).to_vec(),
                    "description": "Primitive to generate."
                },
                "size": {
                    "type": "array",
                    "items": {"type": "integer", "minimum": 1},
                    "minItems": 3,
                    "maxItems": 3,
                    "description": "Extents in voxels. box: [width,height,depth]. sphere/ellipsoid: diameters. cylinder/cone: extents along the selected axis plus two diameters. pyramid: [base_width,height,base_depth] for axis y."
                },
                "size_cm": {
                    "type": "array",
                    "items": {"type": "number", "exclusiveMinimum": 0},
                    "minItems": 3,
                    "maxItems": 3,
                    "description": "Physical extents in centimeters, in the same axis order as size. Converted to voxel counts using voxel_size_cm; each dimension rounds to the nearest voxel. Use this to keep object dimensions consistent when changing resolution. The bounding volume is limited to 2000000 cells per generated shape."
                },
                "center": {
                    "type": "array",
                    "items": {"type": "integer"},
                    "minItems": 3,
                    "maxItems": 3,
                    "description": "Center voxel. Defaults to the part center, or the middle of part_size/new 32 cube."
                },
                "color": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": 255,
                    "description": "Palette index (1-255). 0 is empty and is not allowed here."
                },
                "axis": {
                    "type": "string",
                    "enum": ["x", "y", "z"],
                    "description": "Axis for cylinder, cone and pyramid. Default y."
                },
                "hollow": {
                    "type": "boolean",
                    "description": "Keep only the shell and remove interior voxels. Default false."
                },
                "part_size": {
                    "type": "array",
                    "items": {"type": "integer", "minimum": 1},
                    "minItems": 3,
                    "maxItems": 3,
                    "description": "Optional size for a newly created part. If omitted, the shape bounds plus 2 voxels of padding are used."
                },
                "mirror": {
                    "type": "object",
                    "properties": {
                        "x": {"type": "boolean"},
                        "y": {"type": "boolean"},
                        "z": {"type": "boolean"}
                    },
                    "additionalProperties": false,
                    "description": "Mirror the generated shape around its center on the given axes."
                }
            },
            "required": ["part", "shape", "color"],
            "oneOf": [
                {"required": ["size"], "not": {"required": ["size_cm"]}},
                {"required": ["size_cm"], "not": {"required": ["size"]}}
            ],
            "additionalProperties": false
        }
    })
}

pub fn tool_generate_cup_schema() -> Value {
    json!({
        "name": "voxel_generate_cup",
        "description": "Genera una taza proporcionada y hueca, con pared fina, base reforzada, asa tubular abierta en C unida al exterior en dos puntos y detalles cerámicos discretos. Las dimensiones se expresan en centímetros y se convierten a voxeles según la resolución del proyecto.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "part": {"type": "string", "default": "Taza", "description": "Nombre de la parte nueva. Reutiliza una parte vacía con el mismo nombre."},
                "diameter_cm": {"type": "number", "minimum": 6, "maximum": 40, "default": 9},
                "height_cm": {"type": "number", "minimum": 6, "maximum": 40, "default": 10},
                "wall_thickness_cm": {"type": "number", "minimum": 0.25, "maximum": 1.5, "default": 0.5},
                "bottom_thickness_cm": {"type": "number", "minimum": 0.25, "maximum": 2, "default": 0.75},
                "handle": {"type": "boolean", "default": true},
                "handle_width_cm": {"type": "number", "minimum": 2, "maximum": 10, "default": 4},
                "handle_thickness_cm": {"type": "number", "minimum": 0.5, "maximum": 2.5, "default": 1.25},
                "decorated": {"type": "boolean", "default": true},
                "color": {"type": "integer", "minimum": 1, "maximum": 255, "default": 49, "description": "Color principal de porcelana."},
                "accent_color": {"type": "integer", "minimum": 1, "maximum": 255, "default": 36, "description": "Color del esmalte y de las bandas finas."},
                "trim_color": {"type": "integer", "minimum": 1, "maximum": 255, "default": 53, "description": "Color de los filetes y del medallón frontal."}
            },
            "additionalProperties": false
        }
    })
}

pub fn tool_set_voxel_size_schema() -> Value {
    json!({
        "name": "voxel_set_voxel_size",
        "description": "Change the project's voxel resolution while preserving physical dimensions. Finer settings subdivide voxels; coarser settings merge them using the majority color. Use size_cm in voxel_generate to create geometry at a target physical size.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "voxel_size_cm": {
                    "type": "number",
                    "enum": [0.25, 0.5, 1.0],
                    "description": "Voxel edge length in centimeters."
                }
            },
            "required": ["voxel_size_cm"],
            "additionalProperties": false
        }
    })
}

pub fn tool_edit_schema() -> Value {
    json!({
        "name": "voxel_edit",
        "description": "Edit voxels in a part with set/clear/paint, flood fill, a 3D box, or a spherical brush. Coordinates are local part voxels, with the positive Y axis pointing up.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "operation": {
                    "type": "string",
                    "enum": ["set", "clear", "paint", "fill", "box", "brush"],
                    "description": "set: add/overwrite voxels; clear: remove voxels; paint: recolor existing voxels; fill: flood fill a connected region; box: fill/clear a 3D box (color 0 clears); brush: spherical brush (use mode add/paint/erase)."
                },
                "part": {"type": "string", "description": "Part name. Defaults to the active part."},
                "part_id": {"type": "integer", "description": "Part id. Overrides part when both identify the same part."},
                "coordinates": {
                    "type": "array",
                    "items": {"type": "array", "items": {"type": "integer"}, "minItems": 3, "maxItems": 3},
                    "description": "Explicit local voxel coordinates. Used by set/clear/paint/fill."
                },
                "box": {
                    "type": "object",
                    "properties": {
                        "min": {"type": "array", "items": {"type": "integer"}, "minItems": 3, "maxItems": 3},
                        "max": {"type": "array", "items": {"type": "integer"}, "minItems": 3, "maxItems": 3}
                    },
                    "required": ["min", "max"],
                    "additionalProperties": false,
                    "description": "Inclusive local voxel box for set/clear/box."
                },
                "center": {
                    "type": "array",
                    "items": {"type": "integer"},
                    "minItems": 3,
                    "maxItems": 3,
                    "description": "Center voxel for fill/brush."
                },
                "radius": {"type": "integer", "minimum": 1, "description": "Brush radius in voxels. Default 1."},
                "color": {
                    "type": "integer",
                    "minimum": 0,
                    "maximum": 255,
                    "description": "Palette index. 0 clears/erases. Defaults to 1 for set/box/brush add and to 0 for clear."
                },
                "mode": {
                    "type": "string",
                    "enum": ["add", "paint", "erase"],
                    "description": "Brush mode. Default add."
                },
                "mirror": {
                    "type": "object",
                    "properties": {
                        "x": {"type": "boolean"},
                        "y": {"type": "boolean"},
                        "z": {"type": "boolean"}
                    },
                    "additionalProperties": false,
                    "description": "Mirror edits around the part bounds on the given axes."
                }
            },
            "required": ["operation"],
            "additionalProperties": false
        }
    })
}

pub fn tool_add_part_schema() -> Value {
    json!({
        "name": "voxel_add_part",
        "description": "Add a new part to the current project.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "name": {"type": "string", "description": "Part name. Suffixed automatically when it already exists."},
                "size": {"type": "array", "items": {"type": "integer", "minimum": 1}, "minItems": 3, "maxItems": 3, "description": "Voxel size. Default [32,32,32]."},
                "offset": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "Local offset measured in voxels. Default [0,0,0]."},
                "parent_id": {"type": "integer", "description": "Optional parent part id."}
            },
            "required": ["name"],
            "additionalProperties": false
        }
    })
}

pub fn tool_set_parent_schema() -> Value {
    json!({
        "name": "voxel_set_parent",
        "description": "Reparent a part, or make it a root part by setting parent_id to null.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "part": {"type": "string", "description": "Child part name."},
                "part_id": {"type": "integer", "description": "Child part id."},
                "parent_id": {"type": "integer", "description": "Parent part id, or omit/null for a root part."}
            },
            "required": [],
            "additionalProperties": false
        }
    })
}

pub fn tool_transform_part_schema() -> Value {
    json!({
        "name": "voxel_transform_part",
        "description": "Set a part's local offset and pivot in voxel units, or its rotation (degrees, XYZ).",
        "inputSchema": {
            "type": "object",
            "properties": {
                "part": {"type": "string", "description": "Part name."},
                "part_id": {"type": "integer", "description": "Part id."},
                "offset": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "Local offset in voxels."},
                "rotation_deg": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "Euler angles in degrees."},
                "pivot": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "Local pivot in voxels."}
            },
            "required": [],
            "additionalProperties": false
        }
    })
}

pub fn tool_duplicate_part_schema() -> Value {
    json!({
        "name": "voxel_duplicate_part",
        "description": "Duplicate a part. The copy is offset 2 voxels on X and becomes active.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "part": {"type": "string", "description": "Part name."},
                "part_id": {"type": "integer", "description": "Part id."}
            },
            "required": [],
            "additionalProperties": false
        }
    })
}

pub fn tool_remove_part_schema() -> Value {
    json!({
        "name": "voxel_remove_part",
        "description": "Remove a part. Children are reparented to the root and animation tracks for the part are removed. At least one part must remain.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "part": {"type": "string", "description": "Part name."},
                "part_id": {"type": "integer", "description": "Part id."}
            },
            "required": [],
            "additionalProperties": false
        }
    })
}

pub fn tool_get_project_schema() -> Value {
    json!({
        "name": "voxel_get_project",
        "description": "Return project summary and optionally one part's voxels.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "part": {"type": "string", "description": "Optional part name to include in the response."},
                "part_id": {"type": "integer", "description": "Optional part id to include in the response."},
                "include_voxels": {"type": "boolean", "description": "Include voxel coordinates/colors for the selected part. Requires part or part_id."},
                "max_voxels": {"type": "integer", "minimum": 1, "maximum": 100000, "description": "Maximum voxels to return. Default 5000."}
            },
            "required": [],
            "additionalProperties": false
        }
    })
}

pub fn tool_export_schema() -> Value {
    json!({
        "name": "voxel_export",
        "description": "Export the project to .vxst, .vxls, .vox, .obj (plus .mtl) or .ply. Mesh exports fail when there are no visible voxels; check voxel_get_project before exporting.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "Destination path. Format is inferred from the extension."}
            },
            "required": ["path"],
            "additionalProperties": false
        }
    })
}

pub fn tool_preview_schema() -> Value {
    json!({
        "name": "voxel_preview",
        "description": "Genera una lámina PNG con ocho vistas del modelo: superior, inferior, frente, atrás, izquierda, derecha y dos ángulos 3/4. El frente mira desde +Z y la derecha desde +X. Tamaño por defecto: 1920x1080.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "Ruta de destino con extension .png."},
                "width": {"type": "integer", "minimum": 800, "maximum": 4096, "default": 1920, "description": "Ancho de la imagen."},
                "height": {"type": "integer", "minimum": 450, "maximum": 4096, "default": 1080, "description": "Alto de la imagen."}
            },
            "required": ["path"],
            "additionalProperties": false
        }
    })
}

pub fn tool_import_schema() -> Value {
    json!({
        "name": "voxel_import",
        "description": "Import a .vxst, .vxls or .vox file and replace the current project.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "path": {"type": "string", "description": "Source file path."}
            },
            "required": ["path"],
            "additionalProperties": false
        }
    })
}

pub fn tool_undo_schema() -> Value {
    json!({
        "name": "voxel_undo",
        "description": "Undo the last project modification.",
        "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false}
    })
}

pub fn tool_redo_schema() -> Value {
    json!({
        "name": "voxel_redo",
        "description": "Redo the last undone project modification.",
        "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false}
    })
}

pub fn all_schemas() -> Vec<Value> {
    vec![
        tool_create_project_schema(),
        tool_set_voxel_size_schema(),
        tool_generate_schema(),
        tool_generate_cup_schema(),
        tool_edit_schema(),
        tool_add_part_schema(),
        tool_set_parent_schema(),
        tool_transform_part_schema(),
        tool_duplicate_part_schema(),
        tool_remove_part_schema(),
        tool_get_project_schema(),
        tool_export_schema(),
        tool_preview_schema(),
        tool_import_schema(),
        tool_undo_schema(),
        tool_redo_schema(),
    ]
}
