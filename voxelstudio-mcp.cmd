@echo off
REM Lanzador del servidor MCP de VoxelStudio para clientes de IA.
REM Fuerza el directorio del proyecto para que `cargo run -- mcp` funcione
REM aunque el cliente MCP inicie el proceso desde otra carpeta.
cd /d "%~dp0"
cargo run --quiet -- mcp
