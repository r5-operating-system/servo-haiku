// SPDX-License-Identifier: MIT
// SPDX-FileCopyrightText: 2026 R5OS Contributors
//
// The C++ view is linked by scripts/build-r5servo.sh into libr5servo.so.
// A Rust cdylib hides those symbols, so the shared library is produced
// by the Haiku g++ from this staticlib plus BServoView.cpp.
//
// r5_servo_engine_version() reports the versions of Servo, SpiderMonkey and
// WebRender this library was built with. They come from Cargo.lock, the
// file the build uses (--locked), so no version is written down twice.

fn main() {
    let dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let lock = std::path::Path::new(&dir).join("Cargo.lock");
    println!("cargo:rerun-if-changed={}", lock.display());
    let text = std::fs::read_to_string(&lock).expect("engine/Cargo.lock");
    for (crate_name, env) in [
        ("servo", "R5_VERSION_SERVO"),
        ("mozjs_sys", "R5_VERSION_SPIDERMONKEY"),
        ("webrender", "R5_VERSION_WEBRENDER"),
    ] {
        let mut lines = text.lines().map(str::trim);
        let wanted = format!("name = \"{crate_name}\"");
        let version = loop {
            match lines.next() {
                Some(line) if line == wanted => {
                    break lines
                        .next()
                        .and_then(|line| line.strip_prefix("version = \""))
                        .and_then(|rest| rest.strip_suffix('"'))
                        .map(str::to_owned);
                },
                Some(_) => continue,
                None => break None,
            }
        };
        let version = version.unwrap_or_else(|| panic!("{crate_name} is not in Cargo.lock"));
        // mozjs_sys 153.8.0-0 is SpiderMonkey 153.8.0, crate revision 0.
        let version = match crate_name {
            "mozjs_sys" => version.split('-').next().unwrap_or(&version).to_owned(),
            _ => version,
        };
        println!("cargo:rustc-env={env}={version}");
    }
}
