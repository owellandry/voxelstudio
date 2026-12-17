# Errores de VoxelStudio

Auditoría sobre el commit `9605262`. Marca cada casilla al corregirlo.

- ✔ = reproducido ejecutando el servidor MCP (build debug).
- 📖 = detectado leyendo el código; confírmalo antes de arreglarlo.

Orden sugerido: 6–10, luego 1–5, luego el resto.

Revisión posterior a `9605262`: los puntos 6–22 estaban marcados, pero el arreglo no estaba en el código, salvo el 9 (la caja ya guardaba la herramienta al pulsar). Esos arreglos ya están en el código y `cargo test` pasa. El 23 también quedó resuelto. El 24 y el 25 siguen abiertos.

## Graves: pérdida de datos o caídas

### [x] 1. Un `.vxls` corrupto tumba la app ✔
- **Dónde:** `src/infrastructure/vxls_codec.rs`, `decode_vxls`
- **Causa:** usa `Vec::with_capacity` con contadores leídos del archivo. Además (📖) no limita la descompresión ni valida `size`.
- **Arreglo:** poner límites máximos a cada contador, usar `decoder.take(LIMITE)` y rechazar `size` fuera de `1..=MAX_PART_SIZE`.
- **Comprobar:** un archivo con `parts_len = u32::MAX` devuelve `Err`.

### [x] 2. `brush` con radio enorme tumba el servidor ✔
- **Dónde:** `src/domain/services/sculpt_ops.rs`, `apply_brush`
- **Causa:** `radius` no tiene máximo y `r * r` desborda.
- **Arreglo:** limitar el radio (por ejemplo, 64) y devolver un error claro desde `tool_edit`.
- **Comprobar:** `voxel_edit` con `operation: brush`, `radius: 100000`.

### [x] 3. `voxel_generate` con `center` extremo tumba el servidor ✔
- **Dónde:** `src/domain/services/generators.rs`, `generate_coords`
- **Causa:** sumas `i32` sin comprobar.
- **Arreglo:** validar `center` dentro de ±`MAX_PART_SIZE` antes de generar. Revisar también `size_for_coords`.
- **Comprobar:** `center: [2147483647, 0, 0]` devuelve error.

### [x] 4. Se puede guardar un proyecto que luego no abre ✔
- **Dónde:** `src/mcp/tools/helpers.rs`, `opt_f32` y `opt_f32_array3`
- **Causa:** `1e39` se convierte en infinito y `.vxst` lo escribe como `null`.
- **Arreglo:** rechazar valores no finitos después de convertir a `f32`.
- **Comprobar:** `voxel_transform_part` con `offset: [1e39, 0, 0]` devuelve error.

### [x] 5. Exportar a `.vox` pierde vóxeles sin avisar ✔
- **Dónde:** `src/infrastructure/legacy_io.rs`, `export_vox`
- **Causa:** descarta lo que pasa de 256 por eje y devuelve `Ok`.
- **Arreglo:** devolver error, o dividir en varios modelos.
- **Comprobar:** exportar vóxeles en x=0 y x=300.

### [✔] 6. Muchas ediciones de la interfaz no se pueden deshacer 📖
- **Dónde:** `src/ui/outliner_panel.rs`, `tools_panel.rs`, `timeline_panel.rs`
- **Causa:** no llaman a `push_undo` (nombre, transformaciones, tamaño, desplazar, paleta, visibilidad, bloqueo, poses, ajustes del clip).
- **Arreglo:** llamar a `push_undo` una vez al empezar cada edición (en los `DragValue`, al iniciar el arrastre, no en cada frame).
- **Comprobar:** cada cambio se revierte con un solo Ctrl+Z.

### [✔] 7. "Desplazar Vóxeles" borra vóxeles 📖
- **Dónde:** `src/domain/entities/voxel.rs`, `shift_voxels`
- **Causa:** descarta los que salen del volumen.
- **Arreglo:** ampliar el volumen o impedir el desplazamiento, y añadir deshacer.
- **Comprobar:** desplazar +X y luego -X conserva el modelo.

### [✔] 8. Reducir el volumen deja vóxeles fuera de límites 📖
- **Dónde:** `src/ui/outliner_panel.rs`, "Volumen (Vóxeles)"
- **Causa:** cambia `size` sin tocar `voxels`.
- **Arreglo:** no permitir un tamaño menor que el contenido, o recortar avisando y con deshacer.
- **Comprobar:** ningún vóxel queda con `in_bounds == false`.

### [✔] 9. Caja + puede acabar borrando 📖
- **Dónde:** `src/ui/viewport_view.rs`, bloque `primary_released`
- **Causa:** la herramienta se evalúa al soltar; con Alt pulsado, `add` es `false`.
- **Arreglo:** guardar la herramienta junto a `box_drag_start`.
- **Comprobar:** iniciar Caja +, pulsar Alt y soltar no borra.

