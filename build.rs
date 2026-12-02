//! Gives each Windows program its icon: the editor its own, and the command-line tool the
//! Nahobeeho. Does nothing on other systems.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon/icon.ico");
    println!("cargo:rerun-if-changed=assets/icon/cli.ico");
    #[cfg(windows)]
    {
        // Only when the program being built is for Windows too.
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            for (program, icon) in [
                ("aogami-save-editor", "assets/icon/icon.ico"),
                ("aogami-cli", "assets/icon/cli.ico"),
            ] {
                let mut resource = winresource::WindowsResource::new();
                resource.set_icon(icon);
                resource
                    .compile_for(program)
                    .unwrap_or_else(|e| panic!("{program}'s icon could not be put in it: {e}"));
            }
        }
    }
}
