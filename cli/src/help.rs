//! The help texts and the guide: the documentation of appos, for people and
//! their agents.

// Help and guide text go to a terminal like everything else.
use appos_shell::terminal_print as print;

pub const HELP: &str = r#"appos: build apps for an AppOS shell

An AppOS app is a small program in Rust, TypeScript or Java, compiled to
WebAssembly. The shell runs it in a sandbox, mounts it at /<app-id>/, wraps
its pages in the site layout, and gives it storage. Pages are templates
(Askama in Rust, html`...` in TypeScript, html("...") in Java); htmx makes
them interactive without writing JavaScript.

Apps:
  appos new <name> [--group <team>] [--ts | --java | --kit]
                       create an app in ./<name>: a working hello world,
                       in TypeScript with --ts, in Java with --java. Change
                       it into your app. With --kit, a kit instead: functions
                       the platform's apps call (appos guide kits)
  appos dev            build the app (or kit) in this directory, run it in a
                       local shell, and rebuild and reload it whenever you
                       change it
  appos build          build only
  appos review         write what appfuzz needs to review the app (its
                       grants and limits, your data and requests) and
                       the command that runs it
  appos sync           update the app's SDK (src/appos.rs, src/appos.ts or
                       src/main/java/app/Appos.java), wit/ and fakes/ to
                       this appos and the current platform
  appos guide          how apps work: routes, the page, htmx, storage, styles, rules

Platforms (the shells you deploy to, like kubectl contexts). Not needed for
local development: `appos new` and `appos dev` work without one, and there
is nothing to configure.
  appos login <url>    connect to a shell's platform API and make it current.
                       A shell also serves: curl -fsSL <url>/_platform/install | sh
  appos logout         end the token of the current platform
  appos platforms      list known platforms
  appos use <name>     switch the current platform
  appos hosts          what the current platform offers: capabilities, apps
  appos deploy [app.zip]
                       build the app in this directory and run it on the
                       current platform; or send an app.zip made elsewhere
  appos pack [file]    build the app as one file, app.zip, to deploy later
  appos versions       the versions of this app on the current platform
  appos log [--failures]
                       what happened to this app on the current platform,
                       with the errors behind rollbacks and limit hits
  appos rollback [version] [--reason <text>]
                       make an earlier version live again
  appos off [--reason <text>]
                       turn the app off: it answers with a page saying so
  appos on [--reason <text>]
                       turn it on again, unless an admin turned it off
  appos audit [--json] the live apps on the current platform that use a
                       crate with a known vulnerability

Every command has its own help: appos <command> --help
appos --version prints the version.

Start: appos new <name>, cd <name>, appos dev, then read src/lib.rs and src/hello/.
"#;

const GUIDE: &str = r#"How AppOS apps work

The hello world from `appos new` is only a starting point. Change, rename,
restructure or replace anything in it: the HTML, the CSS, the Rust code,
the templates, the file layout, the look. Fixed are only the contract with
the shell (wit/, the page:: and kv:: calls) and the sandbox limits under
RULES. FORMS, STORAGE and ERRORS are what keeps an app safe and easy to
change as it grows.

Each section also prints on its own: appos guide <section>, one of files,
lifecycle, request, page, templates, htmx, forms, storage, users, errors,
styles, layout, languages, features, rules, git, dev, testing, typescript,
java, kits.

FILES (as appos new creates them)
  app.toml             id, name, version, owner (who to ask about the app,
                       like "Jane Doe <jane@example.com>"), group (the team
                       it belongs to, like "Marketing"; a deploy needs both),
                       the .wasm path, the capabilities the app is granted,
                       and [[data]]: what data it keeps, where and why
                       (appos deploy --help); features: what it offers
                       the site by name (FEATURES)
  Cargo.toml           a normal Rust crate. Add crates that build for
                       wasm32-wasip2 (pure Rust, no networking or files).
                       serde, serde_json, thiserror and uuid are already
                       there. Its [lints] deny unwrap() outside tests.
  Cargo.lock           the exact versions of those crates; commit it
  Makefile             make check: formatting, lints and unit tests;
                       make fmt fixes the formatting; make dev runs appos dev
  clippy.toml          lets tests unwrap()
  rust-toolchain.toml  the Rust toolchain; rustup installs what it lists
  .gitignore           keeps target/ and appos-data/ out of git
  src/lib.rs           your app: init() and start(); MODULES lists the
                       modules, and it explains their layers
  src/hello/           a module: routes (mod.rs), handlers (web.rs), one
                       usecase per file, IO (db.rs), data and rules, including
                       input checks (domain.rs)
  src/appos.rs         the SDK: bindings to the shell and helpers (routes and
                       modules, the request's time, dates, kv with JSON, form
                       errors). `appos sync` replaces it with the one of your
                       appos, so keep your own code elsewhere
  templates/           Askama templates (Jinja syntax), checked at compile
                       time: the shared style.css, and a folder per module
  wit/                 the contract with the shell, from the platform (or
                       built into appos). The bindings are generated from it
                       at build time; a shell refuses an app built against a
                       contract it doesn't have, so don't edit it: `appos
                       sync` updates it, and appos dev and appos deploy warn
                       when it differs
  icon.svg             optional: the app's icon, square, up to 64 KB; the
                       shell shows it in the browser tab of the app's pages
                       (unless the app sets its own), in the app list and
                       on the admin screen

LIFECYCLE
  init()               runs once when the shell loads the app. Each module
                       lists its routes and menu entries in its mod.rs:
                         pub const MODULE: Module = Module {
                             routes: &[
                                 Route::get("/", web::index),
                                 Route::post("/tasks/:id/done", web::done),
                             ],
                             menu: &[("Tasks", "/")],
                         };
                       src/lib.rs lists the modules,
                         const MODULES: &[Module] = &[tasks::MODULE];
                       and init() registers them: appos::register(MODULES).
                       Paths are below the app's base; :name segments arrive as
                       req.param("name"). Links in other places of the
                       site's frame, such as the footer, also go here:
                         registry::add_link("footer", "Imprint", "/imprint");
  start(handler, req)  runs per request in a fresh sandbox: nothing in memory
                       survives between requests, keep state in kv.
                       appos::dispatch(MODULES, &handler, &req) calls the
                       route's function, which builds the page with page::
                       calls; then page::done() sends the result to the
                       browser.

