//! Servidor MCP (Model Context Protocol) de VoxelStudio.
//!
//! Permite que cualquier asistente con soporte MCP genere, inspeccione y
//! exporte modelos voxel usando exactamente el mismo dominio que la GUI.

pub mod protocol;
pub mod server;
pub mod session;
pub mod tools;
