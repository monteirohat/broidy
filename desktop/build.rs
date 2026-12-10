//! On the Mac, what the app says of itself goes into the program
//! itself: run as it's built, with no bundle round it, the system
//! still calls it Broidy in the menu bar, not by its file's name.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=macos/Info.plist");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        let folder = std::env::var("CARGO_MANIFEST_DIR").expect("cargo says where the package is");
        println!("cargo:rustc-link-arg-bin=broidy=-Wl,-sectcreate,__TEXT,__info_plist,{folder}/macos/Info.plist");
    }
}
