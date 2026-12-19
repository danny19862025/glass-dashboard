// Gives the Windows exe its icon and the name shown in Task Manager and file properties.
fn main() {
    println!("cargo:rerun-if-changed=assets/glass.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/glass.ico");
    res.set("FileDescription", "Glass");
    res.set("ProductName", "Glass");
    if let Err(e) = res.compile() {
        panic!("could not embed the app icon: {e}");
    }
}
