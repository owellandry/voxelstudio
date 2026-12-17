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
