// Builds the bundled standalone Lua 5.4 interpreter into OUT_DIR/lua without linking liblua into luacast.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=lua.c");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let lua = lua_src::Build::new().build(lua_src::Lua54);
    let bin = out.join("lua");
    let cc = std::env::var_os("CC").unwrap_or_else(|| "cc".into());
    let status = Command::new(cc)
        .args(["-O2", "-Wall", "-Wextra"])
        .arg("-I")
        .arg(lua.include_dir())
        .arg("lua.c")
        .arg(lua.lib_dir().join(format!("lib{}.a", lua.libs()[0])))
        .args(["-framework", "CoreFoundation", "-lm", "-o"])
        .arg(&bin)
        .status()
        .expect("cc");
    assert!(status.success(), "failed to compile bundled lua binary");
    println!("cargo:rustc-env=LUACAST_LUA_BIN={}", bin.display());
}
