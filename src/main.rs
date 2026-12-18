// Sin `windows_subsystem = "windows"`: el mismo ejecutable debe poder abrir
// la interfaz gráfica y, con `voxelstudio mcp`, hablar por stdin/stdout con
// cualquier cliente MCP desde la consola.

use eframe::egui;
use voxelstudio::routes;
use voxelstudio::ui::app::VoxelStudioApp;

fn main() -> eframe::Result<()> {
    // `cargo run -- mcp` (o `voxelstudio.exe mcp`) convierte el proceso en un
    // servidor MCP stdio: no se abre ninguna ventana, solo JSON-RPC por consola.
    // También acepta `--mcp`, `--stdio` y `--project <ruta>`.
    let launch = voxelstudio::mcp::server::parse_launch_args(std::env::args().skip(1));
    if launch.mcp {
        voxelstudio::mcp::server::run_stdio(launch.project.as_deref());
        return Ok(());
    }

    let boot = routes::bootstrap_kernel();
    let initial_project = launch.project;

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(boot.window_title.clone())
            .with_inner_size(boot.initial_size)
            .with_min_inner_size(boot.min_size),
        depth_buffer: boot.depth_bits,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "VoxelStudio",
        options,
        Box::new(move |cc| {
            Ok(Box::new(VoxelStudioApp::new(cc, boot, initial_project)))
        }),
    )
}
