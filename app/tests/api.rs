mod support;
use support::*;

#[test]
fn enter_calls_run_which_can_exec() {
    let mut launcher = Launcher::start();
    let marker = launcher.home.join("ran");
    launcher.install(
        "runner.lua",
        &format!(
            r#"return {{ keyword = "touch", search = function(q)
                return {{ {{ title = "touch " .. q, url = "https://example.com",
                    run = function() onesearch.exec("/usr/bin/touch", {{ "{}" }}) end }} }}
            end }}"#,
            marker.display()
        ),
    );
    launcher.send("toggle");
    launcher.type_text("touch it");
    launcher.listed("touch it");
    launcher.send("enter");
    launcher.wait_for("the launcher to hide", |s| !s.visible);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !marker.exists() {
        assert!(std::time::Instant::now() < deadline, "run did not write {}", marker.display());
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[test]
fn exec_returns_stdout_and_status() {
    let mut launcher = Launcher::start();
    launcher.install(
        "exec.lua",
        r#"return { search = function(q)
            local out, status = onesearch.exec("/bin/echo", { q })
            local _, failed, err = onesearch.exec("/bin/sh", { "-c", "echo oops >&2; exit 3" })
            return { { title = out:gsub("\n", "") .. " " .. status .. " " .. failed .. " " .. err:gsub("\n", "") } }
        end }"#,
    );
    launcher.type_text("hello");
    launcher.listed("hello 0 3 oops");
}

#[test]
fn bundled_extension_loads_and_a_user_one_replaces_it() {
    let mut launcher = Launcher::start_with_bundled(&[("greet.lua", &echo("bundled"))]);
    launcher.type_text("hi");
    launcher.listed("bundled hi");
    launcher.install("greet.lua", &echo("user"));
    launcher.type_text("hey");
    let snapshot = launcher.results("hey");
    assert_eq!(snapshot.titles(), vec!["user hey"]);
}

#[test]
fn fs_reads_files_and_lists_folders() {
    let mut launcher = Launcher::start();
    std::fs::create_dir_all(launcher.home.join("files")).unwrap();
    std::fs::write(launcher.home.join("files/a.txt"), "alpha").unwrap();
    std::fs::write(launcher.home.join("files/b.txt"), "").unwrap();
    launcher.install(
        "files.lua",
        r#"return { search = function(q)
            local dir = onesearch.dir .. "/files"
            local missing = onesearch.fs.read(dir .. "/none") == nil and #onesearch.fs.list(dir .. "/none") == 0
            local text = onesearch.fs.read(dir .. "/a.txt")
            return { { title = text .. " " .. table.concat(onesearch.fs.list(dir), ",") .. " " .. tostring(missing) } }
        end }"#,
    );
    launcher.type_text("x");
    launcher.listed("alpha a.txt,b.txt true");
}

#[test]
fn fs_lists_the_entry_modified_last_first_when_asked() {
    let mut launcher = Launcher::start();
    let files = launcher.home.join("files");
    std::fs::create_dir_all(&files).unwrap();
    for (name, hours_ago) in [("a.txt", 1), ("b.txt", 2), ("c.txt", 0)] {
        std::fs::write(files.join(name), "").unwrap();
        std::fs::File::options()
            .write(true)
            .open(files.join(name))
            .unwrap()
            .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(hours_ago * 3600))
            .unwrap();
    }
    launcher.install(
        "newest.lua",
        r#"return { search = function(q)
            local dir = onesearch.dir .. "/files"
            return { { title = table.concat(onesearch.fs.list(dir, "newest"), ",")
                .. " " .. #onesearch.fs.list(dir .. "/none", "newest")
                .. " " .. tostring(pcall(onesearch.fs.list, dir, "oldest")) } }
        end }"#,
    );
    launcher.type_text("x");
    launcher.listed("c.txt,a.txt,b.txt 0 false");
}