REQUEST
  req.param(n) req.query(n) req.form(n)   route, query and form values (text;
                                          check them, they can hold anything)
  req.htmx             true for htmx fragment swaps; false for full pages,
                       including history restoration
  req.url("/tasks")    "/<app-id>/tasks"; req.url("/") is the app's home
  req.url_with("/", &[("q", "a b")])      the same with an encoded query string
  req.base             "/<app-id>"; pass it to templates and write {{ base }}/tasks
  req.now()            the current time, an appos::time::Time in the
                       platform's offset: .unix() seconds, .date(), .clock()
                       (h, m, s), .plus(secs); it prints and stores (serde)
                       as RFC 3339 text, "2026-11-11T14:05:09+01:00", and
                       Time::parse reads that back
  appos::time          Date: Date::parse("2026-11-11"), .weekday() (0 is
                       Monday), .plus_days(n), .at(h, m, s, offset);
                       time::parse_time("14:05"); MINUTE, HOUR, DAY seconds

THE PAGE
  Per request the app calls these, like it calls kv:
    page::set_html("page", &html(&t))    the whole page content; the shell adds
                                         layout, menu and scripts
    page::set_html("tasks", &html(&t.as_tasks()))
                                         a named part, for htmx requests
    page::add_header(html)               adds to <head>; helpers:
                                           appos::style(css)    a <style> block
                                           appos::title("Tasks")
    page::redirect(&req.url("/"))        send the browser to another page
    page::set_status(code)               200 unless set
    appos::not_found()                   a 404 page
    page::done()                         the app is done: it stops right
                                         there and is unloaded, and the page
                                         is sent. Nothing after it runs, so
                                         save to kv first. Returning from
                                         start() without done() also sends
                                         what was set.
  There are two kinds of request:
  - a full-page request (req.htmx is false): set "page", a full page. After a
    form post, page::redirect(&req.url("/")) instead; the next page reads
    what it shows from kv. History restoration also needs the full page.
  - an htmx request (req.htmx is true): set named parts. The shell sends each
    one as
        <div id="tasks" hx-swap-oob="innerHTML">...</div>
    and htmx puts it into the element with id "tasks", which must already be
    on the page. Parts with no matching element are ignored.
  Only what you set changes. If the server changes something else the user
  sees, such as a form's input values, set that part too.
  Named parts on a normal request show the user an error page; "page" sent
  to an htmx request from an element with hx-swap="none" changes nothing.

TEMPLATES (ASKAMA)
  Give each part that can change an element with an id and a block of the
  same name, and list the blocks in the template's struct:
      <ul id="tasks">{% block tasks %}...{% endblock %}</ul>
      #[derive(Template)]
      #[template(path = "index.html", blocks = ["tasks", "count", "form"])]
      struct Index { base: String, ... }
  t.as_tasks() renders only that block. One template serves the full page
  and all of its updates.
  A block inside {% if %}, {% for %} or {% match %} renders empty on its
  own, with no error. Put the condition inside the block instead:
      <p id="error">{% block error %}{% if let Some(e) = error %}{{ e }}{% endif %}{% endblock %}</p>
  and test each block alone (t.as_error().render()). The same for a form
  that turns into a thank-you: one block, the if inside it.
  Askama is Rust inside Jinja syntax; fields are borrowed, so compare with
  a deref where needed (e.g. {% if item.id == *selected %}):
      {% if let Some(e) = error %}<p class="error">{{ e }}</p>{% endif %}
      {% for t in tasks %}<li>{{ t.title }}</li>{% else %}<li>Nothing yet</li>{% endfor %}
      {% match status %}{% when Status::Open(by) %}open, {{ by }}{% when Status::Done %}done{% endmatch %}
      {% if !q.is_empty() %} ... {{ tasks.len() }}
  Everything is HTML-escaped. Never use |safe on input.

HTMX
  <form method="post" action="{{ base }}/tasks" hx-post="{{ base }}/tasks" hx-swap="none">
  hx-swap="none": the named parts the app sets do the updating. Keep
  method/action so the form also works without JavaScript.
  htmx swaps the parts of a 409 or 422 response like those of a 200 (see
  FORMS).
  The shell loads htmx 2.0.4. What makes htmx run code is blocked by the
  Content Security Policy (RULES): hx-on, trigger filters such as
  keyup[key=='Enter'], and js: in hx-vals. An element htmx replaces keeps
  focus and cursor only if it has an id.

FORMS
  Parse, don't validate. Check every form value on the server; browser
  checks (maxlength, required, type="email") only help the user while
  typing. Parse each value into a domain type that can only hold valid
  values (Name::parse in domain.rs returns Result<Name, NameError>); usecases
  take only those types, never raw text. A form with more fields parses
  each one. Parsing and its errors belong to the handler (see ERRORS).
  appos::FormErrors<E> collects them by field: errors.keep("name",
  Name::parse(text)) is Some(name), or None and the error kept; the form
  parsed if errors.is_empty(). In the template, {{ errors.message("name") }}
  is that field's message, "" if it has none.
  Input that doesn't pass: page::set_status(422) and tell the user why.
  Don't lose what they typed: on an htmx request set only the parts that
  change, so the inputs keep their text and focus; on a normal request
  send the whole page again with what they typed.

