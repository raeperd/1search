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
