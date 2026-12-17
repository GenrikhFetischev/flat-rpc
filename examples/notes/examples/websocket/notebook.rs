use crate::{
    crud_rpc::Notebook,
    schema::notebook::{KeyT, NoteT},
};
use flat_rpc_server::{CallContext, Failure};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};
use tokio::sync::Notify;

#[derive(Default)]
pub struct Book {
    pub notes: Rc<RefCell<HashMap<String, NoteT>>>,
    pub writer: Cell<bool>,
    pub drop_reply: Cell<bool>,
    pub committed: Notify,
}

impl Book {
    pub fn authorize(&self, ctx: &mut CallContext) -> Result<(), Failure> {
        if self.writer.get()
            || matches!(
                ctx.route(),
                "notebook.Notebook.Get" | "notes.Notes.Get" | "notes.Notes.Exists"
            )
        {
            Ok(())
        } else {
            Err(Failure::Application(1003, "read only".into()))
        }
    }
}

fn missing() -> Failure {
    Failure::Application(1000, "missing note".into())
}

impl Notebook for Book {
    async fn create(&self, _: &CallContext, note: NoteT) -> Result<NoteT, Failure> {
        {
            let mut notes = self.notes.borrow_mut();
            if notes.contains_key(&note.key) {
                return Err(Failure::Application(1001, "duplicate key".into()));
            }
            notes.insert(note.key.clone(), note.clone());
        }
        // Test-only fault injection after commit, before serialization.
        if self.drop_reply.get() {
            self.committed.notify_one();
            return std::future::pending().await;
        }
        Ok(note)
    }

    async fn get(&self, _: &CallContext, key: KeyT) -> Result<NoteT, Failure> {
        self.notes
            .borrow()
            .get(&key.key)
            .cloned()
            .ok_or_else(missing)
    }

    async fn update(&self, _: &CallContext, note: NoteT) -> Result<NoteT, Failure> {
        *self
            .notes
            .borrow_mut()
            .get_mut(&note.key)
            .ok_or_else(missing)? = note.clone();
        Ok(note)
    }

    async fn delete(&self, _: &CallContext, key: KeyT) -> Result<NoteT, Failure> {
        self.notes.borrow_mut().remove(&key.key).ok_or_else(missing)
    }
}
