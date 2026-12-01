//! `sepal/process`: the programs an app may run, their output taken in
//! order, and children that end with the runtime that started them.
#![cfg(unix)]

use std::path::Path;
use std::time::{Duration, Instant};

use blitz_dom::Document;
use sepal::SvelteDocument;
use sepal::api::{Permissions, Scope};
use sepal::app::AppDir;
use serde_json::{Value, json};

/// The desktop example, allowed to run `programs`.
fn app_with(process: Scope) -> SvelteDocument {
    let dist = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/desktop/dist"
    ));
    let mut app =
        AppDir::from_dir(dist).expect("run `pnpm run build` in the repository root first");
    app.manifest.permissions = Permissions {
        process,
        ..Default::default()
    };
    let mut doc = SvelteDocument::for_app(&app).unwrap();
    doc.layout(640, 520);
    doc
}

fn listed(programs: &[&str]) -> Scope {
    Scope::Some(programs.iter().map(|program| program.to_string()).collect())
}

/// Evaluate an expression in the app and wait for it: the value it
/// resolved to, or `{ error }` if it rejected.
fn run(doc: &mut SvelteDocument, expression: &str) -> Value {
    let script = format!(
        "globalThis.__result = undefined;
         (async () => {{
             try {{ globalThis.__result = JSON.stringify({{ value: await ({expression}) }}); }}
             catch (error) {{ globalThis.__result = JSON.stringify({{ error: error.message }}); }}
         }})();
         'started'"
    );
    doc.js().eval_string(&script).unwrap();
    let started = Instant::now();
    loop {
        doc.settle();
        let result = doc
            .js()
            .eval_string("String(globalThis.__result ?? '<pending>')")
            .unwrap();
        if result != "<pending>" {
            let result: Value = serde_json::from_str(&result).unwrap();
            return match result.get("error") {
                Some(_) => result,
                None => result["value"].clone(),
            };
        }
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "{expression} never finished"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// Whether a process is there (a zombie counts: it is not reaped yet).
fn alive(pid: &Value) -> bool {
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap()
        .success()
}

fn gone(pid: &Value) {
    let started = Instant::now();
    while alive(pid) {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "the process {pid} is still running"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn listed_programs_run_as_given_and_no_others() {
    let mut doc = app_with(listed(&["sh", "cat", "/bin/echo", "sepal-no-such-program"]));
    // The arguments are the program's as they are: no shell reads them.
    assert_eq!(
        run(
            &mut doc,
            "__api.process.run('/bin/echo', ['a  b', '$HOME', '*'])"
        ),
        json!({ "code": 0, "signal": null, "stdout": "a  b $HOME *\n", "stderr": "" })
    );
    assert_eq!(
        run(
            &mut doc,
            "__api.process.run('sh', ['-c', 'echo out; echo err >&2; exit 3'])"
        ),
        json!({ "code": 3, "signal": null, "stdout": "out\n", "stderr": "err\n" })
    );
    assert_eq!(
        run(
            &mut doc,
            "__api.process.run('sh', ['-c', 'pwd; echo $SEPAL_TEST'], { cwd: '/', env: { SEPAL_TEST: 'given' } })"
        )["stdout"],
        "/\ngiven\n"
    );

    // Only what is listed, as it is listed.
    for call in [
        "__api.process.run('echo')",
        "__api.process.run('/bin/sh')",
        "__api.process.spawn('ls')",
        "__api.process.which('ls')",
    ] {
        let refused = run(&mut doc, call);
        assert!(
            refused["error"].as_str().is_some_and(
                |error| error.contains("is not allowed: add it to `permissions.process`")
            ),
            "{call}: {refused}"
        );
    }

    // A name is found where the app would run it from, or not at all.
    let sh = run(&mut doc, "__api.process.which('sh')");
    assert!(
        sh.as_str().is_some_and(|path| path.ends_with("/sh")),
        "{sh}"
    );
    assert_eq!(
        run(&mut doc, "__api.process.which('/bin/echo')"),
        "/bin/echo"
    );
    assert_eq!(
        run(&mut doc, "__api.process.which('sepal-no-such-program')"),
        Value::Null
    );
    let missing = run(&mut doc, "__api.process.run('sepal-no-such-program')");
    let missing = missing["error"].as_str().unwrap();
    assert!(
        missing.starts_with(
            "`sepal-no-such-program` is in permissions.process but was not found. Looked in: "
        ) && missing.contains(" (this app's PATH), ")
            && missing.contains("~/.volta/bin, ")
            && missing.ends_with("or list its absolute path"),
        "{missing}"
    );
    // The child looks where the host looked.
    let path = run(&mut doc, "__api.process.run('sh', ['-c', 'echo $PATH'])");
    let home = std::env::var("HOME").unwrap();
    assert!(
        path["stdout"]
            .as_str()
            .unwrap()
            .contains(&format!(":{home}/.volta/bin:")),
        "{path}"
    );

    // Its input, and text that a read may cut anywhere.
    let echoed = run(
        &mut doc,
        "(async () => {
            const child = await __api.process.spawn('cat');
            let out = '';
            child.onOutput((output) => (out += output.stdout));
            await child.write('héllo ');
            await child.write('€');
            await child.close();
            const exit = await child.exit;
            return { out, exit };
        })()",
    );
    assert_eq!(
        echoed,
        json!({ "out": "héllo €", "exit": { "code": 0, "signal": null } })
    );

    let killed = run(
        &mut doc,
        "(async () => {
            const child = await __api.process.spawn('sh', ['-c', 'sleep 300']);
            await child.kill();
            return await child.exit;
        })()",
    );
    assert_eq!(killed, json!({ "code": null, "signal": "SIGTERM" }));

    // `true` is any program.
    let mut doc = app_with(Scope::All);
    assert_eq!(
        run(&mut doc, "__api.process.run('echo', ['any'])")["stdout"],
        "any\n"
    );
}

