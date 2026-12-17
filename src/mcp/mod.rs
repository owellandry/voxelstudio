pub mod protocol;
pub mod tools;

use crate::application::studio_service::StudioService;
use crate::routes;
use std::path::Path;

pub fn run(initial_project: Option<&Path>) -> Result<(), String> {
    let boot = routes::bootstrap_kernel();
    let mut service = StudioService::new(boot.public_routes, boot.repository);

    if let Some(path) = initial_project {
        service
            .open_project(path)
            .map_err(|err| format!("Failed to open {}: {err}", path.display()))?;
    }

    let mut server = protocol::McpServer::new(service);
    protocol::McpServer::run_stdio(&mut server)
}
