#[cfg(target_arch = "wasm32")]
mod browser;

#[cfg(target_arch = "wasm32")]
mod dashboard;

#[cfg(target_arch = "wasm32")]
fn main() {
    browser::run();
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    println!(
        "touchpad runs in a browser. Configure WebTransport in config/world.toml, then run `trunk serve` in touchpad/. See world/README.md."
    );
}
