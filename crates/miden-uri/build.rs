include!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../rsrc/build_rsrc.rs"));

fn main() {
    let dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let root = std::path::Path::new(&dir).ancestors().nth(2).unwrap();
    build_windows_resources(root, "Miden - Roblox browser link handler (Miden client)", false, "MidenLaunch.exe");
}
