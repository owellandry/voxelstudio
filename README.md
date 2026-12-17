# VoxelStudio

Estudio 3D en **Rust** dedicado exclusivamente al **modelado Voxel Art y creación de personajes por partes**, con una interfaz estilo Blender/MagicaVoxel simple y directa.

## Características

- **Lienzo voxel libre al iniciar**: crea modelos desde cero con cubitos. El área de dibujo se amplía al colocar vóxeles fuera de sus bordes o sobre la grilla; no hace falta encajar el modelo en una cabeza o parte predeterminada.
- **Capas y partes opcionales**: añade capas para organizar el modelo o usa la plantilla humanoide si quieres crear y animar un personaje articulado.
- **Tres modos de trabajo**: `1 Modelado`, `2 Rig` para jerarquía y pivotes, y `3 Animación` para poses y keyframes. Cambia con `Ctrl+1`, `Ctrl+2` y `Ctrl+3`.
- **Motor 3D OpenGL (`eframe` + `glow`)** con iluminación direccional + hemisférica, **Ambient Occlusion por vóxel** y bordes de vóxel activables.
- **Personajes articulados por partes (`Outliner`)**:
  - Plantilla opcional **Personaje Humanoide** (`Cabeza`, `Torso`, `Brazo Izq`, `Brazo Der`, `Pierna Izq`, `Pierna Der`) con pivotes anatómicos para rotar y posar extremidades.
  - Añadir, duplicar, eliminar, ocultar, bloquear y redimensionar cada parte.
- **Herramientas de Voxel Art**:
  - `1` **Añadir** (con pincel `1x1`, `3x3`, `5x5`)
  - `2` **Borrar**
  - `3` **Pintar**
  - `4` **Relleno 3D (Flood Fill)**
  - `5` **Caja +** / `6` **Caja -** (arrastrar bloque 3D)
  - `7` **Cuentagotas** (`Alt + Clic`)
- **Simetría en tiempo real**: Espejo en ejes `X`, `Y`, `Z`.
- **Resolución física configurable**: elige vóxeles de `0,25 cm`, `0,5 cm` o `1 cm` por lado. Los archivos de proyecto conservan esta escala y las medidas físicas se muestran al MCP.
- **Historial completo**: Deshacer (`Ctrl+Z`) y Rehacer (`Ctrl+Y`).
- **Formatos soportados**:
  - Proyecto nativo `.vxst` (guarda partes, pivotes, rotaciones, paleta y vóxeles).
  - **Importar y Exportar `.vox`** (MagicaVoxel).
  - **Exportar `.obj` + `.mtl`** y **`.ply`** (listos para Blender, Godot, Unity, etc.).

## Controles del Viewport 3D

- `Ctrl+1`: Modelado · `Ctrl+2`: Rig · `Ctrl+3`: Animación
- **Modo Rig**: clic izquierdo para seleccionar una parte; configura su padre y pivote en el panel derecho.
- **Clic Izquierdo**: Aplicar herramienta activa
- **Shift + Clic Izquierdo**: Borrar rápido (en modo Añadir)
- **Alt + Clic Izquierdo**: Cuentagotas de color
- **Ctrl + Clic Izquierdo**: Seleccionar parte del personaje en el viewport
- **Clic Derecho o Botón Central + Arrastrar**: Orbitar cámara
- **Shift + Clic Derecho/Medio + Arrastrar**: Mover (Pan) cámara
- **Rueda del ratón**: Zoom
- **F / Home**: Centrar cámara en el modelo
- **G**: Mostrar / Ocultar grilla del piso
- **X / Y / Z**: Activar / Desactivar simetría

## Ejecutar

```powershell
cargo run --release
```

## Servidor MCP para IA

VoxelStudio incluye un servidor **MCP (Model Context Protocol)** sobre **stdio** usando JSON-RPC 2.0. Cualquier cliente MCP (por ejemplo, un asistente de IA) puede lanzar el binario y usar herramientas para crear, generar, editar, inspeccionar y exportar proyectos sin abrir la interfaz gráfica. El servidor es *headless*: no abre ventana y mantiene un solo proyecto en memoria por proceso.

> `stdout` se reserva exclusivamente para el protocolo MCP. Los logs y errores van a `stderr`.

### Ejecutar

```powershell
# Modo desarrollo
cargo run -- mcp

# Binario release ya compilado
cargo build --release
.\target\release\voxelstudio.exe mcp

# Arrancar con un proyecto existente
.\target\release\voxelstudio.exe mcp --project assets\templates\personaje_base.vxls
```

También acepta `--mcp` o `--stdio`, y `--project <ruta>` / `--project=<ruta>`.