STORAGE
  kv::get(key) -> Option<String>     kv::set(key, value)
  kv::delete(key)
  kv::scan(prefix, after, limit, reverse) -> Vec<(key, value)>
    keys starting with prefix, in key order, at most limit (up to 1000);
    reverse starts from the last key; after = Some(last key of the previous
    page) goes on from there. A scan that returns more than 4 MB of keys
    and values stops the request: page through big values.
  Values are strings; the SDK stores structs as JSON (serde):
    kv::get_json::<T>(key) -> Result<Option<T>, kv::Unreadable>
    kv::set_json(key, &value)
    kv::scan_json::<T>(prefix, after, limit, reverse) -> Vec<(key, T)>
    kv::scan_all_json::<T>(prefix, reverse)  every entry, 100 keys per scan
  Stored data can be anything: another version of the app, a person or a
  bug may have written it. get_json returns kv::Unreadable for a value that
  isn't the JSON of a T (see ERRORS); the scans log and leave out an entry
  they can't read.
  Private to the app, and shared by all its visitors: everyone sees the
  same state. Keys up to 1 KB, values up to 1 MB.
  Needs grants in app.toml: "kv-read" for get and scan, "kv-write" for set
  and delete. An app that only shows data grants only "kv-read".
  An app with "kv-write" says what it keeps, where and why in app.toml's
  [[data]] (appos deploy --help).
  Each request is a transaction. Its writes are applied together when it
  ends, or not at all if it fails; until then only the request itself sees
  them. If another request changed a key this one read with kv::get, this
  one's writes are dropped and it runs again from the start. So reading a
  value and writing it back changed (a counter, "register unless already
  registered") is safe. Scans are not checked.
  Many requests run at once. Requests that write the same key run again
  and wait on each other. So a shared key is fine where a rule needs it
  (seats left, checked and written by each sign-up), but not for what every
  request touches (a page view count). Give each new item its own key
  (prefix/<uuid v7>: unique and sorted by time, see db.rs).
  Each request may spend 100 I/O units. kv::get and kv::scan cost 1, a
  scan of 1000 keys too, so list with one scan, not a get per item.
  kv::set and kv::delete cost 5, so one request writes at most 20 keys.

USERS
  users::current() -> Option<users::User>   who is signed in; None for
    nobody. A User has id (stable, from the sign-in), email, name and
    groups (the sign-in's, and those the platform's policy puts them in).
  Needs the grant "user-read" in app.toml. Data of one person goes in kv
  under a key with their id.

ERRORS
  Four kinds, each handled one way:
  - Input that doesn't parse (a form field, an id in the URL): the handler
    parses with Type::parse and answers. A form: 422 and the message next to
    the field (FORMS). A path: 404 (appos::not_found()), because a broken id
    is as unknown as one nobody has.
  - An outcome the data decides (no such greeting, already registered,
    event full): the usecase returns it in an error enum of its own,
    Result<Greeting, ShowError>, with only the variants that usecase can
    produce. The handler matches every variant by name, without `_`, so a
    new variant doesn't compile until the handler decides what the user
    sees: a 404, a 409 or 422 with a message, another page.
  - Stored data that can't be read: kv::get_json returns kv::Unreadable.
    It is an outcome like the others: the usecase's error enum has
        #[error(transparent)]
        Unreadable(#[from] kv::Unreadable),
    load(id)? returns it before the usecase writes anything, and the
    handler answers appos::unreadable(&e): status 500, a page saying the
    page can't be shown, and the key and why in the log. A list skips (and
    logs) an item it can't read instead, so one bad entry doesn't take the
    page down.
  - A bug: something that can't happen did. Don't return it; panic with
    what broke:
        .expect("why this can't fail")
    The request stops and writes nothing, the user sees "This app is
    unavailable right now", and the terminal shows the message with file
    and line.
  Error enums derive thiserror::Error; #[error("...")] is their text, for
  a user (NameError) or for the log. Code and tests match on variants,
  never on text. kv calls can't fail from the app's side: if the store
  does, the shell stops the request. make check denies unwrap() outside
  tests: use expect("why") instead. println!/eprintln! go to the terminal
  too; log::info and log::warn are meant for it.
  Who may read and write is the platform's to say, not the app's: a
  visitor its policy doesn't let is sent to sign in or shown a page by the
  shell, and the request writes nothing. The app does nothing about it.

STYLES
  The app's design is entirely the app's: any HTML, any modern CSS. Around
  it is only the site's frame (LAYOUT): the shell's has a top bar with the
  menu and a footer, with classes that start with appos-.
  CSS goes into <head> with page::add_header (appos::style(css) wraps it in
  <style>) or into style="..." attributes. The shell serves no files for
  apps and blocks other sites, so use CSS, system fonts, inline SVG and
  data: URLs rather than external stylesheets, fonts or images.

LAYOUT
  The shell frames every page: a header with the brand, the apps' menu and
  sign-in above it, a footer with the apps' "footer" links below it. One
  app on the site may frame it instead, with a header, a footer and a look
  of its own. The shell's frame is there while none does, and for any page
  the layout fails on, so a broken layout doesn't take the site down.
  examples/layout in the AppOS repository frames the site the way the
  shell does: copy it and change its templates.
  Apps put links in the frame's regions in init(). The menu is the region
  "nav" (Module's menu), the others are named by the app's choice; the
  shell's frame shows "footer":
      registry::add_link("footer", "Imprint", "/imprint");
  The layout app holds the grant "layout", and its init() names the
  handler that frames:
      registry::set_layout("layout");
  For every full page (not for htmx updates) the shell starts that handler.
  frame::current() tells it the page: its path and title, the app whose
  page it is, each region with its links (label, href, active: the page is
  this link's or below it) and where to sign in or out. The handler sets
  "header" and "footer" with page::set_html (one may be empty) and may add
  CSS (appos::style); a <title> it adds (appos::title) names the tab
  instead of the page's own. The page goes between them, in <main>. Anything else (another
  name, a status, a redirect, a panic) and the page shows in the shell's
  frame. One app frames the site at a time: a deploy of a second one is
  refused.

LANGUAGES
  A site has languages, its own first (the shell's --languages de,en); a
  page in another is under its tag: /en/events. An app names the ones it
  offers in app.toml, its first first:
      [app]
      languages = ["de", "en"]
  language::current() is the page's ("de"); the shell writes <html lang>.
  Links below req.base keep the language; to another app's page:
      site_url("/sign-up")         // "/en/sign-up" on an English page
  A menu entry or link in another language, right after add_menu/add_link:
      registry::add_label("en", "Plan");
  Texts: the crate appos-text, Fluent files in the .wasm:
      const TEXTS: Catalog = &[("de", include_str!("../locales/de.ftl")),
                               ("en", include_str!("../locales/en.ftl"))];
      let t = Texts::new(TEXTS, &language::current());
  In a template {{ t.text("title") }}, with markup {{ t.html("intro")|safe }}.
  A layout's switch: language::alternates(), the page in each language.

FEATURES
  Instead of a feature flag, an app: what it offers is there while it
  serves, and turning it off or on in the admin screen is the switch. An
  app offers a feature by naming it in app.toml, under [app]:
      features = ["sign-up"]
  Any app asks, while handling a request:
      if features::available("sign-up") { ... }
  It is true while an app that offers it is deployed and turned on. Where
  to link, the app that offers it says, with a link in a region in init():
      registry::add_link("sign-up", "Sign up", "/");
  and the app that shows it gets those links, of the apps that serve only:
      registry::links("sign-up")    // (label, href), none if no app serves
  A feature says that something is there, a region where it is linked:
  ask features::available whether, registry::links where. Names are
  lowercase letters, digits and -.

RULES
  - No JavaScript of your own: the shell's Content Security Policy blocks
    inline scripts and event handlers. htmx is loaded for you.
  - The shell writes <html> and <head>; the app sets the content and adds
    to <head> with page::add_header.
  - Redirects and hx-* URLs must stay on this site.
  - Images, video and audio come from this site, unless app.toml names
    the hosts the app's pages load them from, over https:
      [capabilities]
      media = ["media.example.com"]
    Such a host learns who opens the page; the admin screen lists them.
  - The sandbox has no files, network or environment. Data goes through kv.
  - Using a capability that app.toml doesn't grant makes the shell refuse
    the app.
  - Each request has a budget: 100 I/O units (see STORAGE), fuel (1 billion
    instructions), 64 MB memory and 2 seconds. A request over budget is
    stopped: the user sees "This app is unavailable right now" and the
    terminal shows why. An app that needs more time sets it in app.toml, up
    to 30:
      [limits]
      seconds = 5

GIT
  Keep every app in git, so every working state is saved and can be restored.
  appos doesn't do it for you; right after `appos new`:
      git init -b main && git add -A && git commit -m "New app"
  Then commit every time the app works after a change, Cargo.lock included:
      git add -A && git commit -m "Let users mark tasks as done"
  If the platform keeps app repositories on a git server, `appos new` prints
  the remote to add and push to. See what changed: git status, git diff.
  Undo uncommitted changes: git restore .

LOCAL DEVELOPMENT
  appos dev serves the app at http://127.0.0.1:8080/<app-id>, watches src/,
  templates/, wit/, .cargo/, app.toml, Cargo.toml, Cargo.lock, build.rs,
  rust-toolchain.toml, icon.svg and, for a TypeScript app, package.json,
  package-lock.json and tsconfig.json, for a Zig app build.zig and
  build.zig.zon, for a Java app pom.xml, for a kit api/ and kit.toml, and
  rebuilds and reloads on every change. If a build fails, the last good
  version keeps running.
  The first build downloads crates, so it needs the network and takes a
  while; the app is ready when the shell prints "AppOS shell on ...", and
  again after each rebuild when it prints "loaded <app-id> ...". kv data is
  kept in ./appos-data across restarts; to start fresh, stop appos dev, then
  delete that folder. Stop it with Ctrl-C, or, running in the background,
  with kill and the process id it prints when it starts. Errors
  from the app and the shell are printed to the terminal. If the port is
  taken, appos dev says so before building; pick another with --addr. Run
  one appos dev per app: if it is already running for this app, appos dev
  says where and exits, because the running one picks up every change.
  Nobody is signed in at first: Sign in, in the top bar, signs in the test
  user (test@example.com) or whoever you type, with groups, so an app that
  asks users::current sees someone; Sign out makes you anonymous again.
  There is no policy: anyone may do anything.

TESTING
  cargo test runs the app's unit tests on your machine, without the shell;
  make check also checks formatting and lints.
  In the hello world every file tests its layer at its bottom: the rules,
  the usecases (with fake IO) and the templates.

TYPESCRIPT
  appos new <name> --ts creates the same hello world in TypeScript. It needs
  Node.js 24 or later and zig. The first build runs npm install, which puts
  scriptc, the compiler, into node_modules/. scriptc compiles ahead of time,
  with no JavaScript engine in the app, and appos build turns its output
  into the same kind of WebAssembly component as a Rust app: everything
  else in this guide holds, kv, the limits and the grants included.
  The files that differ from FILES:
  package.json         scriptc, pinned; npm test runs the unit tests
  tsconfig.json        strict TypeScript; imports end in .ts; an import that
                       brings only types says so (import type)
  src/lib.ts           your app: init() and start(); MODULES lists the modules
  src/hello/           a module: routes (index.ts), handlers (web.ts), pages
                       (view.ts), one usecase per file, IO (db.ts), data and
                       rules, including input checks (domain.ts); tests next
                       to each file (domain.test.ts)
  src/appos.ts         the SDK: get/post/register/dispatch, param/query/form,
                       url, html templates, getJson/setJson/scanJson, newId
                       (time-ordered ids for kv keys). `appos sync` replaces
                       it, so keep your own code elsewhere
  src/style.ts         the design, as a string
  bindings/            generated from wit/ by every build, typed:
                       page.setHtml, kv.get, log.info. A function the
                       platform adds to its contract is there after the next
                       build. Don't edit it; it stays out of git
  A kit's WIT arrives typed: records as interfaces, enums as unions of
  strings ("team" | "business"), a result as { ok: true, value } or
  { ok: false, error }, like a usecase's, 64-bit integers as numbers.
  Pages are html templates instead of Askama: html`<p>${name}</p>` escapes
  every value; another template, a list of them, or raw(text) go in as they
  are. A part htmx swaps is a function of its own in view.ts. The request:
  param(req, "id"), query(req, "q"), form(req, "name"), req.htmx,
  url(req, "/tasks"), req.now (RFC 3339 text). An outcome the data decides
  is in the usecase's result, { ok: false, error: "not-found" }, and the
  handler switches on every case; a thrown error is a bug and stops the
  request like a panic (ERRORS). getJson(key) returns { ok: true, value }
  or, for stored text that isn't JSON, Unreadable: { ok: false, error:
  "unreadable", why }. The usecase returns it as it is and the handler
  answers unreadable(result).
  scriptc compiles most of TypeScript, not all of it: the build names what
  it can't compile. The tests run under Node, which can't run parameter
  properties (constructor(readonly x)), enums or namespaces: don't use them.
  make check runs appos build (which type-checks) and npm test.

JAVA
  appos new <name> --java creates the same hello world in Java 21. It needs
  a JDK 21 or later and Maven; the first build downloads TeaVM, the
  compiler, so it needs the network. TeaVM compiles ahead of time to
  WebAssembly with GC, with no JVM and no JavaScript engine in the app, and
  appos build turns its output into the same kind of WebAssembly component
  as a Rust app: everything else in this guide holds, kv, the limits and
  the grants included.
  The files that differ from FILES:
  pom.xml              the build: TeaVM in the profile wasm, which appos build
                       turns on, and JUnit. A library added here is compiled
                       into the app; the build names what TeaVM can't
                       compile (reflection, files, the network)
  src/main/java/app/App.java
                       your app: init() and start(); MODULES lists the modules
  src/main/java/app/hello/
                       a module: routes (Hello.java), handlers (Web.java),
                       pages (View.java), one usecase per file
                       (GreetUsecase.java), IO (Db.java, package-private),
                       data and rules, including input checks (Name.java,
                       Greeting.java)
  src/main/java/app/Appos.java
                       the SDK: get/post/register/dispatch, param/query/form,
                       url, html templates, Json, getJson/setJson/scanJson,
                       newId (time-ordered ids for kv keys). `appos sync`
                       replaces it, so keep your own code elsewhere
  src/main/java/app/Style.java
                       the design, as a string
  src/test/java/       JUnit tests, in the package of the code they test
  bindings/            generated from wit/ by every build: Wit.Page.setHtml,
                       Wit.Kv.get, Wit.Log.info. A function the platform
                       adds to its contract is there after the next build.
                       Don't edit it; it stays out of git
  Pages are html templates instead of Askama: html("<p>{}</p>", name)
  escapes every value; another template, a list of them, or raw(text) go in
  as they are, and text blocks hold the longer ones. A part htmx swaps is a
  method of its own in View.java. The request: param(req, "id"),
  query(req, "q") and form(req, "name") as Optional, req.htmx(),
  url(req, "/tasks"), req.now() (RFC 3339 text). What a visitor typed is
  parsed into a type of its own: Name.parse returns Parsed.Ok or
  Parsed.Invalid. An outcome the data decides is a record of the usecase's
  sealed result (ShowResult.NotFound), and the handler switches on every
  case, so a new case doesn't compile until it is handled; a thrown
  exception is a bug and stops the request like a panic (ERRORS).
  getJson(key, Greeting::fromJson) returns Read.Found, Read.Missing or, for
  stored text that isn't what fromJson expects, Read.Unreadable(why): the
  usecase returns it in its result and the handler answers failed(why).
  A kit's WIT arrives typed: records as Java records, enums as Java enums
  (Wit.Flow.Plan.TEAM), a result as Wit.Result, switched on like a
  usecase's (case Wit.Result.Ok(var draft), case Wit.Result.Err(var why)),
  u64 and s64 as long, option as Optional.
  Each request starts the app fresh, so a call that loads Java's Unicode
  tables pays for it every time: String.strip costs about 1.7 ms,
  String.trim nothing.
  make check runs appos build and mvn test (the tests run on the JVM).

KITS
  A kit is what apps call besides the page, like kv: functions behind
  grants. Platforms bring their own, like a CRM. appos new <name> --kit
  creates one in Rust, compiled to WebAssembly like an app: a function
  apps call, greet, behind the grant <name>-read, and a page at
  /<name> to try it. appos dev, build, sync, deploy, versions, log,
  rollback, off and on work in its directory as in an app's.
  The files that differ from FILES:
  kit.toml             id, name, version, owner, group and the .wasm path,
                       as in app.toml; wit: the files of what it offers;
                       fake: what apps run in its place in appos dev;
                       [grants.<grant>]: what each grant allows (the admin
                       screen shows it) and its functions, as
                       <package>/<interface>#<function>; [capabilities]: the
                       grants it holds itself, the kits it calls; [http]
                       hosts: the only hosts it may fetch from
  api/<name>.wit       what it offers: the package kit:<name>, its
                       interfaces and functions. Once the kit is deployed,
                       appos sync brings it into each app's wit/
  src/lib.rs           the kit: wit_bindgen::generate! with its world, what
                       it imports (registry, page, the kits it calls) and
                       exports (handler, its page; its interfaces), then
                       the functions, the page and the tests
  wit/                 the platform's contract, as in an app, without the
                       kit's own package; appos sync updates it
  Its page is built as an app's: init() adds routes below /<kit-id>,
  start() sets the HTML with page::set_html. To call another kit, add its
  grant to [capabilities] and its interface to the world, like
  import acme:crm/customers@0.1.0;, and run appos sync for its WIT and its
  fake; appos dev runs the kit with the fakes of the kits it calls.
  To call a service, list its host in [http] hosts, add
  import appos:framework/http@0.1.0; to the world and call http::fetch:
  https only (http to localhost), no redirects followed, each fetch as
  much of the request's I/O as a kv write. A call an app waits for only
  reads, so GET there; POST and the rest in its commands and on its page.
  Apps call a kit once it is deployed and they hold its grant: appos sync
  in the app brings its WIT and its fake. A deploy that changes what an app
  uses is refused.
"#;

const HELP_NEW: &str = "appos new <name> [--group <team>] [--ts | --java | --kit]

Creates ./<name> with a working hello world: a route, a menu entry, an Askama
page, an htmx update and state in kv. <name> becomes the app id and its URL
(/<name>): lowercase letters, digits and dashes. With --ts, the same in
TypeScript, compiled with scriptc (appos guide typescript); with --java, in
Java, compiled with TeaVM (appos guide java).

app.toml gets the owner from git (user.name and user.email) and the group
from --group: the team the app belongs to, like \"Marketing\". The admin
screen groups apps by it. A deploy needs both; set them in app.toml. It
also needs [[data]] filled in: what data the app keeps, where and why
(appos deploy --help).

If a platform is current (appos platforms), the app is built against that
platform's contract (wit/); otherwise against the one built into appos, which
is all you need for local development. src/appos.rs (src/appos.ts,
src/main/java/app/Appos.java) is the SDK of this appos; `appos sync`
updates both later.

With --kit, it creates a kit instead (appos guide kits): functions the
platform's apps call, in Rust. <name> becomes the kit id, its WIT package
kit:<name> (api/<name>.wit) and its grant <name>-read; it has a page at
/<name> to try them. owner and group go into kit.toml.
";

const HELP_DEV: &str = "appos dev [--addr 127.0.0.1:8080] [--shell <binary>]

Builds the app in this directory and runs it in a local shell at
http://<addr>/<app-id>. Watches src/, templates/, wit/, .cargo/, app.toml,
Cargo.toml, Cargo.lock, build.rs, rust-toolchain.toml, icon.svg and, for a
TypeScript app, package.json, package-lock.json and tsconfig.json, for a Zig
app build.zig and build.zig.zon, for a Java app pom.xml, for a kit api/ and
kit.toml. File edits, additions and deletions rebuild and reload the app. If
a build fails, the last good version keeps running. kv data is kept in
./appos-data, with each route's last request that worked, for appos review.
Stop with Ctrl-C; in the background, with kill and the process id it prints
when it starts.

Nobody is signed in at first. Sign in, in the top bar, signs in the test
user (test@example.com) or whoever you type, with groups; Sign out makes you
anonymous again. There is no policy: anyone may do anything.

It warns when the SDK (src/appos.rs, src/appos.ts or
src/main/java/app/Appos.java) or wit/ differ from this appos's; `appos
sync` updates them.

An app that calls a platform's kits runs on their fakes: kits in Wasm
with the same functions and made-up data, which appos sync puts into
fakes/ (one folder per kit, with its kit.toml). A fake keeps its data in
appos-data/kits/<kit>. Without fakes/, only appos's own kits are there.

In a kit's directory (kit.toml), it runs the kit the same way: its page at
http://<addr>/<kit-id>, with the fakes of the kits it calls.

--shell runs the app in a platform's binary instead, one built with
appos_shell::Platform::main, with the platform's real kits.
Get their WIT first with appos sync --shell <binary>.

One dev server per app: if one is already running for this app, appos dev
prints its address and exits. If the port is taken by something else, it
says so before building; use --addr.
";

const HELP_REVIEW: &str = "appos review

Builds the app in this directory and writes what appfuzz
(https://appfuzz.dev) needs to review it into ./appos-data/review:
appfuzz.toml, plan.json and the app's wasm. It doesn't run appfuzz; it
prints the command that does:

  cd appos-data/review && appfuzz --human review --plan plan.json

appfuzz runs the app many thousands of times against a simulated shell:
every route, with changed requests and stored data, looking for crashes,
requests over the shell's limits, request or stored text that reaches the
page as markup, and more. Its options (--time: how long it searches) and
its exit code (0: no findings; 1: warnings; 2: failures; 3: the review
could not finish) are its own: appfuzz help review.

The shell writes what appfuzz simulates: what app.toml grants, what each
kv call costs, and the I/O budget, fuel and memory of one request. The
data and the requests come from appos dev: the app's kv in ./appos-data
and, for each route, the last request that worked there. A route not
opened in appos dev gets a request made from its pattern (:name becomes
\"name\"), and review lists it: use the app in appos dev first, so the
review reaches every page.

appfuzz keeps its runs there too: appfuzz --human findings there shows
the findings again. appos review writes its files anew each time. A
platform started with appos-shell --review runs a review on every
deploy itself.

Needs appfuzz 0.9.0 or newer: curl -fsSL https://appfuzz.dev/install.sh | sh
";

const HELP_BUILD: &str = "appos build

Builds the app in this directory (cargo build --release --target
wasm32-wasip2; for a TypeScript app, scriptc and the bindings in
bindings/; for a Zig app, one with a build.zig, zig build --release with
bindings/wit.zig; for a Java app, one with a pom.xml, mvn -P wasm
process-classes, TeaVM, with bindings/appos/wit/Wit.java) and prints where
the .wasm went.
";

const HELP_LOGIN: &str = "appos login <url>

Connects to an AppOS shell's platform API at <url>, saves it (in
~/.config/appos/config.toml, or $APPOS_CONFIG) and makes it the current
platform. Not needed for local development.

A shell with sign-in takes a token: make one on its admin screen at
<url>/admin/token, signed in, and paste it when asked, or pipe it in
(echo \"$TOKEN\" | appos login <url>). It acts as you for 30 days, with
what the shell's policy gives you: admin-read to look, admin-write to
deploy and change, or admin-deploy and admin-off for some apps only.
A token kept from before
is used again while it works.
";

const HELP_LOGOUT: &str = "appos logout

Ends the current platform's token, on the platform and here.
";

const HELP_PLATFORMS: &str = "appos platforms

Lists the platforms appos knows; * marks the current one.
";

const HELP_USE: &str = "appos use <name>

Makes a known platform the current one.
";

const HELP_HOSTS: &str = "appos hosts [--wit]

Shows what the current platform offers: the capabilities an app can be
granted and the apps running there. --wit prints the full contract.
";

const HELP_DEPLOY: &str = "appos deploy [app.zip]

Builds the app in this directory and sends it to the current platform
(see `appos platforms`) as app.zip: app.toml, the .wasm, icon.svg if
there is one and, for a Rust or TypeScript app, deps.json: the packages it
is built with, for `appos audit`. With a file, sends that app.zip instead, as `appos pack`
makes it, so an app built elsewhere (CI, another machine) deploys without
building. The platform checks it as it does at startup and makes it live:
the next request gets the new version, and the data in kv stays. Prints
the version and the app's address. Connect first with `appos login <url>`.

app.toml must name an owner under [app], the person or team to ask about
the app: owner = \"Jane Doe <jane@example.com>\", and the group it belongs
to: group = \"Marketing\". The admin screen shows both with every version
and groups the apps by group.

An app whose grants let it keep data (kv-write, or any kit's grant) must
say what it keeps, where and why, one [[data]] entry for each kind of data,
so the people who answer for the company's data (GDPR) can find it:

  [[data]]
  what = \"Name and email address of each sign-up\"
  where = \"kv\"
  why = \"Hold seats and send the webinar link\"

where is \"kv\" or the kit the app hands the data to. When it keeps nothing
about people, say so in what. Keep the entries true as the app changes: the
admin screen shows them with the app, and the platform lists them for all
apps.

Every version is kept. If the live version keeps failing (5 failed
requests within a minute), the platform rolls back to the version before
it by itself. After that, deploys are stored but not made live until an
admin makes a version live on the admin screen; the CLI prints where. A
platform that reviews deploys (appos-shell --review) makes the version
live when the review passes; appos versions shows how it went.

Before deploying, it tells what happened to the app since you last looked
(here or with `appos versions`): rollbacks, refused deploys, versions an
admin made live, the app turned off or on, and who did it. It warns when
the app's wit/ isn't the platform's contract, or its SDK (src/appos.rs and
the like) isn't the one of this appos; `appos sync` updates both.

In a Wasm kit's directory (kit.toml), it deploys the kit as kit.zip:
kit.toml, kit.wasm, its WIT and its fake. Apps call the new version from
the next request on; a version that changes what an app uses is refused.
`appos versions`, `log`, `rollback`, `off` and `on` work there too.
";

const HELP_PACK: &str = "appos pack [file]

Builds the app in this directory and writes it as one file, app.zip:
app.toml, the .wasm, icon.svg if there is one and, for a Rust or
TypeScript app, deps.json: the packages it is built with, for `appos
audit`. Writes
target/app.zip, or the file given; in a kit's directory, target/kit.zip.
`appos deploy app.zip` sends it to a platform.
`appos deploy` alone builds, packs and sends in one go; pack is for
deploying later or from somewhere else.

The same app gives the same bytes, so the zip of a commit can be compared.
app.toml must name an owner and a group and say what data the app keeps,
as for a deploy (appos deploy --help).
";

const HELP_VERSIONS: &str = "appos versions

Lists the versions of the app in this directory on the current platform,
newest first, one line each: the version, its status and when it was
deployed, with the reason on the next line when there is one.

  live       the one requests go to
  retired    was live; `appos rollback <version>` makes it live again
  failed     rolled back automatically: it kept failing
  refused    never ran: the platform said no at deploy, and why
  waiting    its review runs, or stored after an automatic rollback or
             while deploys are frozen: an admin makes it live

A version is the version from app.toml followed by 32 hex digits from a
hash of all bundle files, including the icon. Every changed bundle is a
new version.

First it tells what happened to the app since you last looked, as
`appos deploy` does: rollbacks, refused deploys, versions an admin made
live, the app turned off or on, and who did it.
";

const HELP_LOG: &str = "appos log [--failures] [--before <n>]

Shows what happened to the app in this directory on the current platform,
newest first, 20 at a time: deploys, refused deploys, rollbacks, limits hit
and the app turned off or on, each with when, the version, how bad and who
did it. An automatic rollback or a limit hit lists the failed requests
behind it with their errors: when the app failed, start there.

  --failures      only refused deploys, automatic rollbacks and limit hits
  --before <n>    the page after this one: the last line says the number

The same as JSON, for scripts: <platform>/_platform/log?app=<app-id>
(also kind, severity, by, from, to, q, before, limit).
";

const HELP_ROLLBACK: &str = "appos rollback [version] [--reason <text>]

Makes an earlier version of the app in this directory live again: the one
given (see `appos versions`), or else the one deployed before the live one.
The data in kv stays as it is.

--reason says why, like --reason \"the new form loses leads\". It is kept
with the rollback in the platform's history, where admins see it.

A version waiting after an automatic rollback goes live only from the admin
screen.
";

const HELP_SWITCH: &str = "appos off [--reason <text>]
appos on [--reason <text>]

`appos off` turns the app in this directory off on the current platform:
every route answers with a page saying it is turned off (status 503), and
nothing of it runs. Its versions and kv data stay; deploys and rollbacks go
on as usual, behind the switch. `appos on` turns it on again.

--reason says why, like --reason \"the form collects too much\". It is kept
in the platform's history, where admins see it.

An app an admin turned off goes back on only from the admin screen.
";

const HELP_AUDIT: &str = "appos audit [--json]

Shows which live apps on the current platform use a package with a known
vulnerability, and who owns them.

`appos deploy` and `appos pack` put deps.json into app.zip: the packages
compiled into the app. For a Rust app, the crates.io crates in its .wasm,
read from Cargo.lock and the crates' Cargo.toml as cargo resolves them: no
dev- or build-dependencies, no proc-macros, only what the features and
wasm32-wasip2 turn on. For a TypeScript app, the npm packages scriptc
compiles into it: those bindings/entry.ts imports, theirs and so on, at
the versions in package-lock.json. A TypeScript file needs
\"verbatimModuleSyntax\": true in the nearest tsconfig.json above it, if
there is one; `appos sync` sets it in the app's. Packages from git, a
tarball or another registry are left out, with a warning; a mirror of the
npm registry goes in APPOS_NPM_MIRRORS (URLs, separated by spaces).

The platform keeps deps.json with the version. appos audit matches the
live versions against the advisories OSV publishes for their ecosystem
(for crates.io: RustSec, GitHub, known malware; for npm: GitHub, known
malware). It downloads them all once a week into ~/.cache/appos and the
ones that changed at most once an hour.

For each app: the package, the advisory, and the versions that fix it. Fix
a crate with `cargo update -p <crate>` (or a newer version in Cargo.toml),
an npm package with `npm update <package>`, and `appos deploy`.
Unmaintained and unsound crates are warnings. Apps without deps.json (Java
and Zig apps, or packed by an older appos) are listed as not checked.

It finds accidents, not intent: an app that means harm doesn't need a
vulnerable package. The sandbox and the grants hold every app either way.

Exits with 1 when a live app uses a package with a known vulnerability, so
CI can run it every day. --json prints the findings as JSON.
";

const HELP_SYNC: &str = "appos sync [--shell <binary>]

Brings the app in this directory up to date with this appos: writes its
SDK as src/appos.rs (src/appos.ts in a TypeScript app,
src/main/java/app/Appos.java in a Java app; a Zig app keeps its own), and
the contract of the current platform (or the one
built into appos, or with --shell that of a platform's binary) into wit/,
removing contract files it doesn't have, and the fakes of the platform's
kits into fakes/, which appos dev runs in their place. In
a TypeScript app it sets \"verbatimModuleSyntax\": true in tsconfig.json,
which deps.json needs (appos audit --help); an import that brings only
types is then `import type`, and the build says where one isn't.
Nothing else changes: change your own code to the new SDK where the build
says so. `git diff` shows what changed.

appos dev and appos deploy warn when the SDK or wit/ differ from what the
app runs against. Keep your own code out of the SDK: sync replaces it.

In a kit's directory (kit.toml) it updates wit/ and fakes/ the same way,
leaving out the kit's own package and its own fake: once the kit is
deployed, the platform's contract has them too, and the kit has its own
in api/. A kit carries no SDK.
";

const HELP_GUIDE: &str = "appos guide [section]

Prints how apps work: routes, the page, htmx, storage, styles, rules.
With a section, only that one: files, lifecycle, request, page, templates,
htmx, forms, storage, users, errors, styles, layout, languages, features,
rules, git, dev, testing, typescript, java, kits.
";

/// A command's help, for `appos <command> --help`.
pub fn command(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        "new" => HELP_NEW,
        "sync" => HELP_SYNC,
        "dev" => HELP_DEV,
        "build" => HELP_BUILD,
        "review" => HELP_REVIEW,
        "guide" => HELP_GUIDE,
        "login" => HELP_LOGIN,
        "logout" => HELP_LOGOUT,
        "platforms" => HELP_PLATFORMS,
        "use" => HELP_USE,
        "hosts" => HELP_HOSTS,
        "deploy" => HELP_DEPLOY,
        "pack" => HELP_PACK,
        "versions" => HELP_VERSIONS,
        "log" => HELP_LOG,
        "rollback" => HELP_ROLLBACK,
        "off" | "on" => HELP_SWITCH,
        "audit" => HELP_AUDIT,
        _ => return None,
    })
}

/// The guide's sections by the name `appos guide <section>` takes, and
/// their headings.
const SECTIONS: &[(&str, &str)] = &[
    ("files", "FILES"),
    ("lifecycle", "LIFECYCLE"),
    ("request", "REQUEST"),
    ("page", "THE PAGE"),
    ("templates", "TEMPLATES"),
    ("htmx", "HTMX"),
    ("forms", "FORMS"),
    ("storage", "STORAGE"),
    ("users", "USERS"),
    ("errors", "ERRORS"),
    ("styles", "STYLES"),
    ("layout", "LAYOUT"),
    ("languages", "LANGUAGES"),
    ("features", "FEATURES"),
    ("rules", "RULES"),
    ("git", "GIT"),
    ("dev", "LOCAL DEVELOPMENT"),
    ("testing", "TESTING"),
    ("typescript", "TYPESCRIPT"),
    ("java", "JAVA"),
    ("kits", "KITS"),
];

/// `appos guide [section]`: all of it, or one section.
pub fn guide(name: Option<&str>) -> anyhow::Result<()> {
    let Some(name) = name else {
        print!("{GUIDE}");
        return Ok(());
    };
    match SECTIONS.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)) {
        Some((_, heading)) => print!("{}", section(GUIDE, heading).unwrap_or_default()),
        None => anyhow::bail!("no section {name:?}; the guide has {}", SECTIONS.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")),
    }
    Ok(())
}

/// A section of the guide: its heading line up to the next heading. A
/// heading starts at the margin with a word in capitals: "TEMPLATES (ASKAMA)".
fn section<'a>(guide: &'a str, heading: &str) -> Option<&'a str> {
    let is_heading =
        |line: &str| line.split_whitespace().next().is_some_and(|w| w.len() > 1 && w.chars().all(|c| c.is_ascii_uppercase())) && !line.starts_with(' ');
    let (mut start, mut end) = (None, guide.len());
    let mut at = 0;
    for line in guide.split_inclusive('\n') {
        let text = line.trim_end();
        if start.is_some() && is_heading(text) {
            end = at;
            break;
        }
        if start.is_none() && (text == heading || text.starts_with(&format!("{heading} ("))) {
            start = Some(at);
        }
        at += line.len();
    }
    Some(&guide[start?..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every section prints on its own, from its heading to the next, and
    /// together they are the whole guide after the intro.
    #[test]
    fn every_guide_section_prints_alone() {
        let mut total = 0;
        for (name, heading) in SECTIONS {
            let text = section(GUIDE, heading).unwrap_or_else(|| panic!("no section {name}"));
            assert!(text.starts_with(heading), "{name}: {text:.40}");
            total += text.len();
        }
        assert_eq!(total, GUIDE.len() - GUIDE.find("\nFILES").unwrap() - 1);
        // RULES in the intro's prose is not the RULES section.
        assert!(section(GUIDE, "RULES").unwrap().starts_with("RULES\n"));
    }

    /// The guide's intro and `appos guide --help` name every section.
    #[test]
    fn the_section_lists_are_complete() {
        for text in [GUIDE.split("\nFILES").next().unwrap(), HELP_GUIDE] {
            let listed = text.split_once("one of ").or(text.split_once("only that one: ")).unwrap().1.split_once(".\n").unwrap().0;
            let listed: Vec<_> = listed.split(',').map(str::trim).collect();
            assert_eq!(listed, SECTIONS.iter().map(|(n, _)| *n).collect::<Vec<_>>());
        }
    }

    /// The guide's numbers are the shell's limits.
    #[test]
    fn the_guide_states_the_shells_limits() {
        use appos_shell::api::limits::*;
        let guide = GUIDE.split_whitespace().collect::<Vec<_>>().join(" ");
        let billions = ["", "1 billion", "2 billion", "3 billion", "4 billion"];
        for said in [
            format!("{IO_BUDGET} I/O units"),
            format!("fuel ({} instructions)", billions[(FUEL / 1_000_000_000) as usize]),
            format!("{} MB memory and {SECONDS} seconds", MEMORY >> 20),
            format!("up to {MAX_SECONDS}:"),
            format!("(up to {MAX_SCAN})"),
            format!("scan of {MAX_SCAN} keys"),
            format!("more than {} MB of keys", MAX_SCAN_BYTES >> 20),
            format!("Keys up to {} KB, values up to {} MB", MAX_KEY >> 10, MAX_VALUE >> 20),
            format!("up to {} KB", MAX_ICON >> 10),
            format!("{IO_BUDGET} I/O units. kv::get"),
        ] {
            assert!(guide.contains(&said), "the guide doesn't say {said:?}");
        }
        assert_eq!(FUEL % 1_000_000_000, 0, "say the fuel in words");
    }

    /// The guide's LOCAL DEVELOPMENT and `appos dev --help` name what
    /// appos dev watches (sources.rs).
    #[test]
    fn the_watch_lists_name_every_watched_source() {
        let dev = section(GUIDE, "LOCAL DEVELOPMENT").unwrap().split_whitespace().collect::<Vec<_>>().join(" ");
        let help = HELP_DEV.split_whitespace().collect::<Vec<_>>().join(" ");
        for watched in crate::sources::WATCHED {
            assert!(dev.contains(watched), "the guide doesn't say appos dev watches {watched}");
            assert!(help.contains(watched), "appos dev --help doesn't say it watches {watched}");
        }
    }
}