/// 10.9 MB through a buffer of 256 KB: the child waits while it is full,
/// and nothing is lost or out of order.
#[test]
fn ten_megabytes_arrive_whole_and_in_order() {
    let mut doc = app_with(listed(&["seq"]));
    let seen = run(
        &mut doc,
        "(async () => {
            const child = await __api.process.spawn('seq', ['-f', '%.0f', '1', '1500000']);
            const parts = [];
            let most = 0;
            child.onOutput((output) => {
                parts.push(output.stdout);
                most = Math.max(most, output.stdout.length);
            });
            const exit = await child.exit;
            const text = parts.join('');
            let at = 0;
            for (let n = 1; n <= 1500000; n++) {
                const line = n + '\\n';
                if (!text.startsWith(line, at)) return { broken: n, at };
                at += line.length;
            }
            return { exit, length: text.length, whole: at === text.length, most, reads: parts.length };
        })()",
    );
    assert_eq!(seen["exit"], json!({ "code": 0, "signal": null }), "{seen}");
    assert_eq!(seen["length"], 10_888_896, "{seen}");
    assert_eq!(seen["whole"], true, "{seen}");
    // A read takes what waited: the buffer, and the chunk that filled it.
    let bound = (sepal::api::process::BUFFER + 64 * 1024) as u64;
    assert!(seen["most"].as_u64().unwrap() <= bound, "{seen}");
}

/// A listener given to `spawn()` is there before the first read: nothing
/// a quick program writes is missed, however late the caller gets on.
#[test]
fn output_given_to_spawn_misses_nothing() {
    let mut doc = app_with(listed(&["/bin/echo"]));
    let heard = run(
        &mut doc,
        "(async () => {
            let heard = '';
            const child = await __api.process.spawn('/bin/echo', ['at once'], {
                onOutput: (output) => (heard += output.stdout)
            });
            await child.exit;
            // Added after the end: there is nothing left for it.
            let late = '';
            child.onOutput((output) => (late += output.stdout));
            return { heard, late };
        })()",
    );
    assert_eq!(heard, json!({ "heard": "at once\n", "late": "" }));
}

