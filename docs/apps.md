# How an app works

The contract between the shell and an app. `appos guide` explains it for
the people and agents who build apps. Back to the [README](../README.md).

An app is a WebAssembly component with two functions ([wit/appos.wit](../wit/appos.wit)):

- `init()` runs once when the shell loads the app. It registers routes
  (with `:param` segments), menu entries and links in other regions of the
  site's frame, such as the footer. One app may frame the whole site
  instead of the shell ([layout.md](layout.md)).
- `start(handler, request)` runs once per request in a fresh sandbox. Like it
  calls `log` and `kv`, the app builds the page with host calls:
  `page::set-html(name, html)` ("page" is the whole page content),
  `page::add-header(html)` for `<head>` (e.g. the app's own `<style>`),
  `page::redirect`, `page::set-status`, and finally `page::done()`: the app stops
  there and is unloaded, and the shell sends the result to the browser.
  - For htmx requests, every other name replaces the content of the element
    with that id.
  - While handling a request it may ask about the other apps: whether one
    offers a feature (`features::available`) and their links in a region
    (`registry::links`), of the apps that serve only ([layout.md](layout.md#features-instead-of-feature-flags)).

`{% block name %}` doubles as the fragment `name`: list it in
`#[template(..., blocks = ["name"])]` and render it with `t.as_name()`, so one
template serves the full page and its htmx updates.

History restoration requests receive the full page, including the shell
layout. `req.htmx` is true for fragment swaps and false for full-page
loads, including history restoration. Responses vary by `HX-Request` and
`HX-History-Restore-Request` so caches keep these representations separate.

Apps are mounted at `/<app-id>/`. The manifest is small. `kv-read` grants
`kv::get` and `kv::scan`, `kv-write` grants `kv::set` and `kv::delete`; an
app that imports a kv function its manifest doesn't grant is refused:

```toml
[app]
id = "events"
name = "Events"
version = "0.1.0"
wasm = "target/wasm32-wasip2/release/events.wasm"

[capabilities]
grant = ["kv-read", "kv-write"]
```

`media = ["media.example.com"]` under `[capabilities]` names the hosts the
app's pages may load images, video and audio from, over https; without it
they load from the site alone. A media host learns who opens the page, so
the app says which hosts, and the admin screen shows them next to the
grants. It is a list of hosts and no grant: no kit is involved, only the
page's Content-Security-Policy.

`features = ["sign-up"]` under `[app]` says what the app offers the site
by name ([layout.md](layout.md#features-instead-of-feature-flags)).

## Languages

A site has languages, its own first (`--languages de,en`), and an app
offers some of them (`languages = ["de", "en"]` under `[app]`; without it,
the site's first). The address says which: a page in a further language is
under its tag, `/en/events`, the first has no prefix. We decided:

- **The address, not the browser, picks the language.** Search engines
  crawl without `Accept-Language` and need one address per language; a
  link someone shares opens in the language it was sent in; nothing is
  kept about the visitor, no cookie. The shell takes the prefix off before
  the routes are matched, so apps and kits see their paths as always.
- **The shell picks, the app is told.** `language::current()` is the
  page's, and the shell writes `<html lang>`, `Content-Language` and, for
  an app in more than one, the `hreflang` links. Apps never read headers
  for it, so a page is a function of its request and its language, and a
  review can try each route in each language.
- **The choice carries on.** Asked in a language it doesn't offer, an app
  answers in its first, but its links keep the prefix, so the next page is
  in the asked one again. `language::alternates()` is the page in each of
  the site's languages, for a switch in the layout.
- **Each page names its one address** (`rel=canonical`): in the language
  it is in, without the query. The home app's own root is the site's home.
- **A further language may have a domain of its own**
  (`--language-origin en=https://acme.com`), for a site known by another
  name in it. There it is the only language, without a prefix, and its
  prefix on the site's origin answers 308 to it: still one address per
  page and language. Alternates are then whole URLs. `request.origin`
  stays the site's, where its API and kits are; sign-in and a kit's links
  in mails use the origin the page was asked at, because cookies belong
  to one host. Signing in on one origin doesn't sign in on the other.
- **The contract grows, it doesn't change.** The language is an interface
  of its own, and labels in other languages a function of its own
  (`registry::add-label`, for the entry added last), not new fields of `request` or `link`: an app
  built before keeps running on a newer shell.
- **Texts live in the app.** The sandbox has no files, so each app carries
  its texts in its .wasm. For Rust apps the optional crate
  [appos-text](../text) reads Fluent files: whoever writes the texts edits
  `.ftl` files, plurals and all, not code. It adds about 140 KB to an app,
  which is why it is a crate of its own. The shell's own pages for
  visitors (not found, not allowed, busy) are in German and English, the
  admin screen in English.

There is no SDK crate: bindings are generated in each app from its `wit/`,
and the helpers (routes and modules, the request's time and dates, kv with
JSON, form errors) are `src/appos.rs`. Both are part of the scaffold: the
`appos` binary carries them, `appos new` writes them and `appos sync`
brings an app up to date with the binary; `appos dev` and `appos deploy`
warn when they differ. The template and the Rust examples carry the same
copies, byte for byte (`cargo test -p appos` checks).
