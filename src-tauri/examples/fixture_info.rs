//! Muestra modos y zonas de los datos de prueba reales (sin tocar hardware).
use flyhub_lib::openrgb::parser::parse_controller;
fn main() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/controllers");
    let v: u32 = std::fs::read_to_string(dir.join("version.txt")).unwrap().trim().parse().unwrap();
    for i in 0..6 {
        let c = parse_controller(&std::fs::read(dir.join(format!("controller_{i}.bin"))).unwrap(), v).unwrap();
        println!("#{i} {} | leds {}", c.name, c.colors.len());
        for m in &c.modes { println!("   modo {} flags {:#x} cm {}", m.name, m.flags, m.color_mode); }
        for z in &c.zones { println!("   zona {} inicio {} leds {}", z.name, z.start, z.leds); }
    }
}
