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
                    "description": "blank: free canvas; prop: small starting object; humanoid: articulated 6-part T-pose character template with Idle animation."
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

pub fn tool_get_palette_schema() -> Value {
    json!({
        "name": "voxel_get_palette",
        "description": "List all colors in the current palette with their palette index, hex code (#RRGGBB), RGBA values, and semantic group. Optionally pass 'register_colors' with #rrggbb strings to allocate palette indices for custom colors up front.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "register_colors": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "Optional list of '#rrggbb' or '#rrggbbaa' hex colors to register into free palette slots."
                }
            },
            "required": [],
            "additionalProperties": false
        }
    })
}

pub fn tool_generate_schema() -> Value {
    json!({
        "name": "voxel_generate",
        "description": "Generate a primitive voxel shape in a part. Specify either size in voxel counts or size_cm in physical centimeters. Accepts either palette index (1..255) or '#rrggbb' hex string for color, plus optional rig placement (offset, pivot, rotation_deg, parent/parent_id).",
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
                    "description": "Physical extents in centimeters, converted to voxel counts using voxel_size_cm."
                },
                "center": {
                    "type": "array",
                    "items": {"type": "integer"},
                    "minItems": 3,
                    "maxItems": 3,
                    "description": "Center voxel inside the part. Defaults to part center."
                },
                "color": {
                    "type": ["integer", "string"],
                    "description": "Palette index (1-255) or '#rrggbb' hex string (auto-registered in palette). 0/transparent is not allowed."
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
                "offset": {
                    "type": "array",
                    "items": {"type": "number"},
                    "minItems": 3,
                    "maxItems": 3,
                    "description": "Optional local offset in voxel units."
                },
                "pivot": {
                    "type": "array",
                    "items": {"type": "number"},
                    "minItems": 3,
                    "maxItems": 3,
                    "description": "Optional local rotation pivot in voxel units."
                },
                "rotation_deg": {
                    "type": "array",
                    "items": {"type": "number"},
                    "minItems": 3,
                    "maxItems": 3,
                    "description": "Optional Euler rotation [x, y, z] in degrees."
                },
                "parent": {
                    "type": "string",
                    "description": "Optional parent part name."
                },
                "parent_id": {
                    "type": "integer",
                    "description": "Optional parent part id."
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

pub fn tool_generate_humanoid_schema() -> Value {
    json!({
        "name": "voxel_generate_humanoid",
        "description": "Generate a complete articulated 6-part voxel humanoid character (Torso, Cabeza, Brazo Izq, Brazo Der, Pierna Izq, Pierna Der) with proper anatomical proportions, joint pivots, parent-child rigging, boots, gear, and Idle animation. Use this FIRST for any human/character request (e.g. T-pose, post-apocalyptic survivor, knight, sci-fi), then optionally refine with voxel_edit/voxel_generate/voxel_batch.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "name": {"type": "string", "description": "Optional project name."},
                "pose": {
                    "type": "string",
                    "enum": ["tpose", "apose", "idle"],
                    "default": "tpose",
                    "description": "Character arm pose: tpose (horizontal arms along +-X), apose (angled 35 deg), or idle."
                },
                "build": {
                    "type": "string",
                    "enum": ["male", "female", "athletic", "heavy"],
                    "default": "male",
                    "description": "Body proportions."
                },
                "theme": {
                    "type": "string",
                    "enum": ["default", "postapocalyptic", "raider", "survivor", "scifi", "knight"],
                    "default": "default",
                    "description": "Outfit & sculpted gear style. 'postapocalyptic'/'raider'/'survivor' adds chest harness, utility belt, asymmetrical shoulder pauldron, forearm wraps, knee pads, respirator mask, goggles, and tactical backpack."
                },
                "height_voxels": {
                    "type": "integer",
                    "minimum": 24,
                    "maximum": 96,
                    "default": 48,
                    "description": "Total character height in voxels (default 48)."
                },
                "skin_color": {"type": ["integer", "string"], "description": "Optional skin palette index or #rrggbb."},
                "hair_color": {"type": ["integer", "string"], "description": "Optional hair/beard palette index or #rrggbb."},
                "shirt_color": {"type": ["integer", "string"], "description": "Optional jacket/shirt palette index or #rrggbb."},
                "pants_color": {"type": ["integer", "string"], "description": "Optional pants palette index or #rrggbb."},
                "armor_color": {"type": ["integer", "string"], "description": "Optional leather/armor/backpack palette index or #rrggbb."},
                "boot_color": {"type": ["integer", "string"], "description": "Optional boot palette index or #rrggbb."},
                "accent_color": {"type": ["integer", "string"], "description": "Optional accent/rust/emblem palette index or #rrggbb."},
                "replace_project": {"type": "boolean", "default": true, "description": "Replace current project parts (true) or append character parts to current project (false)."}
            },
            "required": [],
            "additionalProperties": false
        }
    })
}

pub fn tool_generate_cup_schema() -> Value {
    json!({
        "name": "voxel_generate_cup",
        "description": "Genera una taza proporcionada y hueca, con pared fina, base reforzada, asa tubular abierta en C unida al exterior en dos puntos y detalles cerámicos discretos.",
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
                "color": {"type": ["integer", "string"], "default": 49, "description": "Color principal (índice o #rrggbb)."},
                "accent_color": {"type": ["integer", "string"], "default": 36, "description": "Color secundario (índice o #rrggbb)."},
                "trim_color": {"type": ["integer", "string"], "default": 53, "description": "Color de detalles (índice o #rrggbb)."}
            },
            "additionalProperties": false
        }
    })
}