### Configurar un cliente MCP

Ejemplo genérico de configuración (ruta real al binario):

```json
{
  "mcpServers": {
    "voxelstudio": {
      "command": "C:\\Users\\owell\\Pictures\\bimopi\\voxelstudio\\target\\release\\voxelstudio.exe",
      "args": ["mcp"]
    }
  }
}
```

Para usar el proyecto desde la raíz sin compilar release, `command` puede ser `cargo` y `args` `["run", "--", "mcp"]`, pero es más lento.

### Herramientas disponibles

| Herramienta | Para qué sirve |
|---|---|
| `voxel_create_project` | Crea un proyecto con plantilla `blank`, `prop` o `humanoid`; por defecto usa `0.25 cm/voxel` para mejorar el detalle MCP, configurable a `0.5` o `1.0`. |
| `voxel_set_voxel_size` | Cambia la resolución y subdivide o combina el modelo conservando sus dimensiones físicas. |
| `voxel_generate` | Genera una primitiva (`box`, `sphere`, `ellipsoid`, `cylinder`, `cone`, `pyramid`) en una parte, creándola si no existe. Acepta dimensiones en vóxeles (`size`) o centímetros (`size_cm`); soporta `hollow` y `mirror`. |
| `voxel_generate_cup` | Genera una taza hueca y proporcionada, con pared fina, base reforzada, asa tubular abierta sin atravesar la boca y detalles cerámicos discretos. Acepta medidas físicas y colores. |
| `voxel_edit` | Edita vóxeles con `set`, `clear`, `paint`, `fill`, `box` o `brush` (modos `add`, `paint`, `erase`). |
| `voxel_add_part` | Añade una parte con nombre, tamaño y offset en voxeles, y padre opcional. |
| `voxel_set_parent` | Reasigna el padre de una parte o la convierte en parte raíz (`parent_id: null`). |
| `voxel_transform_part` | Cambia el `offset` y el `pivot` (en voxeles), o la rotación de una parte. |
| `voxel_duplicate_part` | Duplica una parte (copia desplazada 2 en X). |
| `voxel_remove_part` | Elimina una parte; sus hijos quedan raíz y se liberan sus tracks de animación. |
| `voxel_get_project` | Resumen del proyecto y, opcionalmente, vóxeles de una parte con `include_voxels` y `max_voxels`. |
| `voxel_export` | Exporta a `.vxst`, `.vxls`, `.vox`, `.obj` (+ `.mtl`) o `.ply`; rechaza mallas vacías y requiere voxeles visibles. |
| `voxel_preview` | Guarda un PNG 1920×1080 con ocho vistas: superior, inferior, frente, atrás, izquierda, derecha y dos ángulos 3/4. Acepta `width` y `height` opcionales. |
| `voxel_import` | Importa `.vxst`, `.vxls` o `.vox` y reemplaza el proyecto en memoria. |
| `voxel_undo` / `voxel_redo` | Deshacer/rehacer modificaciones del proyecto. |

### Generación procedural

Para objetos habituales, usa primero el generador especializado disponible. `voxel_generate_cup` crea una taza funcional con paredes y asa dimensionadas juntas; evita construirla como un cilindro macizo más un círculo independiente. En modelos compuestos, usa piezas separadas para componentes que se mueven, pero conecta los elementos estructurales solo en sus puntos de unión. Mantén las paredes delgadas, refuerza la base y conserva libres las aperturas funcionales.

`voxel_create_project` usa `0.25 cm/voxel` por defecto en MCP. Para conservar una escala más ligera, se puede elegir `0.5` o `1.0 cm/voxel`. Prefiere `size_cm` y parámetros físicos cuando el tamaño real importe.

`voxel_generate_cup` admite `part`, `diameter_cm`, `height_cm`, `wall_thickness_cm`, `bottom_thickness_cm`, `handle`, `handle_width_cm`, `handle_thickness_cm`, `decorated` y los índices `color`, `accent_color` y `trim_color`. Ejemplo:

```json
{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"voxel_generate_cup","arguments":{"part":"Taza","diameter_cm":10,"height_cm":10}}}
```

`voxel_generate` acepta:

