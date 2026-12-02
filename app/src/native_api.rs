// The Lua side of the macOS calls in `mac.rs`: `onesearch.paste` and `onesearch.mac`.

use std::sync::OnceLock;

use mlua::{Lua, Table};
use smol::channel::Sender;

use crate::Event;
use crate::mac;

/// Set once the engine starts, so `paste` can ask the UI to hide the launcher.
pub static EVENTS: OnceLock<Sender<Event>> = OnceLock::new();

pub fn install(lua: &Lua, api: &Table) -> mlua::Result<()> {
    api.set(
        "paste",
        lua.create_function(|_, text: String| {
            if let Some(events) = EVENTS.get() {
                _ = events.send_blocking(Event::Hide);
            }
            mac::copy(mac::Clip::Text(&text));
            mac::paste();
            Ok(())
        })?,
    )?;
    let mac_table = lua.create_table()?;
    mac_table.set("trusted", lua.create_function(|_, ()| Ok(mac::trusted()))?)?;
    api.set("mac", mac_table)
}
