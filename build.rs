fn main() {
    println!("cargo:rerun-if-changed=assets\\nextstep.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets\\nextstep.ico")
            .set("ProductName", "NextStep Desktop")
            .set("FileDescription", "NextStep Desktop - Windows web launcher")
            .compile()
            .expect("Failed to embed the NextStep Windows icon and version information");
    }
}
