fn main() {
    slint_build::compile("ui/main.slint").expect("failed to compile KING CLIENT Slint UI");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/logo.ico")
            .set("ProductName", "King Client");
        res.compile().expect("failed to embed icon");
    }
}
