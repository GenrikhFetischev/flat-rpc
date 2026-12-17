use super::{Closed, Failure, Limits};
use futures_util::future::LocalBoxFuture;
use std::{
    any::{Any, TypeId},
    cell::Cell,
    collections::HashMap,
    rc::Rc,
    time::Instant,
};

#[derive(Default)]
pub struct Extensions(HashMap<TypeId, Box<dyn Any>>);

impl Extensions {
    pub fn insert<T: 'static>(&mut self, value: T) {
        self.0.insert(TypeId::of::<T>(), Box::new(value));
    }

    pub fn get<T: 'static>(&self) -> Option<&T> {
        self.0.get(&TypeId::of::<T>())?.downcast_ref()
    }
}

#[derive(Clone, Default)]
pub struct Cancellation(Rc<Cell<bool>>);

impl Cancellation {
    pub(super) async fn track<T>(self, work: impl std::future::Future<Output = T>) -> T {
        let mut guard = InFlight(Some(self));
        let result = work.await;
        guard.0 = None;
        result
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.get()
    }
}

pub struct CallContext {
    id: u32,
    route: String,
    connection: Rc<Extensions>,
    extensions: Extensions,
    deadline: Instant,
    cancellation: Cancellation,
}

impl CallContext {
    pub fn new(
        id: u32,
        route: impl Into<String>,
        connection: Rc<Extensions>,
        deadline: Instant,
    ) -> Self {
        Self {
            id,
            route: route.into(),
            connection,
            extensions: Extensions::default(),
            deadline,
            cancellation: Cancellation::default(),
        }
    }
    pub fn id(&self) -> u32 {
        self.id
    }
    pub fn route(&self) -> &str {
        &self.route
    }
    pub fn connection(&self) -> &Extensions {
        &self.connection
    }
    pub fn extensions(&self) -> &Extensions {
        &self.extensions
    }
    pub fn extensions_mut(&mut self) -> &mut Extensions {
        &mut self.extensions
    }
    pub fn deadline(&self) -> Instant {
        self.deadline
    }
    pub fn cancellation(&self) -> Cancellation {
        self.cancellation.clone()
    }
}

type Reply = Result<Vec<u8>, Failure>;
trait Dispatch {
    fn call<'a>(&'a self, ctx: &'a CallContext, data: &'a [u8]) -> LocalBoxFuture<'a, Reply>;
}
impl<F: AsyncFn(&CallContext, &[u8]) -> Reply> Dispatch for F {
    fn call<'a>(&'a self, ctx: &'a CallContext, data: &'a [u8]) -> LocalBoxFuture<'a, Reply> {
        Box::pin(self(ctx, data))
    }
}

pub struct Service<'a> {
    name: &'static str,
    dispatch: Box<dyn Dispatch + 'a>,
}

impl<'a> Service<'a> {
    pub fn new(
        name: &'static str,
        dispatch: impl AsyncFn(&CallContext, &[u8]) -> Reply + 'a,
    ) -> Self {
        Self {
            name,
            dispatch: Box::new(dispatch),
        }
    }
}

type Layer<'a> = Box<dyn Fn(&mut CallContext) -> Result<(), Failure> + 'a>;

#[derive(Default)]
pub struct Router<'a> {
    services: HashMap<&'static str, Service<'a>>,
    layers: Vec<Layer<'a>>,
}

// Retained observers can tell when the responder dropped an unfinished dispatch.
struct InFlight(Option<Cancellation>);
impl Drop for InFlight {
    fn drop(&mut self) {
        if let Some(token) = &self.0 {
            token.0.set(true);
        }
    }
}

impl Router<'_> {
    pub async fn dispatch(&self, mut ctx: CallContext, data: &[u8]) -> Reply {
        ctx.cancellation()
            .track(async {
                for layer in &self.layers {
                    layer(&mut ctx)?;
                }
                let (name, _) = ctx.route().rsplit_once('.').ok_or(Failure::UnknownMethod)?;
                let service = self.services.get(name).ok_or(Failure::UnknownMethod)?;
                service.dispatch.call(&ctx, data).await
            })
            .await
    }
}

#[derive(Default)]
pub struct ServerBuilder<'a> {
    limits: Limits,
    services: Vec<Service<'a>>,
    layers: Vec<Layer<'a>>,
}

impl<'a> ServerBuilder<'a> {
    pub fn limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }
    pub fn service(mut self, service: Service<'a>) -> Self {
        self.services.push(service);
        self
    }
    pub fn layer(mut self, layer: impl Fn(&mut CallContext) -> Result<(), Failure> + 'a) -> Self {
        self.layers.push(Box::new(layer));
        self
    }
    pub fn build(self) -> Result<Server<'a>, String> {
        let mut services = HashMap::new();
        for service in self.services {
            let name = service.name;
            if services.insert(name, service).is_some() {
                return Err(format!("duplicate service: {name}"));
            }
        }
        Ok(Server {
            limits: self.limits,
            router: Router {
                services,
                layers: self.layers,
            },
        })
    }
}

pub struct Server<'a> {
    limits: Limits,
    router: Router<'a>,
}

impl<'a> Server<'a> {
    pub fn builder() -> ServerBuilder<'a> {
        ServerBuilder::default()
    }
    pub fn router(&self) -> &Router<'a> {
        &self.router
    }
    pub fn limits(&self) -> Limits {
        self.limits
    }
    pub async fn serve(
        &self,
        connection: Extensions,
        read: impl AsyncFnMut() -> Option<Vec<u8>>,
        write: impl AsyncFnMut(Vec<u8>) -> bool,
    ) -> Result<(), Closed> {
        super::serve_context(self.limits, connection, read, write, async |ctx, body| {
            self.router.dispatch(ctx, body).await
        })
        .await
    }
}
