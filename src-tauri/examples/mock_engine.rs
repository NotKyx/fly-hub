//! Abre un servidor OpenRGB simulado con seis componentes, sin tocar hardware.
//! Uso: cargo run --example mock_engine  → imprime la dirección para FLYHUB_ENGINE_ADDR.
use flyhub_lib::openrgb::mock::{demo_controllers, MockServer};

fn main() {
    let server = MockServer::start(demo_controllers()).expect("no se pudo abrir el servidor simulado");
    println!("FLYHUB_ENGINE_ADDR={}", server.addr);
    loop {
        std::thread::sleep(std::time::Duration::from_secs(5));
        let writes = server.writes().len();
        println!("escrituras simuladas recibidas: {writes}");
    }
}