#[test]
fn json_encodes_tables_with_sorted_keys() {
    let mut launcher = Launcher::start();
    launcher.install(
        "encode.lua",
        r#"return { search = function(q)
            local value = onesearch.json.decode([[{"zeta": [1, 2.5, "a \"b\"\n"], "alpha": {"on": true, "none": null}}]])
            value.empty = {}
            value.added = { { name = q } }
            onesearch.fs.write(onesearch.dir .. "/encoded.json", onesearch.json.encode(value) .. "\n")
            return { { title = "encoded " .. tostring(pcall(onesearch.json.encode, { print }))
                .. " " .. tostring(pcall(onesearch.json.encode, { [10] = "ten" })) } }
        end }"#,
    );
    launcher.type_text("x");
    launcher.listed("encoded false false");
    assert_eq!(
        std::fs::read_to_string(launcher.home.join("encoded.json")).unwrap(),
        r#"{
  "added": [
    {
      "name": "x"
    }
  ],
  "alpha": {
    "none": null,
    "on": true
  },
  "empty": [],
  "zeta": [
    1,
    2.5,
    "a \"b\"\n"
  ]
}
"#
    );
}

#[test]
fn store_keeps_values_in_the_extension_json_file() {
    let mut launcher = Launcher::start();
    launcher.install(
        "counter.lua",
        r#"return { search = function(q)
            local count = (onesearch.store.get("count") or 0) + 1
            onesearch.store.set("count", count)
            return { { title = "count " .. count } }
        end }"#,
    );
    launcher.type_text("a");
    launcher.listed("count 1");
    launcher.type_text("ab");
    launcher.listed("count 2");
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(launcher.data().join("counter.json")).unwrap()).unwrap();
    assert_eq!(saved["count"], 2);
}

#[test]
fn clipboard_reads_and_writes() {
    let mut launcher = Launcher::start();
    set_clipboard("before");
    launcher.install(
        "clip.lua",
        r#"return { search = function(q)
            local before = onesearch.clipboard.read()
            onesearch.clipboard.write("after " .. q)
            return { { title = before } }
        end }"#,
    );
    launcher.type_text("x");
    launcher.listed("before");
    assert_eq!(clipboard(), "after x");
}

#[test]
fn confirm_answers_from_the_environment() {
    for (answer, expected) in [("yes", "true"), ("no", "false")] {
        let mut launcher = Launcher::start_with(&[], |command| _ = command.env("NATIVECAST_CONFIRM", answer));
        launcher.install(
            "ask.lua",
            r#"return { search = function(q) return { { title = tostring(onesearch.confirm("Sure?")) } } end }"#,
        );
        launcher.type_text("x");
        launcher.listed(expected);
    }
}

#[test]
fn fs_writes_and_appends() {
    let mut launcher = Launcher::start();
    launcher.install(
        "notes.lua",
        r#"return { search = function(q)
            local path = onesearch.dir .. "/notes/today.txt"
            onesearch.fs.write(path, "first ")
            onesearch.fs.append(path, q)
            return { { title = onesearch.fs.read(path) } }
        end }"#,
    );
    launcher.type_text("second");
    launcher.listed("first second");
    assert_eq!(std::fs::read_to_string(launcher.home.join("notes/today.txt")).unwrap(), "first second");
}

#[test]
fn fallback_rows_come_after_every_other_row() {
    let mut launcher = Launcher::start();
    launcher.install(
        "aa.lua",
        r#"return { fallback = true, search = function(q) return { { title = "search the web for " .. q } } end }"#,
    );
    launcher.install(
        "zz.lua",
        r#"return { search = function(q) onesearch.sleep(300) return { { title = "slow " .. q } } end }"#,
    );
    launcher.type_text("x");
    assert_eq!(launcher.results("x").titles(), vec!["slow x", "search the web for x"]);
}

