use super::{ai_service, pick, read_recent, Row, CHROME_EPOCH_OFFSET_MS};

fn row(url: &str, title: &str, ms: i64) -> Row {
    (url.to_string(), title.to_string(), (ms + CHROME_EPOCH_OFFSET_MS) * 1000)
}

#[test]
fn only_the_three_ai_sites_are_allowed() {
    assert_eq!(ai_service("https://claude.ai/chat/abc"), Some("claude"));
    assert_eq!(ai_service("https://CHATGPT.com/c/1"), Some("chatgpt"));
    assert_eq!(ai_service("https://gemini.google.com"), Some("gemini"));
    for bad in [
        "http://claude.ai/chat/abc",
        "https://claude.ai.evil.com/chat/abc",
        "https://evil.com/?https://claude.ai",
        "https://user@claude.ai/chat",
        "https://claude.ai:443/chat",
        "javascript:alert(1)",
        "https://claude.ai/chat/a b",
        "file:///C:/Windows/System32/calc.exe",
    ] {
        assert_eq!(ai_service(bad), None, "{bad}");
    }
}

#[test]
fn keeps_chats_and_projects_newest_first() {
    let rows = vec![
        row("https://claude.ai/recents", "Recents - Claude", 900),
        row("https://claude.ai/chat/one", "Plan the widget - Claude", 100),
        row("https://claude.ai/chat/one?ref=x", "Plan the widget - Claude", 300),
        row("https://claude.ai/project/p1", "Glass app - Claude", 200),
        row("https://chatgpt.com/c/abc", "Rust lifetimes", 250),
        row("https://chatgpt.com/g/g-p-123/project", "ChatGPT - Side project", 50),
        row("https://gemini.google.com/app/f00", "Gemini", 400),
        row("https://chatgpt.com/c/new", "ChatGPT: Chat, Work, Create & Learn", 10),
        row("https://example.com/chat/one", "Not an AI site", 999),
    ];
    let chats = pick(rows, 5);
    let summary: Vec<(&str, &str, Option<&str>, i64)> =
        chats.iter().map(|c| (c.service, c.kind, c.title.as_deref(), c.visited)).collect();
    assert_eq!(
        summary,
        vec![
            ("gemini", "chat", None, 400),
            ("claude", "chat", Some("Plan the widget"), 300),
            ("chatgpt", "chat", Some("Rust lifetimes"), 250),
            ("claude", "project", Some("Glass app"), 200),
            ("chatgpt", "project", Some("Side project"), 50),
            ("chatgpt", "chat", None, 10),
        ]
    );
    assert_eq!(chats[1].url, "https://claude.ai/chat/one");
}

#[test]
fn caps_each_service() {
    let rows = (0..8).map(|i| row(&format!("https://claude.ai/chat/{i}"), "Chat - Claude", i)).collect();
    assert_eq!(pick(rows, 5).len(), 5);
}

#[test]
#[ignore = "reads this computer's real browser history; run with --ignored"]
fn reads_the_real_history() {
    let chats = read_recent().expect("history is readable");
    for service in ["claude", "gemini", "chatgpt"] {
        let found: Vec<_> = chats.iter().filter(|c| c.service == service).collect();
        let titled = found.iter().filter(|c| c.title.is_some()).count();
        println!("{service}: {} recent, {titled} with titles", found.len());
    }
}