### [✔] 10. No avisa de cambios sin guardar 📖
- **Dónde:** `src/ui/app.rs`
- **Causa:** no hay control al cerrar, abrir o crear un proyecto.
- **Arreglo:** añadir un indicador `dirty` y un diálogo de confirmación.
- **Comprobar:** editar y cerrar pide confirmación.

## Lógica incorrecta

### [✔] 11. Simetría incompleta en varios ejes ✔
- **Dónde:** `helpers.rs` `expand_mirror`; `generators.rs` `mirror_coords` (este 📖)
- **Causa:** cada eje refleja solo los puntos originales, no los ya reflejados.
- **Arreglo:** añadir los reflejos al conjunto después de cada eje.
- **Comprobar:** un punto con X+Z produce 4 vóxeles.

### [✔] 12. Espejo descentrado en tamaños pares ✔
- **Dónde:** `generators.rs`, `mirror_coords`
- **Causa:** refleja con `2 * center - q`, pero una forma par está centrada en `center - 0.5`.
- **Arreglo:** usar `2 * center - 1 - q` en los ejes de tamaño par.
- **Comprobar:** caja 8³ con espejo X sigue teniendo 512 vóxeles.

### [✔] 13. Una esfera de tamaño 8 mide 9 ✔
- **Dónde:** `generators.rs`, rama `Sphere | Ellipsoid`
- **Causa:** recorre `center ± size / 2`, ambos extremos incluidos.
- **Arreglo:** recorrer exactamente `size` celdas y medir desde su centro real. Revisar cilindro, cono y pirámide.
- **Comprobar:** los límites ocupan 8 vóxeles por eje.

### [✔] 14. Contador erróneo en `paint` y `clear` ✔ (`clear` 📖)
- **Dónde:** `src/mcp/tools/edit.rs`
- **Causa:** `changed as usize` convierte un `bool`.
- **Arreglo:** contar cada vóxel modificado.
- **Comprobar:** pintar 27 responde 27.

### [✔] 15. Una operación fallida borra el historial de rehacer ✔
- **Dónde:** `src/application/studio_service.rs`, `push_undo`, y quienes luego hacen `pop`
- **Causa:** `push_undo` vacía `redo_stack` antes de saber si habrá cambios. Un trazo sin cambios en la interfaz deja además un deshacer vacío (📖).
- **Arreglo:** guardar la copia y confirmarla solo si hubo cambios.
- **Comprobar:** editar, deshacer, fallar una edición y rehacer funciona.

### [✔] 16. Duplicar dos veces repite nombres ✔
- **Dónde:** `voxel.rs`, `duplicate_part`
- **Arreglo:** generar un nombre único.
- **Comprobar:** dos duplicados tienen nombres distintos.

### [✔] 17. Cambiar o eliminar un padre rompe las animaciones 📖
- **Dónde:** `voxel.rs`, `set_part_parent`
- **Causa:** recalcula la pose base, pero no los keyframes.
- **Arreglo:** convertir cada keyframe al espacio del nuevo padre.
- **Comprobar:** la animación se ve igual antes y después.

### [✔] 18. El bloqueo se ignora en varias acciones 📖
- **Dónde:** `parts.rs` `tool_transform_part`; `top_bar.rs` (voltear, ahuecar, vaciar); `outliner_panel.rs` (desplazar)
- **Arreglo:** comprobar `locked` antes de modificar.

### [✔] 19. `voxel_generate` deja un deshacer fantasma al fallar 📖
- **Dónde:** `src/mcp/tools/generate.rs`
- **Causa:** hay `return Err` después de `push_undo`.
- **Arreglo:** validar todo antes (se resuelve junto con el 15).

### [✔] 20. Importar `.vox` superpone los modelos 📖
- **Dónde:** `legacy_io.rs`, `import_vox`
- **Causa:** ignora los chunks de transformación (`nTRN`, `nGRP`, `nSHP`).
- **Arreglo:** leerlos y asignar `offset` a cada parte.

## Menores

### [✔] 21. `--mcp`, `--stdio` y `--project` no funcionan (`--mcp` ✔, resto 📖)
- **Dónde:** `src/main.rs`
- **Arreglo:** implementarlos o quitarlos del README.

### [✔] 22. El botón "3/4" usa distancia fija 📖
- **Dónde:** `viewport_view.rs`
- **Arreglo:** usar `frame_project_at`.

### [✔] 23. Cambiar la interpolación no se puede deshacer 📖
- **Dónde:** `timeline_panel.rs`, `interp_combo`
- **Arreglo:** añadir `push_undo` y no crear pistas vacías con `track_mut`.

### [ ] 24. Guardar puede corromper el archivo si falla a mitad 📖
- **Dónde:** `repository_fs.rs` y `legacy_io.rs`
- **Arreglo:** escribir a un temporal y renombrar.

### [ ] 25. `generator.rs` no se usa 📖
- **Dónde:** `src/domain/services/generator.rs`
- **Arreglo:** borrarlo junto con sus tests, o unificarlo con `generators.rs`.

## Sin revisar a fondo
Interfaz en ejecución, esquemas MCP, tema, componentes y parte del renderer.