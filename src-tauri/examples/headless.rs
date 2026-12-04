//! Run the proxy engine without UI: `cargo run --example headless -- 18899 /tmp/peekdata`
use peek_lib::proxy::{Event, ProxyState, rules::{Rule, RuleKind}};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let port: u16 = args.next().and_then(|p| p.parse().ok()).unwrap_or(18899);
    let dir = std::path::PathBuf::from(args.next().unwrap_or_else(|| "/tmp/peek-headless".into()));
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let p = ProxyState::new(&dir, tx)?;
    *p.rules.write() = vec![Rule {
        kind: RuleKind::Mock,
        pattern: "*/peek-mock*".into(),
        body: r#"{"mocked":true}"#.into(),
        ..Default::default()
    }];
    p.start(port).await?;
    println!("listening on {port}, CA at {}", p.ca.cert_path.display());
    while let Some(ev) = rx.recv().await {
        if let Event::Upsert(s) = ev {
            if s.state != "pending" {
                println!("{} {} {} {:?} {} {:?} {:?}", s.id, s.kind, s.method, s.status, s.url, s.state, s.error);
            }
        }
    }
    Ok(())
}
