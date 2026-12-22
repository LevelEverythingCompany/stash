//! Fuzz-style and concurrent multi-process write robustness tests for `stash-mcp`.
//!
//! 1. Throws malformed JSON, huge payloads, null bytes, right-to-left/bidi text, emoji,
//!    combining marks, and wrong argument types at every `stash-mcp` tool over live stdio.
//! 2. Runs simultaneous multi-process writes from `Notebook::open_in_dir` (desktop app)
//!    and a live `stash-mcp` child process against the exact same sandbox notebook and
//!    verifies zero panics, zero lost writes, and intact SQLite integrity.

use std::collections::HashSet;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Barrier};
use std::thread;

use serde_json::{json, Value};
use stash_core::{MemoryFilter, Notebook};

fn fresh_sandbox(label: &str) -> PathBuf {
    let workspace_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root");
    let dir = workspace_root
        .join(".tmp")
        .join(format!("{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn send_raw_line(
    stdin: &mut impl Write,
    reader: &mut BufReader<impl std::io::Read>,
    raw_line: &str,
) -> Value {
    writeln!(stdin, "{raw_line}").expect("write line to stash-mcp");
    stdin.flush().expect("flush line to stash-mcp");
    let mut line = String::new();
    let n = reader.read_line(&mut line).expect("read response line");
    assert!(n > 0, "stash-mcp exited unexpectedly on input: {raw_line}");
    serde_json::from_str(line.trim()).expect("valid JSON-RPC response")
}

#[test]
fn a_byte_order_mark_before_the_first_message_is_ignored() {
    let sandbox = fresh_sandbox("bom-mcp");
    let mut child = Command::new(env!("CARGO_BIN_EXE_stash-mcp"))
        .env("STASH_DATA_DIR", &sandbox)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn stash-mcp");
    let mut stdin = child.stdin.take().unwrap();
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    let hello = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} });
    let reply = send_raw_line(&mut stdin, &mut reader, &format!("\u{feff}{hello}"));
    assert!(reply["result"]["serverInfo"].is_object(), "{reply}");
    drop(stdin);
    assert!(child.wait().unwrap().success());
    let _ = std::fs::remove_dir_all(&sandbox);
}

#[test]
fn fuzz_every_stash_mcp_tool_with_malformed_huge_unicode_and_null_inputs() {
    let sandbox = fresh_sandbox("fuzz-mcp");
    let bin = env!("CARGO_BIN_EXE_stash-mcp");

    let mut child = Command::new(bin)
        .env("STASH_DATA_DIR", &sandbox)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn stash-mcp");

    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout);

    // 1. Malformed raw lines, non-object JSON values, strange JSON-RPC shapes
    let malformed_lines = vec![
        "{not valid json at all".to_string(),
        "{{{[[[".to_string(),
        "null".to_string(),
        "42".to_string(),
        "true".to_string(),
        "[\"array\", 1, 2]".to_string(),
        format!("{{\"unclosed_huge\": \"{}\"", "x".repeat(80_000)),
        json!({ "jsonrpc": "2.0", "id": 1, "method": 9999, "params": "bad" }).to_string(),
        json!({ "jsonrpc": "2.0", "id": "str-id", "method": "unknown/method", "params": [1,2,3] })
            .to_string(),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "prompts/get", "params": { "name": "\0bad🦉" } })
            .to_string(),
    ];

    for raw in &malformed_lines {
        let resp = send_raw_line(&mut stdin, &mut reader, raw);
        assert_eq!(resp["jsonrpc"], "2.0");
    }

    // Notifications (valid JSON objects without `id`) produce no response and must not wedge the server
    writeln!(
        stdin,
        "{}",
        json!({ "broken_notification_without_id": "x".repeat(80_000) })
    )
    .unwrap();
    stdin.flush().unwrap();

    // 2. Odd payloads thrown at EVERY single stash-mcp tool:
    //    ask, remember, confirm, correct, forget, handoff_note (write + list), log_mistake
    let weird_strings = vec![
        String::new(),
        "   ".to_string(),
        "embedded\0null\0byte".to_string(),
        "\0".to_string(),
        "🦉👨‍👩‍👧‍👦🌿 Pip’s test with emoji & curly quotes “hello”".to_string(),
        "\u{202E}مرحبا بالعالم — שלום עולם — RTL bidi override\u{202C}".to_string(),
        "Z\u{0301}\u{0308}\u{0327}a\u{030A}l\u{0336}g\u{0311}o combining marks".to_string(),
        "\"NEAR/1\" * OR AND NOT () ''; DROP TABLE memories; --".to_string(),
        "日本語と한국어とहिन्दीのノート".to_string(),
        "q".repeat(501),       // Over 500-char question cap
        "n".repeat(1_001),     // Over 1,000-char handoff/mistake cap
        "m".repeat(2_001),     // Over 2,000-char memory cap
        "huge".repeat(25_000), // 100,000 chars
    ];

    let mut req_id = 100i64;
    for s in &weird_strings {
        let tool_calls = vec![
            ("ask", json!({ "question": s })),
            ("ask", json!({ "question": [1, 2, 3] })),
            ("remember", json!({ "text": s, "source": s, "replaces_id": s })),
            ("remember", json!({ "text": 12345 })),
            ("confirm", json!({ "id": s })),
            ("correct", json!({ "id": s, "new_text": s, "source": s })),
            ("forget", json!({ "id": s })),
            (
                "handoff_note",
                json!({
                    "mode": "write",
                    "from_helper": s,
                    "to_helper": s,
                    "topic": s,
                    "summary": s,
                    "next_step": s
                }),
            ),
            ("handoff_note", json!({ "mode": "list" })),
            ("handoff_note", json!({ "mode": s })),
            (
                "log_mistake",
                json!({
                    "topic": s,
                    "helper": s,
                    "what_happened": s,
                    "what_to_do_instead": s
                }),
            ),
            ("read_note", json!({ "path": s, "section": s, "full": false })),
            ("search_notes", json!({ "query": s, "folder": s, "project": s })),
            (
                "write_note",
                json!({ "path": s, "title": s, "content": s, "project": s, "tags": [s] }),
            ),
            (
                "append_to_note",
                json!({ "path": s, "heading": s, "content": s }),
            ),
            ("resume_project", json!({ "name": s })),
            ("nonexistent_tool", json!({ "anything": s })),
        ];

        for (tool_name, arguments) in tool_calls {
            req_id += 1;
            let payload = json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "method": "tools/call",
                "params": {
                    "name": tool_name,
                    "arguments": arguments
                }
            });
            let resp = send_raw_line(&mut stdin, &mut reader, &payload.to_string());
            assert_eq!(resp["id"], req_id);
            assert!(
                resp.get("result").is_some(),
                "tool {tool_name} must return structured result without crashing: {resp}"
            );
        }
    }

    // 3. Prove stash-mcp is still completely alive and responsive afterward
    let ping = send_raw_line(
        &mut stdin,
        &mut reader,
        &json!({ "jsonrpc": "2.0", "id": 99999, "method": "ping", "params": {} }).to_string(),
    );
    assert_eq!(ping["id"], 99999);
    assert!(ping.get("result").is_some());

    drop(stdin);
    let status = child.wait().expect("wait for stash-mcp clean exit");
    assert!(status.success(), "stash-mcp exited cleanly with code 0");

    let _ = std::fs::remove_dir_all(&sandbox);
}

