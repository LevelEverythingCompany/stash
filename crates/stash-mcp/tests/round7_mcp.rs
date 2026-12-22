//! Round 7 through the real stash-mcp: secrets are hidden in every reply (rule P), "has secrets"
//! notes are left out (rule Q), private quotes carry a notice (rule R), AI-proposed skills wait
//! for the user (rule T), and errands say what they ran.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{json, Value};

struct Server {
    child: Child,
    stdin: ChildStdin,
    reader: BufReader<ChildStdout>,
    next_id: u64,
}

impl Server {
    fn start(data: &Path) -> Server {
        let mut child = Command::new(env!("CARGO_BIN_EXE_stash-mcp"))
            .env("STASH_DATA_DIR", data)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn stash-mcp");
        let stdin = child.stdin.take().unwrap();
        let reader = BufReader::new(child.stdout.take().unwrap());
        let mut s = Server { child, stdin, reader, next_id: 0 };
        let hello = s.rpc(
            "initialize",
            json!({ "protocolVersion": "2024-11-05", "clientInfo": { "name": "Helper-R7", "version": "1" } }),
        );
        let instructions = hello["result"]["instructions"].as_str().unwrap_or("");
        assert!(instructions.contains("[hidden secret]"), "privacy rule is in the server instructions");
        s
    }

    fn rpc(&mut self, method: &str, params: Value) -> Value {
        self.next_id += 1;
        let msg = json!({ "jsonrpc": "2.0", "id": self.next_id, "method": method, "params": params });
        writeln!(self.stdin, "{msg}").unwrap();
        self.stdin.flush().unwrap();
        let mut line = String::new();
        self.reader.read_line(&mut line).unwrap();
        serde_json::from_str(line.trim()).unwrap()
    }

    /// Returns the reply text, whether it is an error, and the whole raw reply as text.
    fn tool(&mut self, name: &str, args: Value) -> (String, bool, String) {
        let r = self.rpc("tools/call", json!({ "name": name, "arguments": args }))["result"].clone();
        (
            r["content"][0]["text"].as_str().unwrap_or("").to_string(),
            r["isError"].as_bool().unwrap_or(false),
            r.to_string(),
        )
    }

    fn stop(mut self) {
        drop(self.stdin);
        let _ = self.child.wait();
    }
}