/// `run()` keeps 1 MB and ends a program that writes more.
#[test]
fn run_stops_at_a_megabyte() {
    let mut doc = app_with(listed(&["seq"]));
    let over = run(&mut doc, "__api.process.run('seq', ['1', '100000000'])");
    assert_eq!(
        over["error"],
        "seq wrote more than 1 MB: use spawn() and take its output as it comes"
    );
}

/// A reload or the window closing ends the runtime, and with it the child
/// and what the child started: its whole process group.
#[test]
fn a_childs_own_children_go_with_its_runtime() {
    let mut doc = app_with(listed(&["sh"]));
    let pids = run(
        &mut doc,
        "(async () => {
            const child = await __api.process.spawn('sh', ['-c', 'sleep 300 & echo $!; wait']);
            const grandchild = await new Promise((said) => child.onOutput((output) => said(Number(output.stdout))));
            return [child.pid, grandchild];
        })()",
    );
    assert!(pids[0].as_u64().is_some_and(|pid| pid > 1), "{pids}");
    assert!(pids[1].as_u64().is_some_and(|pid| pid > 1), "{pids}");
    assert!(alive(&pids[0]) && alive(&pids[1]), "{pids}");
    drop(doc);
    gone(&pids[0]);
    gone(&pids[1]);
}

/// A write the child never reads waits on a thread, and must not keep
/// the runtime's end from reaching the child.
#[test]
fn a_child_that_never_reads_its_input_goes_too() {
    let mut doc = app_with(listed(&["sleep"]));
    let pid = run(
        &mut doc,
        "(async () => {
            const child = await __api.process.spawn('sleep', ['300']);
            child.write('x'.repeat(1 << 20)).catch(() => {});
            return child.pid;
        })()",
    );
    doc.wait(0.1);
    std::thread::sleep(Duration::from_millis(100));
    assert!(alive(&pid));
    drop(doc);
    gone(&pid);
}

/// `kill()` reaches the group too.
#[test]
fn kill_ends_what_the_child_started() {
    let mut doc = app_with(listed(&["sh"]));
    let seen = run(
        &mut doc,
        "(async () => {
            const child = await __api.process.spawn('sh', ['-c', 'sleep 300 & echo $!; wait']);
            const grandchild = await new Promise((said) => child.onOutput((output) => said(Number(output.stdout))));
            await child.kill('SIGKILL');
            return { grandchild, exit: await child.exit };
        })()",
    );
    assert_eq!(seen["exit"], json!({ "code": null, "signal": "SIGKILL" }));
    gone(&seen["grandchild"]);
}

/// A child that says nothing costs nothing: its pipes' threads wait in
/// `read`, and no turn has work (invariant 7).
#[test]
fn idle_turns_do_no_work_with_a_child_alive() {
    let mut doc = app_with(listed(&["cat"]));
    run(
        &mut doc,
        "(async () => {
            globalThis.child = await __api.process.spawn('cat');
            globalThis.heard = [];
            child.onOutput((output) => heard.push(output.stdout));
        })()",
    );
    doc.wait(1.0);
    for _ in 0..3 {
        assert!(!doc.poll(None), "poll reports no change while idle");
        assert_eq!(doc.last_turn().ops, 0);
        assert!(!doc.last_turn().frame, "and asks for no frame");
    }
    assert!(!doc.base().has_changes());
    // And it is still there to talk to.
    let heard = run(
        &mut doc,
        "(async () => {
            await child.write('still here');
            await child.close();
            await child.exit;
            return heard;
        })()",
    );
    assert_eq!(heard, json!(["still here"]));
}
