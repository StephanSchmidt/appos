# Kits

Back to the [README](../README.md).

Besides `page`, `kv` and `users`, apps call the platform's kits:
functions in WIT, each behind a grant. An app that holds a kit's grant
imports its interface and calls its functions like its own; `appos sync`
brings the kit's WIT into the app's `wit/`, and the bindings in each
language come from it. AppOS checks the app's grant and the policy before
a call reaches the kit; a kit never checks permissions itself.

A kit is one of two things:

- Rust, compiled into the platform. The platform team builds its shell
  with `appos_shell::Platform::new().kit(...)`; the kit implements the
  `Kit` trait: its WIT, its grants, the Rust behind each function and its
  pages. [kitewell](../kitewell) is a platform with one such kit, its booking
  flow, and two apps by sales and product that call it.
- WebAssembly, deployed like an app. `appos new crm --kit` writes one in
  Rust: kit.toml (id, owner, group, grants and the functions each allows),
  its WIT in `api/`. `appos dev`, `deploy`, `versions`, `rollback`, `off`
  and `on` work in its folder, and it has versions, limits and an off
  switch like an app. [examples/acme-scoring](../examples/acme-scoring)
  scores the customers of [acme-platform](../examples/acme-platform)'s CRM
  kit; `appos guide kits` has the details.

A call an app waits for only reads. A change is a command: a function that
returns nothing, sent once the caller's request commits and run by the kit
after. A request that fails sends nothing; a command that fails is tried
again, and one that keeps failing waits on the admin screen. A kit may
have pages of its own, like Kitewell's `/book`; a Wasm kit's are at
`/<kit-id>`. A Wasm kit reaches other services only through `http::fetch`,
to the hosts in kit.toml's `[http]`, over https; apps have no network at
all. While a kit is off, the apps that hold its grants answer 503 and
their commands to it wait.

## APIs and streams

A Rust kit's route may be an API for programs, like a phone app or a CLI,
instead of a page for people. `KitRoute::get`, `post`, `put`, `patch` and
`delete` take one method, `any` takes every method, and `.api()` makes
the route an API. Its handler gets the body as it was sent
(`KitRequest::body`, any bytes; `json()` reads it) and the Authorization
header, which pages for people never get. The tokens are the kit's, and
it checks them itself. AppOS still checks the route's grant first, so
policy.csv says who may try: `p, anyone, api, zettel-api` lets every
program reach `/api/...`. A refusal is a bare 403 and a failure a bare
503, in plain text, never a page or the sign-in. `Reply::json` answers
JSON. Bodies are at most 256 KB, as for apps, unless a route takes more:
`.body_limit(10 << 20)` for a photo or a PDF, on an API or on a page for
people. A file sent from a page's form comes as multipart/form-data, as it
was sent (`KitRequest::body`, `form` empty); a body over the limit gets
413.

Some paths the web fixes in advance (RFC 8615): an OAuth server's
metadata at `/.well-known/oauth-authorization-server`, a protected
resource's at `/.well-known/oauth-protected-resource`. A kit may answer
there, under a fixed name of its own after `/.well-known/`; two kits may
have different names, never the same one. policy.csv names them by their
first part, as any page: `p, anyone, .well-known, zettel-api`.

The same for the site's icon: browsers, search engines and assistants
ask for `/favicon.ico` without reading a page, so a kit may answer it,
that one page; `p, anyone, favicon.ico, <grant>`.

A kit with an API in axum keeps it: a route `any("/api/*rest", ...)`
hands `req.to_http()` to its Router and answers with
`Reply::from_http(response)`. `appos_shell::kit` has the types (`http`,
`Body`, `Bytes`, `Stream`), axum 0.8's.

`Reply::stream` sends a body as it comes, like Server-Sent Events: the
handler returns at once, and each chunk goes out as the stream yields it.
A page has 10 seconds to answer, but its stream may run longer, until it
ends, the client goes or the shell stops. A reply from `from_http`
streams the same way.
