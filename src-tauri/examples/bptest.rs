//! Breakpoint + repeat smoke test: request breakpoint edits the body, response breakpoint edits status.
use peek_lib::proxy::{BpAction, Event, ProxyState, flow::EditedMessage, rules::{Rule, RuleKind}};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let p = ProxyState::new(std::path::Path::new(&std::env::args().nth(1).unwrap()), tx)?;
    *p.rules.write() = vec![Rule { kind: RuleKind::Breakpoint, pattern: "httpbin.org/anything".into(), ..Default::default() }];
    p.start(18898).await?;
    let mut repeated = false;
    while let Some(ev) = rx.recv().await {
        let Event::Upsert(s) = ev else { continue };
        if s.state == "paused" {
            let edit = if s.paused == Some("request") {
                let headers = p.store.with(s.id, |f| f.request.headers.clone()).unwrap();
                EditedMessage { method: Some("PUT".into()), url: None, status: None, headers, body: Some("EDITED-BODY".into()) }
            } else {
                let headers = p.store.with(s.id, |f| f.response.as_ref().unwrap().headers.clone()).unwrap();
                EditedMessage { method: None, url: None, status: Some(418), headers, body: None }
            };
            println!("paused {} at {:?} -> resume", s.id, s.paused);
            p.resume(s.id, BpAction::Continue(Some(edit)));
        }
        if s.state == "done" {
            println!("done {} {} {:?}", s.id, s.method, s.status);
            if !repeated { repeated = true; *p.rules.write() = vec![]; println!("repeat -> {}", p.repeat(s.id, None)?); }
        }
    }
    Ok(())
}
