# SQLite & Form CRUD Recipe

Sverust stays database-agnostic so unused apps pay zero extra RAM or binary size. For single-binary web or desktop apps that need persistent storage, **`rusqlite` with the `bundled` feature** works cleanly with `App::extension(...)`.

## 1. Dependencies (`Cargo.toml`)

```toml
[dependencies]
rusqlite = { version = "0.37", features = ["bundled"] }
serde = { version = "1", features = ["derive"] }
sverust = "0.3"
```

> **Cross-compiling note:** On Windows → `aarch64-unknown-linux-musl` / `x86_64-unknown-linux-musl`, `rusqlite` (`bundled`) compiles C SQLite automatically once `zig` + `cargo-zigbuild` are installed (no Docker/WSL needed).

## 2. Wire Shared DB + CRUD APIs (`src/main.rs`)

```rust
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};
use sverust::__private::axum::extract::{Extension, Path};
use sverust::__private::axum::http::StatusCode;
use sverust::__private::axum::response::{IntoResponse, Redirect};
use sverust::__private::axum::routing::{delete, post};
use sverust::__private::axum::{Form, Json};

#[derive(Clone)]
pub struct Db(pub Arc<Mutex<Connection>>);

#[derive(Serialize)]
pub struct Note {
    pub id: i64,
    pub text: String,
}

#[derive(Deserialize)]
struct NewNote {
    text: String,
}

async fn create_note(Extension(db): Extension<Db>, Form(input): Form<NewNote>) -> impl IntoResponse {
    let trimmed = input.text.trim();
    if !trimmed.is_empty() {
        let conn = db.0.lock().unwrap();
        let _ = conn.execute("INSERT INTO notes (text) VALUES (?1)", params![trimmed]);
    }
    // Classic Post-Redirect-Get (works even with JS disabled!)
    Redirect::to("/notes")
}

async fn delete_note(Extension(db): Extension<Db>, Path(id): Path<i64>) -> impl IntoResponse {
    let conn = db.0.lock().unwrap();
    let _ = conn.execute("DELETE FROM notes WHERE id = ?1", params![id]);
    StatusCode::NO_CONTENT
}

fn open_db(path: &str) -> Db {
    let conn = Connection::open(path).expect("open sqlite db");
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         CREATE TABLE IF NOT EXISTS notes (
             id   INTEGER PRIMARY KEY AUTOINCREMENT,
             text TEXT NOT NULL
         );",
    )
    .expect("init schema");
    Db(Arc::new(Mutex::new(conn)))
}

fn main() -> std::io::Result<()> {
    let db = open_db("app.db");
    sverust::app!()
        .with_security_headers()
        .with_health_check()
        .extension(db)
        .api("/api/notes", post(create_note))
        .api("/api/notes/{id}", delete(delete_note))
        .serve()
}
```

> **Tip:** Prefer JSON payloads instead of HTML `<form>` posts? Swap `Form<NewNote>` for `Json<NewNote>` and return `Json(...)`.

## 3. Load Rows in `app/notes/page.rs`

```rust
use crate::{Db, Note};
use serde::Serialize;
use sverust::Metadata;
use sverust::Page;
use sverust::__private::axum::extract::Extension;
use sverust::__private::axum::response::Response;

#[derive(Serialize)]
struct NotesProps {
    notes: Vec<Note>,
}

pub(super) async fn load(page: Page, Extension(db): Extension<Db>) -> Response {
    let notes = {
        let conn = db.0.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT id, text FROM notes ORDER BY id DESC")
            .unwrap();
        stmt.query_map([], |row| {
            Ok(Note {
                id: row.get(0)?,
                text: row.get(1)?,
            })
        })
        .unwrap()
        .filter_map(Result::ok)
        .collect::<Vec<_>>()
    };

    page.render(NotesProps { notes }, Metadata::title("Notes"))
        .await
}
```

## 4. Render & Mutate in `app/notes/page.svelte`

```svelte
<script>
  let { notes = [] } = $props();

  async function remove(id) {
    await fetch(`/api/notes/${id}`, { method: 'DELETE' });
    location.reload();
  }
</script>

<h1>Notes</h1>

<form method="POST" action="/api/notes">
  <input name="text" placeholder="Write a note..." required />
  <button type="submit">Add</button>
</form>

<ul>
  {#each notes as note (note.id)}
    <li>
      <span>{note.text}</span>
      <button type="button" onclick={() => remove(note.id)}>Delete</button>
    </li>
  {/each}
</ul>
```

## 5. Production Notes
- Set `PRAGMA busy_timeout = 5000;` alongside `WAL` mode under concurrent writes.
- Use `tokio::task::spawn_blocking` if a query takes more than a few milliseconds so Tokio worker threads stay responsive.
- If you also add `.revalidate_path("/notes")` via `sverust::Revalidator` (see [Rendering, Memory & Caching](rendering-and-caching.md)), open tabs using client cache refresh automatically on writes.