#[test]
fn action_performs_the_selected_rows_nth_action() {
    let mut launcher = Launcher::start();
    let marker = launcher.home.join("shown");
    launcher.install(
        "file.lua",
        &format!(
            r#"return {{ keyword = "file", search = function(q)
                return {{ {{ title = "file " .. q, actions = {{
                    {{ title = "Show in Finder", run = function() onesearch.exec("/usr/bin/touch", {{ "{}" }}) end }},
                    {{ title = "Copy Path", copy = "/tmp/" .. q }},
                }} }} }}
            end }}"#,
            marker.display()
        ),
    );
    launcher.send("toggle");
    launcher.type_text("file a");
    let snapshot = launcher.listed("file a");
    assert_eq!(snapshot.rows[0].actions, vec!["Show in Finder", "Copy Path"]);
    launcher.send("action 2");
    launcher.wait_for("the launcher to hide", |s| !s.visible);
    assert_eq!(clipboard(), "/tmp/a");

    launcher.send("toggle");
    launcher.type_text("file b");
    launcher.listed("file b");
    launcher.send("action 1");
    launcher.wait_for("the launcher to hide", |s| !s.visible);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !marker.exists() {
        assert!(std::time::Instant::now() < deadline, "the action did not run");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[test]
fn search_is_told_whether_its_keyword_was_typed() {
    let mut launcher = Launcher::start();
    launcher.install(
        "probe.lua",
        r#"return { keyword = "probe", search = function(q, ctx)
            return { { title = "[" .. q .. "] " .. tostring(ctx.keyword) } }
        end }"#,
    );
    launcher.install("alias.lua", r#"return { query = function(q) if q == "pb" then return "probe aliased" end end }"#);
    launcher.type_text("probe it");
    assert_eq!(launcher.results("probe it").titles(), ["[it] true"]);
    launcher.type_text("probe");
    assert_eq!(launcher.results("probe").titles(), ["[] true"]);
    // A plain search runs keyword extensions too, with everything typed.
    launcher.type_text("probes it");
    assert_eq!(launcher.results("probes it").titles(), ["[probes it] false"]);
    // The keyword is looked for in the query the hooks rewrote.
    launcher.type_text("pb");
    assert_eq!(launcher.results("pb").titles(), ["[aliased] true"]);
    // The text arrives without the spaces around it, with the keyword or without.
    launcher.type_text("probe   it  ");
    assert_eq!(launcher.results("probe   it  ").titles(), ["[it] true"]);
    launcher.type_text("  probes it ");
    assert_eq!(launcher.results("  probes it ").titles(), ["[probes it] false"]);
}

#[test]
fn placeholders_fill_typed_arguments_and_leave_an_unknown_token() {
    let mut launcher = Launcher::start();
    launcher.install(
        "fill.lua",
        r#"return { search = function(q)
            local link = '{argument name="Owner"}/{argument name="Repo" | raw}/{argument name="Page"}'
                .. '/{argument default="x y"}/{date format="yyyy"}/{nope}'
            local text, missing = onesearch.placeholders.fill(link, { arguments = q, encode = true })
            local names = table.concat(onesearch.placeholders.arguments(link), ",")
            return { { title = text, subtitle = names .. " " .. table.concat(missing, ",") } }
        end }"#,
    );
    launcher.type_text("a/b c/d");
    let year = String::from_utf8(std::process::Command::new("date").arg("+%Y").output().unwrap().stdout).unwrap();
    let snapshot = launcher.listed(&format!("a%2Fb/c/d//x%20y/{}/{{nope}}", year.trim()));
    assert_eq!(snapshot.rows[0].subtitle, "Owner,Repo,Page, Page");
}

#[test]
fn config_is_the_config_file_as_it_is_now() {
    let mut launcher = Launcher::start_with_config(r#"{ "greeting": "hello" }"#);
    launcher.install(
        "greet.lua",
        r#"return { search = function(q)
            local wrote = pcall(function() onesearch.config.greeting = "mine" end)
            return { { title = q .. " " .. (onesearch.config.greeting or "default") .. (wrote and " written" or "") } }
        end }"#,
    );
    launcher.type_text("a");
    launcher.listed("a hello");
    launcher.write_config(r#"{ "greeting": "hi" }"#);
    launcher.type_text("b");
    launcher.listed("b hi");
    // The settings window's path: the app writes the file itself.
    launcher.send("set greeting hey");
    launcher.type_text("c");
    launcher.listed("c hey");
    // A file that does not parse reads as an empty one: the extension's own default, not an error.
    launcher.write_config("{ not json");
    launcher.type_text("d");
    launcher.listed("d default");
}

#[test]
fn config_is_read_from_the_data_folder_when_no_file_is_named() {
    let mut launcher = Launcher::start_with(&[], |command| _ = command.env_remove("NATIVECAST_CONFIG_FILE"));
    launcher.install(
        "greet.lua",
        r#"return { search = function(q) return { { title = q .. " " .. tostring(onesearch.config.greeting) } } end }"#,
    );
    launcher.write_config(r#"{ "greeting": "hello" }"#);
    launcher.type_text("a");
    launcher.listed("a hello");
}
