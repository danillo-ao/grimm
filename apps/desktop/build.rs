/// The icon Explorer and the taskbar show for the executable.
fn main() {
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("bundle/icon.ico")
        .compile()
        .expect("the executable icon could not be embedded");
}