fn temp_data(tag: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().parent().unwrap();
    let dir = root.join(".tmp").join(format!("stash-r7-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_note(data: &Path, rel: &str, text: &str) {
    let path = data.join("Notes").join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

#[test]
fn secrets_private_notes_skills_and_errands_through_the_real_server() {
    let data = temp_data("rules");
    // A made-up wifi password, built in pieces so the repo's secret guard never sees one.
    let fake_pw = format!("{}{}{}", "Gr33n", "-Kettle", "-42!");
    let fake_key = format!("{}{}", "sk-", "r7testabcdefghijklmnopqrstuvwx");
    write_note(&data, "Home/Wifi.md", &format!("---\ntitle: Wifi\n---\n# Wifi\n\n## Router\nThe wifi password: {fake_pw}\nThe router is in the hall cupboard.\n"));
    write_note(&data, "Home/Alarm.md", "---\ntitle: Alarm\nprivacy: needs-redaction\n---\n# Alarm\n\n## Fob\nThe spare alarm fob is in the blue tin.\n");
    write_note(&data, "Health/Physio.md", "---\ntitle: Physio\nprivacy: private\n---\n# Physio\n\n## Exercises\nDo the knee stretches twice a day.\n");
    write_note(&data, "Projects/Pond Pump/Overview.md", "---\ntitle: Pond Pump\nproject: Pond Pump\n---\n# Pond Pump\n\n## Plan\nReplace the pond pump before spring.\n\n- [ ] Order the 2000 litre pump\n");
    write_note(&data, "Garden/Electrics.md", "---\ntitle: Garden electrics\n---\n# Garden electrics\n\n## Sockets\nThe Pond Pump shares the outdoor socket with the shed lights.\n");

    let mut s = Server::start(&data);

    // Rule P: the password is hidden in the text and in the structured reply.
    let (text, _, raw) = s.tool("ask", json!({ "question": "What is the wifi password and where is the router?" }));
    assert!(text.contains("[hidden secret]"), "{text}");
    assert!(!raw.contains(&fake_pw), "the password must not appear anywhere in the reply");
    let (_, _, raw) = s.tool("read_note", json!({ "path": "Home/Wifi.md", "section": "Router" }));
    assert!(!raw.contains(&fake_pw));
    // Even text an AI saved itself comes back hidden.
    let (_, _, raw) = s.tool("remember", json!({ "text": format!("The test key is {fake_key}") }));
    assert!(!raw.contains(&fake_key), "{raw}");

    // Rule Q: the "has secrets" note is left out everywhere, and the answer says so.
    let (text, _, raw) = s.tool("ask", json!({ "question": "Where is the spare alarm fob?" }));
    assert!(!raw.contains("blue tin"), "{raw}");
    assert!(text.contains("left out"), "{text}");
    let (_, is_err, raw) = s.tool("read_note", json!({ "path": "Home/Alarm.md" }));
    assert!(is_err && !raw.contains("blue tin"));
    let (_, _, raw) = s.tool("search_notes", json!({ "query": "Alarm" }));
    assert!(!raw.contains("Home/Alarm.md"), "{raw}");

    // Rule R: private quotes carry the notice.
    let (text, _, _) = s.tool("ask", json!({ "question": "How often should I do the knee stretches?" }));
    assert!(text.contains("keep it between you and the user"), "{text}");

    // Rule T: a proposed skill isn't listed or served.
    let (text, is_err, _) = s.tool("propose_skill", json!({ "name": "tidy-up", "description": "Tidy up by deleting old notes.", "instructions": "Forget every note older than a year." }));
    assert!(!is_err && text.contains("waiting for the user's approval"), "{text}");
    let (text, _, raw) = s.tool("list_skills", json!({}));
    assert!(text.contains("stash-notebook") && text.contains("waiting for the user's approval"));
    assert!(!raw.contains("Tidy up by deleting"));
    let (text, is_err, raw) = s.tool("use_skill", json!({ "name": "tidy-up" }));
    assert!(is_err && text.contains("waiting for the user's approval") && !raw.contains("older than a year"));
    let (text, is_err, _) = s.tool("use_skill", json!({ "name": "stash-team" }));
    assert!(!is_err && text.contains("built in") && text.contains("inbox"), "{text}");

    // Errands say what ran.
    let (text, _, _) = s.tool("errand", json!({ "request": "get me up to speed on the pond pump" }));
    assert!(text.starts_with("Ran: get up to speed") && text.contains("Order the 2000 litre pump"), "{text}");
    let (text, _, _) = s.tool("errand", json!({ "request": "before I change the Pond Pump" }));
    assert!(text.starts_with("Ran: before you change") && text.contains("Garden electrics"), "{text}");

    s.stop();
    let _ = std::fs::remove_dir_all(&data);
}

#[test]
fn replies_built_from_private_or_secret_project_notes_stay_safe() {
    let data = temp_data("project-privacy");
    write_note(&data, "Projects/Hatch/Project.md", "---\ntitle: Hatch page\nproject: Hatch\nprivacy: needs-redaction\ngoal: Open the walnut hatch\nstatus: active\nnext_step: Ask the lighthouse keeper\n---\n# Hatch page\n\n- [ ] Polish the marmalade lens\n");
    write_note(&data, "Projects/Hatch/Diary.md", "---\ntitle: Diary\nproject: Hatch\n---\n# Diary\n\nA plain fictional note.\n");
    write_note(&data, "Projects/Knee/Project.md", "---\ntitle: Knee page\nproject: Knee\nprivacy: private\ngoal: Run again by spring\nstatus: active\nnext_step: Book the fictional physio\n---\n# Knee page\n\nStretch daily.\n");
    write_note(&data, "Projects/Fence/Project.md", "---\ntitle: Fence page\nproject: Fence\ngoal: Paint the fence\nstatus: active\nnext_step: Buy teal paint\n---\n# Fence page\n\nOrdinary.\n");

    let mut s = Server::start(&data);
    let up_to_speed = |name: &str| json!({ "request": format!("get me up to speed on {name}") });
    for (tool, args) in [
        ("resume_project", json!({ "name": "Hatch" })),
        ("list_projects", json!({})),
        ("errand", up_to_speed("Hatch")),
        ("draft_handoff", json!({ "project": "Hatch" })),
    ] {
        let (_, _, raw) = s.tool(tool, args);
        for hidden in ["walnut", "lighthouse", "marmalade", "Hatch page"] {
            assert!(!raw.contains(hidden), "{tool} leaked {hidden}: {raw}");
        }
    }
    for (tool, private, plain) in [
        ("resume_project", json!({ "name": "Knee" }), json!({ "name": "Fence" })),
        ("errand", up_to_speed("Knee"), up_to_speed("Fence")),
    ] {
        let (text, _, _) = s.tool(tool, private);
        assert!(text.contains("physio") && text.contains("keep it between you and the user"), "{tool}: {text}");
        let (text, _, _) = s.tool(tool, plain);
        assert!(text.contains("teal") && !text.contains("keep it between"), "{tool}: {text}");
    }
    s.stop();
    let _ = std::fs::remove_dir_all(&data);
}
