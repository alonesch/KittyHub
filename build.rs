fn main() {
    #[cfg(feature = "desktop")]
    slint_build::compile("ui/main.slint").expect("Falha ao compilar a interface");
}
