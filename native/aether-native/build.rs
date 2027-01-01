fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../src-tauri/icons/icon.ico");
        res.compile().expect("failed to embed Aether icon into aether-native.exe");
    }
}
