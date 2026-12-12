//! Sunbird asks again whenever this library's hash changes, so the same code has to give the same
//! file. Windows linkers write the time into it unless told not to.

use std::env;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let plain = match env::var("CARGO_CFG_TARGET_ENV").as_deref() {
        Ok("msvc") => "/Brepro",
        _ => "-Wl,--no-insert-timestamp",
    };
    println!("cargo::rustc-cdylib-link-arg={plain}");
}
