// The Lua side of the macOS calls in `mac.rs`: `onesearch.window`, `onesearch.paste`,
// `onesearch.dictionary`, `onesearch.menu` and `onesearch.mac`.

use std::sync::OnceLock;

use mlua::{Lua, Table, UserData, UserDataRef};
use smol::channel::Sender;

use crate::Event;

use crate::mac::{self, Frame, MenuElement};

impl UserData for MenuElement {}

/// Set once the engine starts, so `paste` can ask the UI to hide the launcher.
pub static EVENTS: OnceLock<Sender<Event>> = OnceLock::new();

pub fn install(lua: &Lua, api: &Table) -> mlua::Result<()> {
    let window = lua.create_table()?;
    window.set(
        "frontmost",
        lua.create_function(|lua, ()| {
            let Some(window) = mac::frontmost() else { return Ok(None) };
            let table = frame_table(lua, &window.frame)?;
            table.set("app", window.app)?;
            table.set("title", window.title)?;
            Ok(Some(table))
        })?,
    )?;
    window.set(
        "set_frame",
        lua.create_function(|_, (x, y, w, h): (f64, f64, f64, f64)| Ok(mac::set_frame(Frame { x, y, w, h })))?,
    )?;
    window.set("screen", lua.create_function(|lua, ()| mac::screen().map(|f| frame_table(lua, &f)).transpose())?)?;
    window.set(
        "screens",
        lua.create_function(|lua, ()| {
            mac::screens().iter().map(|f| frame_table(lua, f)).collect::<mlua::Result<Vec<_>>>()
        })?,
    )?;
    window.set(
        "list",
        lua.create_function(|lua, ()| {
            mac::list()
                .into_iter()
                .map(|window| {
                    let table = lua.create_table()?;
                    table.set("id", window.id)?;
                    table.set("app", window.app)?;
                    table.set("title", window.title)?;
                    table.set("pid", window.pid)?;
                    Ok(table)
                })
                .collect::<mlua::Result<Vec<_>>>()
        })?,
    )?;
    window.set("focus", lua.create_function(|_, id: u32| Ok(mac::focus(id)))?)?;
    api.set("window", window)?;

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
    let menu = lua.create_table()?;
    menu.set(
        "items",
        lua.create_function(|lua, ()| {
            mac::menu_items()
                .into_iter()
                .map(|item| {
                    let table = lua.create_table()?;
                    table.set("path", item.path)?;
                    table.set("shortcut", item.shortcut)?;
                    table.set("id", lua.create_userdata(item.element)?)?;
                    Ok(table)
                })
                .collect::<mlua::Result<Vec<_>>>()
        })?,
    )?;
    menu.set("press", lua.create_function(|_, item: UserDataRef<MenuElement>| Ok(mac::press_menu(&item)))?)?;
    api.set("menu", menu)?;

    let dictionary = lua.create_table()?;
    dictionary.set("define", lua.create_function(|_, word: String| Ok(mac::define(&word)))?)?;
    api.set("dictionary", dictionary)?;

    let mac_table = lua.create_table()?;
    mac_table.set("trusted", lua.create_function(|_, ()| Ok(mac::trusted()))?)?;
    api.set("mac", mac_table)
}

fn frame_table(lua: &Lua, frame: &Frame) -> mlua::Result<Table> {
    let table = lua.create_table()?;
    table.set("x", frame.x)?;
    table.set("y", frame.y)?;
    table.set("w", frame.w)?;
    table.set("h", frame.h)?;
    Ok(table)
}
