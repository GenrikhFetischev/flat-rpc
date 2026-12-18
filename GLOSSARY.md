# flat-rpc

A shared vocabulary for describing calls and events between applications.

## Language

**Service**

A named group of **methods** in an application contract.

**Method**

An operation defined by a **service** with a request type and a response type. Several methods may share the same request type.

**Unary call**

One invocation of a **method** for which the **caller** expects a single reply, either a result or an error.

**Caller**

The participant initiating a particular **unary call**.
_Avoid_ using client as a synonym for caller.

**Responder**

The participant responsible for replying to a particular **unary call**.
_Avoid_ using server as a synonym for responder.

**Event**

A one-way notification of something that happened. The sender expects no reply.

**Route**

The fully qualified name of a **method**, including its **service**.

**Call ID**

An identifier assigned by the **caller** to match a **unary call** with its reply. Its scope is one caller on one connection.

**Frame**

One complete protocol message carrying a request, a successful reply or an error reply.

**Reconnection**

Establishing a fresh connection after losing the previous one. Outstanding **unary calls** do not transfer to the new connection.

**Local cancellation**

The **caller** stops waiting for a reply. The **responder** may still complete the operation.

**Application error**

A rejection defined by the application for a particular operation.

**Framework error**

A failure defined by flat-rpc, such as an unknown **route** or an overloaded **responder**.

**Call context**

Information available to the **responder** about a particular **unary call**, its connection and any identity established by the application.

**Generation role**

The client, server or both sets of bindings selected for a language. A client initiates calls. A server registers handlers. Generating both roles does not enable reverse calls on a connection.

**Transport adapter**

The component that exchanges complete frames with a host transport and reports connection lifecycle changes to the runtime.

**Host**

The application environment that owns connection establishment, authentication and resource policy.

**Admission**

The point at which the runtime reserves capacity for a call. A responder that rejects work before admission must not invoke its handler.

**Generation manifest**

A record of generator version, inputs, output paths and content hashes used to identify stale bindings and protect user edits.
