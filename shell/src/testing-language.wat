;; A test app in German and English: init registers GET / (handler "say")
;; and the menu entry "Hello", "Hallo" in German. "say" sets the page to its
;; language (language::current) and adds to <head> the prefix, if there is
;; one, and the href of the page's second alternate. For the language tests
;; (web.rs).
(component
  (type $pairs (list (tuple string string)))
  (type $request (record
    (field "method" string) (field "path" string)
    (field "params" $pairs) (field "query" $pairs) (field "form" $pairs)
    (field "base" string) (field "origin" string) (field "htmx" bool) (field "now" string)))
  (import "appos:framework/registry@0.1.0" (instance $registry
    (export "add-route" (func (param "method" string) (param "path" string) (param "handler" string)))
    (export "add-menu" (func (param "label" string) (param "path" string)))
    (export "add-label" (func (param "lang" string) (param "label" string)))))
  (import "appos:framework/language@0.1.0" (instance $language
    (type $alternate-r (record (field "lang" string) (field "href" string)))
    (export "alternate" (type $alternate (eq $alternate-r)))
    (export "current" (func (result string)))
    (export "prefix" (func (result string)))
    (export "alternates" (func (result (list $alternate))))))
  (import "appos:framework/page@0.1.0" (instance $page
    (export "add-header" (func (param "html" string)))
    (export "set-html" (func (param "name" string) (param "html" string)))))
  (alias export $registry "add-route" (func $route))
  (alias export $registry "add-menu" (func $menu))
  (alias export $registry "add-label" (func $label))
  (alias export $language "current" (func $current))
  (alias export $language "prefix" (func $prefix))
  (alias export $language "alternates" (func $alternates))
  (alias export $page "add-header" (func $head))
  (alias export $page "set-html" (func $html))
  (core module $storage
    (memory (export "memory") 2)
    (global $heap (mut i32) (i32.const 1024))
    (func (export "realloc") (param i32 i32) (param $align i32) (param $size i32) (result i32)
      (local $ptr i32)
      global.get $heap
      local.get $align i32.const 1 i32.sub i32.add
      i32.const 0 local.get $align i32.sub i32.and
      local.tee $ptr local.get $size i32.add global.set $heap
      local.get $ptr))
  (core instance $storage (instantiate $storage))
  (alias core export $storage "memory" (core memory $memory))
  (alias core export $storage "realloc" (core func $realloc))
  (core func $route (canon lower (func $route) (memory $memory)))
  (core func $menu (canon lower (func $menu) (memory $memory)))
  (core func $label (canon lower (func $label) (memory $memory)))
  (core func $current (canon lower (func $current) (memory $memory) (realloc $realloc)))
  (core func $prefix (canon lower (func $prefix) (memory $memory) (realloc $realloc)))
  (core func $alternates (canon lower (func $alternates) (memory $memory) (realloc $realloc)))
  (core func $head (canon lower (func $head) (memory $memory)))
  (core func $html (canon lower (func $html) (memory $memory)))
  (core module $app
    (import "storage" "memory" (memory 2))
    (import "host" "route" (func $route (param i32 i32 i32 i32 i32 i32)))
    (import "host" "menu" (func $menu (param i32 i32 i32 i32)))
    (import "host" "label" (func $label (param i32 i32 i32 i32)))
    ;; A string or list comes back at the pointer: its pointer and length.
    (import "host" "current" (func $current (param i32)))
    (import "host" "prefix" (func $prefix (param i32)))
    (import "host" "alternates" (func $alternates (param i32)))
    (import "host" "head" (func $head (param i32 i32)))
    (import "host" "html" (func $html (param i32 i32 i32 i32)))
    ;; "GET" 0, "/" 3, "say" 4, "Hello" 7, "de" 12, "Hallo" 14, "page" 19
    (data (i32.const 0) "GET/sayHellodeHallopage")
    (func (export "init")
      i32.const 0 i32.const 3 i32.const 3 i32.const 1 i32.const 4 i32.const 3 call $route
      i32.const 7 i32.const 5 i32.const 3 i32.const 1 call $menu
      i32.const 12 i32.const 2 i32.const 14 i32.const 5 call $label)
    (func (export "start") (param $args i32)
      i32.const 600 call $current
      i32.const 19 i32.const 4 i32.const 600 i32.load i32.const 600 i32.load offset=4 call $html
      i32.const 608 call $prefix
      i32.const 608 i32.load offset=4
      if
        i32.const 608 i32.load i32.const 608 i32.load offset=4 call $head
      end
      i32.const 616 call $alternates
      i32.const 616 i32.load offset=4 i32.const 2 i32.ge_u
      if
        ;; An alternate is its lang (pointer, length), then its href: the
        ;; second's href is 24 bytes into the list.
        i32.const 616 i32.load i32.load offset=24
        i32.const 616 i32.load i32.load offset=28
        call $head
      end))
  (core instance $app (instantiate $app
    (with "storage" (instance $storage))
    (with "host" (instance
      (export "route" (func $route)) (export "menu" (func $menu)) (export "label" (func $label))
      (export "current" (func $current)) (export "prefix" (func $prefix)) (export "alternates" (func $alternates))
      (export "head" (func $head)) (export "html" (func $html))))))
  (func $init (canon lift (core func $app "init")))
  (func $start (param "handler" string) (param "req" $request)
    (canon lift (core func $app "start") (memory $memory) (realloc $realloc)))
  (instance $handler
    (export "request" (type $request))
    (export "init" (func $init)) (export "start" (func $start)))
  (export "appos:framework/handler@0.1.0" (instance $handler)))
