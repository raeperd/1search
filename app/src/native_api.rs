// The Lua side of the macOS calls in `mac.rs`: `onesearch.paste` and `onesearch.mac`.

use mlua::{Lua, Table};

use crate::Event;
use crate::mac;

pub fn install(lua: &Lua, api: &Table) -> mlua::Result<()> {
    api.set(
        "paste",
        lua.create_function(|_, text: String| {
            crate::emit(Event::Hide);
            mac::copy(mac::Clip::Text(&text));
            mac::paste();
            Ok(())
        })?,
    )?;
    let mac_table = lua.create_table()?;
    mac_table.set("trusted", lua.create_function(|_, ()| Ok(mac::trusted()))?)?;
    api.set("mac", mac_table)
}