#[test]
fn concurrent_app_and_stash_mcp_writes_lose_nothing_and_keep_notebook_healthy() {
    let sandbox = fresh_sandbox("concurrent-app-mcp");
    let bin = env!("CARGO_BIN_EXE_stash-mcp");

    // Initialize the sandbox notebook first so both writers hit the exact same file concurrently
    {
        let init_nb = Notebook::open_in_dir(&sandbox).expect("init sandbox notebook");
        init_nb
            .remember("Initial anchor note: household kettle filter is model KF-4.", "You told me directly", None)
            .expect("seed anchor memory");
    }

    let barrier = Arc::new(Barrier::new(2));

    // Thread A: simulates the Desktop App opening and writing 20 memories, 10 handoffs,
    // 10 mistake entries, and running concurrent `ask()` queries.
    let sandbox_app = sandbox.clone();
    let barrier_app = Arc::clone(&barrier);
    let app_handle = thread::spawn(move || {
        let app_nb = Notebook::open_in_dir(&sandbox_app).expect("app open_in_dir");
        barrier_app.wait();

        for i in 0..20 {
            let text = format!("App concurrent note #{i}: garden bed {i} has marigolds.");
            app_nb
                .remember(&text, "You told me directly", None)
                .unwrap_or_else(|e| panic!("app remember #{i} failed: {e}"));

            if i < 10 {
                app_nb
                    .add_handoff_note(
                        "Planner",
                        "Researcher",
                        &format!("App Handoff #{i}"),
                        &format!("Planned step {i}"),
                        "Check spacing",
                    )
                    .unwrap_or_else(|e| panic!("app handoff #{i} failed: {e}"));

                app_nb
                    .log_mistake(
                        &format!("App Lesson #{i}"),
                        "Writer",
                        "Used jargon",
                        "Use plain words",
                    )
                    .unwrap_or_else(|e| panic!("app mistake #{i} failed: {e}"));
            }

            if i % 4 == 0 {
                let _ = app_nb.ask("marigolds garden bed").expect("concurrent app ask");
            }
        }
    });

    // Thread B: spawns the real `stash-mcp` child binary pointed at the exact same sandbox
    // directory and sends 20 `remember` calls (within the 30/min limit!), 10 `handoff_note`
    // calls, 10 `log_mistake` calls, and concurrent `ask` calls over stdio.
    let sandbox_mcp = sandbox.clone();
    let barrier_mcp = Arc::clone(&barrier);
    let mcp_handle = thread::spawn(move || {
        let mut child = Command::new(bin)
            .env("STASH_DATA_DIR", &sandbox_mcp)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn concurrent stash-mcp");

        let mut stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let mut reader = BufReader::new(stdout);

        // Ensure stash-mcp has opened the DB before releasing the simultaneous write barrier
        let ping = send_raw_line(
            &mut stdin,
            &mut reader,
            &json!({ "jsonrpc": "2.0", "id": 1, "method": "ping", "params": {} }).to_string(),
        );
        assert_eq!(ping["id"], 1);

        barrier_mcp.wait();

        let mut rpc_id = 10i64;
        for i in 0..20 {
            rpc_id += 1;
            let rem = send_raw_line(
                &mut stdin,
                &mut reader,
                &json!({
                    "jsonrpc": "2.0",
                    "id": rpc_id,
                    "method": "tools/call",
                    "params": {
                        "name": "remember",
                        "arguments": {
                            "text": format!("MCP concurrent note #{i}: bookshelf row {i} holds mystery novels.")
                        }
                    }
                })
                .to_string(),
            );
            assert_eq!(
                rem["result"]["isError"],
                json!(false),
                "mcp remember #{i} failed: {rem}"
            );

            if i < 10 {
                rpc_id += 1;
                let ho = send_raw_line(
                    &mut stdin,
                    &mut reader,
                    &json!({
                        "jsonrpc": "2.0",
                        "id": rpc_id,
                        "method": "tools/call",
                        "params": {
                            "name": "handoff_note",
                            "arguments": {
                                "mode": "write",
                                "from_helper": "Researcher",
                                "to_helper": "Writer",
                                "topic": format!("MCP Handoff #{i}"),
                                "summary": format!("Researched row {i}"),
                                "next_step": "Draft note"
                            }
                        }
                    })
                    .to_string(),
                );
                assert_eq!(
                    ho["result"]["isError"],
                    json!(false),
                    "mcp handoff #{i} failed: {ho}"
                );

                rpc_id += 1;
                let lm = send_raw_line(
                    &mut stdin,
                    &mut reader,
                    &json!({
                        "jsonrpc": "2.0",
                        "id": rpc_id,
                        "method": "tools/call",
                        "params": {
                            "name": "log_mistake",
                            "arguments": {
                                "topic": format!("MCP Lesson #{i}"),
                                "helper": "Planner",
                                "what_happened": "Skipped shelf label",
                                "what_to_do_instead": "Include row number"
                            }
                        }
                    })
                    .to_string(),
                );
                assert_eq!(
                    lm["result"]["isError"],
                    json!(false),
                    "mcp mistake #{i} failed: {lm}"
                );
            }

            if i % 4 == 0 {
                rpc_id += 1;
                let ask_resp = send_raw_line(
                    &mut stdin,
                    &mut reader,
                    &json!({
                        "jsonrpc": "2.0",
                        "id": rpc_id,
                        "method": "tools/call",
                        "params": {
                            "name": "ask",
                            "arguments": { "question": "mystery novels bookshelf" }
                        }
                    })
                    .to_string(),
                );
                assert_eq!(ask_resp["result"]["isError"], json!(false));
            }
        }

        drop(stdin);
        let status = child.wait().expect("wait concurrent stash-mcp");
        assert!(status.success());
    });

    app_handle.join().expect("app writer thread panicked");
    mcp_handle.join().expect("mcp writer thread panicked");

    // Reopen notebook (runs `PRAGMA quick_check(1)`) and verify EVERY SINGLE WRITE survived!
    let verify_nb = Notebook::open_in_dir(&sandbox).expect("reopen healthy notebook after concurrent stress");
    let active = verify_nb
        .list_memories(MemoryFilter::Active, None)
        .expect("list active memories");
    // 1 initial anchor + 20 app memories + 20 stash-mcp memories = 41 active memories
    assert_eq!(active.len(), 41, "expected all 41 concurrent memories with zero loss");

    let texts: HashSet<String> = active.into_iter().map(|m| m.text).collect();
    for i in 0..20 {
        assert!(
            texts.contains(&format!("App concurrent note #{i}: garden bed {i} has marigolds.")),
            "missing app note #{i}"
        );
        assert!(
            texts.contains(&format!("MCP concurrent note #{i}: bookshelf row {i} holds mystery novels.")),
            "missing mcp note #{i}"
        );
    }

    let handoffs = verify_nb.list_handoff_notes().expect("list handoff notes");
    assert_eq!(handoffs.len(), 20, "expected all 20 concurrent handoff notes");

    let mistakes = verify_nb.list_mistakes().expect("list mistakes");
    assert_eq!(mistakes.len(), 20, "expected all 20 concurrent mistake entries");

    // Verify FTS5 index is completely consistent and searchable for both writers' memories
    let garden_ans = verify_nb.ask("marigolds in garden bed 17").unwrap();
    assert!(garden_ans.passages.iter().any(|p| p.quote.contains("garden bed 17")));
    let shelf_ans = verify_nb.ask("mystery novels on bookshelf row 18").unwrap();
    assert!(shelf_ans.passages.iter().any(|p| p.quote.contains("bookshelf row 18")));

    let _ = std::fs::remove_dir_all(&sandbox);
}
