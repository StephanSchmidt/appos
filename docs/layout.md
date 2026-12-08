# The site's frame

Every page of an AppOS site sits in a frame: a header above it and a footer
below it. The shell has one built in, and one app on the site may replace
it. Back to the [README](../README.md); [apps.md](apps.md) has the rest of
the contract.

## The shell's frame

The built-in frame works without anything to set up. Its header has the
AppOS brand, the apps' menu and sign-in (or who is signed in and sign out).
Its footer has the links apps add to the region "footer"; with none, there
is no footer. Its classes start with `appos-` (shell/assets/app.css).

## Regions: where apps put links

An app adds links in `init()`. A menu entry is a link in the region "nav":

```rust
registry::add_menu("Events", "/");                     // region "nav"
registry::add_link("footer", "Imprint", "/imprint");    // region "footer"
```

A region's name is the app's choice: lowercase letters, digits and `-`. The
frame decides which regions it shows and where; any app can read a region
while handling a request (`registry::links`). An app turned off has no
links in any region. The shell's frame shows
"nav" and "footer"; a layout may show more, such as a "help" region in its
header. Links come in the order of the apps' ids, each app's in the order
it added them. A link is marked active when the page shown is its own or
one below it, and only the most specific one is.

## Features instead of feature flags

An app offers the site something by name in its `app.toml`, and every app
can ask whether it is there:

```toml
[app]
id = "sign-up"
features = ["sign-up"]
```

```rust
if features::available("sign-up") {
    for link in registry::links("sign-up") { /* a button: link.label → link.href */ }
}
```

`features::available` is true while an app that offers the feature is
deployed and turned on; turning it off or on in the admin screen is the
switch, where a feature flag would be. Where to link, the app that offers
it says, with a link in a region (`registry::add_link("sign-up", "Sign
up", "/")` in its `init`); `registry::links` gives the links of the apps
that serve, and a turned-off app's links are in no region, the frame's
included. A feature says that something is there, a region where it is
linked: one name for each meaning, so that people and agents writing apps
never pick between two that mean nearly the same. Both calls work only
while handling a request; in `init` the other apps are still loading.

## A layout app

An app frames the site when it holds the grant `layout` and its `init()`
names the handler that frames:

```rust
registry::set_layout("layout");
```

For each full page the shell builds the page as always, then starts that
handler in a sandbox of its own. The handler reads the page with
`frame::current()`:

| Field | What |
|---|---|
| `path` | the page's path on the site, e.g. `/events/new` |
| `title` | the page's title: the one it set, else the app's name or the shell page's |
| `app` | the app or kit whose page it is; none for the shell's own pages, like the list of apps and its messages |
| `regions` | each region with its links: label, href, active |
| `sign-in` | while sign-in is on and nobody is signed in: where to sign in and come back |
| `sign-out` | while someone is signed in: where to POST to sign out |

The links come in the page's language and below its prefix
([apps.md](apps.md#languages)); `language::current()` is the framed page's
language, and `language::alternates()` the page in each of the site's
languages, for a switch.

It sets `header` and `footer` with `page::set-html` (one may be empty), and
may add to `<head>` with `page::add-header`, e.g. its CSS. A `<title>` it
adds names the tab instead of the page's, e.g. the page's title and the
site's name. The page goes
between header and footer in `<main>`. Who is signed in is
`users::current()`, with the grant `user-read` and a policy that allows it.

`examples/layout` is a layout app that frames the site the way the shell
does, with its own templates and CSS. It is a starting point to copy and
change.

## What stays the shell's

- **Falling back.** If the layout traps, runs out of its budget, waits too
  long for a free slot, is turned off, or answers with anything but a header
  and a footer (another name, a status, a redirect), the page goes out in
  the shell's frame. A broken layout can't take the site down. Its failures
  count toward its rollback like any request's, and the admin screen's log
  shows them under the route `layout`.
- **One at a time.** A deploy of a second layout app is refused while one
  is live. The shell checks at load that an app calling `set-layout` holds
  `layout`, and that one holding `layout` calls it.
- **Full pages only.** htmx updates, redirects, HEAD requests, kits' APIs
  and the admin screen are never framed by the layout.
- **The page is the app's.** The layout sees each page's path and title,
  not its content, and can't change it. Its other grants follow the policy
  for the visitor; `layout` itself always works while it frames, as the
  shell starts it, not the visitor.

A layout's HTML is on every page, so `layout` is a grant to rate high in
the risk file (`risk.toml` rates it 6).

## The home page

The shell's `/` lists the apps, which is for a team, not for visitors. An
app holding the grant `home` is the home page instead: `/` shows its own
page at `/`, which it must have. One app at a time; turned off, the list is
back. The grant calls nothing, so the page is for anyone the app's page is
for. Everyone sees it first, so rate it high in the risk file
(`risk.toml` rates it 5).