- `part`: nombre de la parte. Si no existe, se crea.
- `shape`: `box`, `sphere`, `ellipsoid`, `cylinder`, `cone` o `pyramid`.
- `size` o `size_cm` (exactamente uno): dimensiones en vóxeles o centímetros. `size_cm` se convierte usando la resolución del proyecto y redondea al voxel más cercano. Para `box` el orden es `[ancho, alto, profundidad]`; para `sphere`/`ellipsoid` son diámetros; para `cylinder`/`cone` dependen del eje (`axis`, por defecto `y`): `[diámetro, alto, diámetro]`; para `pyramid` con eje `y` es `[ancho_base, alto, profundidad_base]`.
- `center`: vóxel centro. Por defecto, el centro de la parte (o el medio de `part_size`/un cubo de 32 para una parte nueva).
- `color`: índice de paleta `1-255` (0 es vacío).
- `hollow`: deja solo la cáscara y elimina el interior.
- `mirror`: espejo en ejes `x`, `y`, `z` alrededor del centro de la forma.
- `part_size`: tamaño opcional para una parte nueva; si se omite se calcula con 2 vóxeles de margen.

Ejemplo: crear un torso y una cabeza:

```json
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"voxel_generate","arguments":{"part":"Torso","shape":"box","size":[16,16,16],"color":20}}}
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"voxel_generate","arguments":{"part":"Cabeza","shape":"sphere","size":[10,10,10],"color":22}}}
```

Para generar medidas físicas a resolución de 0,25 cm por voxel:

```json
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"voxel_create_project","arguments":{"template":"blank","voxel_size_cm":0.25}}}
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"voxel_generate","arguments":{"part":"Base","shape":"box","size_cm":[10,2,8],"color":20}}}
```

### Edición

`voxel_edit` trabaja en coordenadas locales de la parte (Y positivo hacia arriba):

- `set`: añade/sobrescribe vóxeles (creando espacio si es necesario).
- `clear`: elimina vóxeles dentro de área.
- `paint`: recoloca color solo en vóxeles existentes.
- `fill`: flood fill desde `center` (o el primer vóxel de `coordinates`).
- `box`: rellena o borra una caja 3D inclusiva (`color: 0` borra).
- `brush`: pincel esférico con `center` y `radius`; `mode` es `add`, `paint` o `erase`.

Usa `coordinates` (lista de `[x,y,z]`) o `box` (`{"min":[x,y,z],"max":[x,y,z]}`) para las operaciones de vóxeles, y `mirror` para repetir el cambio por los ejes indicados.

Ejemplo: pincel de pintura en la cabeza y borrado de una caja:

```json
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"voxel_edit","arguments":{"operation":"brush","part":"Cabeza","center":[5,5,5],"radius":2,"color":30,"mode":"paint"}}}
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"voxel_edit","arguments":{"operation":"box","part":"Cabeza","box":{"min":[0,0,0],"max":[2,2,2]},"color":0}}}
```

### Inspección y exportación

`voxel_get_project` devuelve el resumen del proyecto (incluido `voxel_size_cm`, partes, tamaños físicos en cm, vóxeles y animaciones) y, si pasas `part`/`part_id` con `include_voxels: true`, la lista de vóxeles. Usa `max_voxels` (por defecto 5000, máximo 100000) para acotar la respuesta; incluye `truncated` cuando hay más vóxeles.

`voxel_preview` rasteriza el proyecto actual sin abrir la interfaz gráfica y escribe una lámina PNG en la ruta indicada. Por defecto mide 1920×1080 y muestra ocho vistas ortográficas con sombreado y oclusión ambiental por vóxel. Ejemplo:

```json
{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"voxel_preview","arguments":{"path":"C:/temp/modelo_vistas.png"}}}
```

La escala se puede escoger también desde el selector de la barra superior. Al cambiarla, VoxelStudio ajusta la cuadrícula para conservar las dimensiones físicas del modelo. Para generar un modelo de dimensiones físicas fijas con más detalle, selecciona una resolución fina y pasa `size_cm`. Ejemplo: una caja de 30 cm de ancho equivale a 30, 60 o 120 voxeles con resoluciones de 1, 0,5 o 0,25 cm, respectivamente.

Al cambiar la resolución del proyecto, VoxelStudio subdivide los voxeles si se elige un tamaño menor y conserva las dimensiones físicas. Al elegir un voxel más grande, combina los colores por mayoría; ese paso puede perder detalles finos.

Los formatos `.vxls` y `.vxst` guardan la escala física. La importación `.vox` usa 1 cm por voxel porque MagicaVoxel no incluye esta unidad; la exportación `.vox` conserva la cuadrícula, pero no la escala física. Las exportaciones `.obj` y `.ply` usan metros.

Los proyectos viven en memoria. Exporta antes de cerrar el servidor si quieres conservarlos:

```json
{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"voxel_export","arguments":{"path":"C:/temp/personaje.vxst"}}}
```

`voxel_import` reemplaza el proyecto actual. El historial de undo/redo es por proceso y no sobrevive a un reinicio.

### Pruebas

```powershell
cargo test
```
