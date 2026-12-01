fn main() {
    println!("cargo:rustc-env=G13_VERSION=0.2.1");
    slint_build::compile_with_config("ui/main.slint", slint_build::CompilerConfiguration::new().with_style("fluent".into())).expect("Slint UI compilation");
}
