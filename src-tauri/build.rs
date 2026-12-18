fn main() {
    // 图标由 tauri 在编译期嵌入；不声明依赖时仅改图标不会触发重新编译
    println!("cargo:rerun-if-changed=icons/icon.icns");
    println!("cargo:rerun-if-changed=icons/icon.png");
    tauri_build::build()
}
