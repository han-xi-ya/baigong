fn main() {
    // 相对路径按 CARGO_MANIFEST_DIR 解析(slint 编译器走 include 路径)
    std::env::set_current_dir(env!("CARGO_MANIFEST_DIR")).expect("chdir ui_lib");
    slint_build::compile("slint/main.slint").expect("slint build failed");
}
