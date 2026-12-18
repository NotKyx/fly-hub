fn main() {
    // En la versión final Fly Hub pide permisos de administrador (como 3.13): sin ellos OpenRGB
    // no ve la memoria RAM. En desarrollo no, para no mostrar avisos de Windows en cada prueba.
    let mut attrs = tauri_build::Attributes::new();
    if std::env::var("PROFILE").as_deref() == Ok("release") {
        attrs = attrs.windows_attributes(tauri_build::WindowsAttributes::new().app_manifest(include_str!("windows/flyhub.manifest")));
    }
    tauri_build::try_build(attrs).expect("no se pudo preparar la compilación");
}
