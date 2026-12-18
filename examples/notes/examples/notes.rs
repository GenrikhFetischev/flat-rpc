#[path = "../generated/desk/rpc.rs"]
mod rpc;
#[path = "../generated/desk/desk_generated.rs"]
mod schema;
use flat_rpc_server::{CallContext, Extensions, Server};
use flat_rpc_websocket::{accept_server, ErrorResponse, Request, Response};
use rpc::RpcError;
use schema::desk::*;
use tokio::{net::TcpListener, task::LocalSet};

use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
#[derive(Clone, Default)]
struct Book(Rc<RefCell<BTreeMap<String, (&'static str, NoteT)>>>);
fn error(code: u16, msg: &str) -> RpcError {
    RpcError::Application(code, msg.into())
}
fn user(token: &str) -> Result<&'static str, RpcError> {
    match token {
        "ada-demo" => Ok("Ada"),
        "leo-demo" => Ok("Leo"),
        _ => Err(error(1003, "Sign in")),
    }
}
enum Action {
    Create,
    Get,
    Update,
    Delete,
}
impl Book {
    fn apply(&self, action: Action, e: EntryT) -> Result<NoteT, RpcError> {
        let who = user(&e.token)?;
        let mut notes = self.0.borrow_mut();
        if e.key.is_empty()
            || e.key.contains(['\n', '\r'])
            || e.key.len() > 100
            || e.text.len() > 4096
        {
            return Err(error(
                1004,
                "Use a single-line title up to 100 bytes and text up to 4096 bytes",
            ));
        }
        let existing = notes.get(&e.key);
        if let Some((owner, note)) = existing {
            if *owner != who {
                return Err(error(1002, "Private note"));
            }
            match action {
                Action::Create => return Err(error(1001, "Title already exists")),
                Action::Delete => return Ok(notes.remove(&e.key).unwrap().1),
                Action::Get => return Ok(note.clone()),
                Action::Update => {}
            }
        } else if !matches!(action, Action::Create) {
            return Err(error(1000, "Note missing"));
        }
        if existing.is_none() && notes.len() >= 100 {
            return Err(error(1005, "Workspace full"));
        }
        let mut note = NoteT::default();
        note.key = e.key;
        note.text = e.text;
        notes.insert(note.key.clone(), (who, note.clone()));
        Ok(note)
    }
}
impl rpc::Workspace for Book {
    async fn search(&self, _: &CallContext, q: QueryT) -> Result<ResultsT, RpcError> {
        let who = user(&q.token)?;
        let mut result = ResultsT::default();
        result.notes = self
            .0
            .borrow()
            .values()
            .filter(|(owner, n)| {
                *owner == who && (n.key.contains(&q.term) || n.text.contains(&q.term))
            })
            .map(|(_, n)| n.clone())
            .collect();
        Ok(result)
    }
    async fn create(&self, _: &CallContext, e: EntryT) -> Result<NoteT, RpcError> {
        self.apply(Action::Create, e)
    }
    async fn get(&self, _: &CallContext, e: EntryT) -> Result<NoteT, RpcError> {
        self.apply(Action::Get, e)
    }
    async fn update(&self, _: &CallContext, e: EntryT) -> Result<NoteT, RpcError> {
        self.apply(Action::Update, e)
    }
    async fn delete(&self, _: &CallContext, e: EntryT) -> Result<NoteT, RpcError> {
        self.apply(Action::Delete, e)
    }
}
async fn serve(origin: String) -> std::io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    println!("{}", listener.local_addr()?.port());
    LocalSet::new()
        .run_until(async {
            let book = Book::default();
            loop {
                let (stream, _) = listener.accept().await?;
                let origin = origin.clone();
                let book = book.clone();
                tokio::task::spawn_local(async move {
                    let server = Server::builder()
                        .service(rpc::workspace_service(&book))
                        .build()
                        .unwrap();
                    let policy = |req: &Request, res: Response| {
                        if req
                            .headers()
                            .get("origin")
                            .is_none_or(|v| v == origin.as_str())
                        {
                            Ok(res)
                        } else {
                            let mut denied = ErrorResponse::new(None);
                            *denied.status_mut() = 403.try_into().unwrap();
                            Err(denied)
                        }
                    };
                    let _ = accept_server(stream, policy, &server, Extensions::default()).await;
                });
            }
        })
        .await
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let port = args.next().ok_or("port required")?;
    if port == "serve" {
        return Ok(serve(format!(
            "http://127.0.0.1:{}",
            args.next().ok_or("browser port required")?.parse::<u16>()?
        ))
        .await?);
    }
    let conn = flat_rpc_websocket::Client::new()
        .connect(&format!("ws://127.0.0.1:{}", port.parse::<u16>()?))
        .await?;
    let client = rpc::Client::new(conn.clone()).workspace();
    let method = args.next().ok_or("expected method")?;
    let mut e = EntryT::default();
    e.token = std::env::var("NOTES_TOKEN")?;
    let values: Vec<_> = args.collect();
    match (method.as_str(), values.as_slice()) {
        ("search", []) => {}
        ("search" | "get" | "delete", [key]) => e.key = key.clone(),
        ("create" | "update", [key, text]) => {
            e.key = key.clone();
            e.text = text.clone();
        }
        _ => return Err(
            "use search [term], get TITLE, delete TITLE, create TITLE TEXT or update TITLE TEXT"
                .into(),
        ),
    }
    let start = std::time::Instant::now();
    let result = match method.as_str() {
        "search" => {
            let mut query = QueryT::default();
            query.token = e.token;
            query.term = e.key;
            client.search(query).await.map(|r| r.notes)
        }
        "get" => client.get(e).await.map(|n| vec![n]),
        "create" => client.create(e).await.map(|n| vec![n]),
        "update" => client.update(e).await.map(|n| vec![n]),
        "delete" => client.delete(e).await.map(|n| vec![n]),
        _ => return Err("expected search, get, create, update or delete".into()),
    };
    eprintln!(
        "desk.Workspace.{}  {}  {:?}",
        method[..1].to_uppercase() + &method[1..],
        if result.is_ok() { "OK" } else { "Error" },
        start.elapsed()
    );
    conn.close().await;
    for n in result? {
        println!("{}\t{}", n.key, n.text)
    }
    Ok(())
}