pub fn tool_set_voxel_size_schema() -> Value {
    json!({
        "name": "voxel_set_voxel_size",
        "description": "Change the project's voxel resolution while preserving physical dimensions. Finer settings subdivide voxels; coarser settings merge them using the majority color.",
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
        "description": "Edit voxels in a part with set/clear/paint, flood fill, a 3D box, or a spherical brush. Accepts palette indices (0..255) or '#rrggbb' hex colors. Coordinates are local part voxels, with +Y pointing up.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "operation": {
                    "type": "string",
                    "enum": ["set", "clear", "paint", "fill", "box", "brush"],
                    "description": "set: add/overwrite voxels; clear: remove voxels; paint: recolor existing voxels; fill: flood fill connected region; box: fill/clear 3D box (color 0 clears); brush: spherical brush (mode add/paint/erase)."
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
                    "description": "Inclusive local voxel box for set/clear/paint/box."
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
                    "type": ["integer", "string"],
                    "description": "Palette index (0..=255) or '#rrggbb' hex string. 0 or 'none' clears/erases."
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

pub fn tool_batch_schema() -> Value {
    json!({
        "name": "voxel_batch",
        "description": "Execute multiple sculpting/rigging operations atomically in a single call and a single undo step (rolls back completely if any step fails). Useful for layering gear, armor, details, and transforms cleanly.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "operations": {
                    "type": "array",
                    "minItems": 1,
                    "maxItems": 100,
                    "items": {
                        "type": "object",
                        "properties": {
                            "tool": {
                                "type": "string",
                                "enum": ["add_part", "generate", "edit", "transform_part", "set_parent"],
                                "description": "Sub-operation name."
                            },
                            "arguments": {
                                "type": "object",
                                "description": "Arguments object matching the corresponding voxel_<tool> schema."
                            }
                        },
                        "required": ["tool", "arguments"],
                        "additionalProperties": false
                    }
                }
            },
            "required": ["operations"],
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
                "pivot": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "Optional local pivot in voxels."},
                "rotation_deg": {"type": "array", "items": {"type": "number"}, "minItems": 3, "maxItems": 3, "description": "Optional Euler angles in degrees."},
                "parent": {"type": "string", "description": "Optional parent part name."},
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
        "description": "Reparent a part, or make it a root part by omitting parent/parent_id or setting parent_id to null.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "part": {"type": "string", "description": "Child part name."},
                "part_id": {"type": "integer", "description": "Child part id."},
                "parent": {"type": "string", "description": "Parent part name."},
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
        tool_get_palette_schema(),
        tool_set_voxel_size_schema(),
        tool_generate_humanoid_schema(),
        tool_generate_schema(),
        tool_generate_cup_schema(),
        tool_edit_schema(),
        tool_batch_schema(),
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
