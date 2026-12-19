//! Abre un servidor OpenRGB simulado con componentes inventados, sin tocar hardware.
//! Uso: cargo run --example mock_engine  → imprime la dirección para FLYHUB_ENGINE_ADDR.
use flyhub_lib::openrgb::mock::{argb_hub, demo_controllers, MockServer};

fn main() {
    let mut list = demo_controllers();
    list.push(argb_hub());
    let server = MockServer::start(list).expect("no se pudo abrir el servidor simulado");
    println!("FLYHUB_ENGINE_ADDR={}", server.addr);
    // Escribe «quitar N» para simular que se desconecta el componente N (desde 0).
    let server = std::sync::Arc::new(server);
    let unplug = server.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            if let Some(n) = line.strip_prefix("quitar ").and_then(|n| n.trim().parse::<usize>().ok()) {
                unplug.change_list(|l| if n < l.len() { drop(l.remove(n)) });
            }
        }
    });
    loop {
        std::thread::sleep(std::time::Duration::from_secs(5));
        let writes = server.writes().len();
        println!("escrituras simuladas recibidas: {writes}");
    }
}
