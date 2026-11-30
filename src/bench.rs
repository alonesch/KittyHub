mod desktop;

fn main() -> Result<(), slint::PlatformError> {
    desktop::run(true)
}
