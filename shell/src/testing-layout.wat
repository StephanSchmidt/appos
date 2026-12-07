;; A test app that frames the site: init registers GET /about (handler
;; "about"), a "footer" link to it and the layout handler "layout". The
;; layout reads frame::current and sets "header" to the framed page's path
;; and "footer" to its title, and adds a style to <head>; "about" sets the
;; page. For the layout tests (layout.rs). The tests make variants by
;; replacing the line marked SET-LAYOUT and leaving out those marked FRAME.
(component
  (type $pairs (list (tuple string string)))
  (type $request (record
    (field "method" string) (field "path" string)
    (field "params" $pairs) (field "query" $pairs) (field "form" $pairs)
    (field "base" string) (field "origin" string) (field "htmx" bool) (field "now" string)))
  (import "appos:framework/registry@0.1.0" (instance $registry
    (export "add-route" (func (param "method" string) (param "path" string) (param "handler" string)))
    (export "add-link" (func (param "region" string) (param "label" string) (param "path" string)))
    (export "set-layout" (func (param "handler" string)))))
  (import "appos:framework/page@0.1.0" (instance $page
    (export "add-header" (func (param "html" string)))
    (export "set-html" (func (param "name" string) (param "html" string)))))
  (import "appos:framework/frame@0.1.0" (instance $frame ;; FRAME
    (type $link-r (record (field "label" string) (field "href" string) (field "active" bool))) ;; FRAME
    (export "link" (type $link (eq $link-r))) ;; FRAME
    (type $region-r (record (field "name" string) (field "links" (list $link)))) ;; FRAME
    (export "region" (type $region (eq $region-r))) ;; FRAME
    (type $framed-r (record ;; FRAME
      (field "path" string) (field "title" string) (field "app" (option string)) ;; FRAME
      (field "regions" (list $region)) (field "sign-in" (option string)) (field "sign-out" (option string)))) ;; FRAME
    (export "framed" (type $framed (eq $framed-r))) ;; FRAME
    (export "current" (func (result $framed))))) ;; FRAME
  (alias export $registry "add-route" (func $route))
  (alias export $registry "add-link" (func $link))
  (alias export $registry "set-layout" (func $layout))
  (alias export $page "add-header" (func $head))
  (alias export $page "set-html" (func $html))
  (alias export $frame "current" (func $current)) ;; FRAME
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
  (core func $link (canon lower (func $link) (memory $memory)))
  (core func $layout (canon lower (func $layout) (memory $memory)))
  (core func $head (canon lower (func $head) (memory $memory)))
  (core func $html (canon lower (func $html) (memory $memory)))
  (core func $current (canon lower (func $current) (memory $memory) (realloc $realloc))) ;; FRAME
  (core module $app
    (import "storage" "memory" (memory 2))
    (import "host" "route" (func $route (param i32 i32 i32 i32 i32 i32)))
    (import "host" "link" (func $link (param i32 i32 i32 i32 i32 i32)))
    (import "host" "layout" (func $layout (param i32 i32)))
    (import "host" "head" (func $head (param i32 i32)))
    (import "host" "html" (func $html (param i32 i32 i32 i32)))
    ;; framed comes back at the pointer: path at 0, title at 8 (each
    ;; pointer and length), then app, regions, sign-in and sign-out.
    (import "host" "current" (func $current (param i32))) ;; FRAME
    ;; "GET" 0, "/about" 3, "about" 9, "footer" 14, "Impressum" 20,
    ;; "layout" 29, "header" 35, "page" 41, "<style>l</style>" 45
    (data (i32.const 0) "GET/aboutaboutfooterImpressumlayoutheaderpage<style>l</style>")
    (func (export "init")
      i32.const 0 i32.const 3 i32.const 3 i32.const 6 i32.const 9 i32.const 5 call $route
      i32.const 14 i32.const 6 i32.const 20 i32.const 9 i32.const 3 i32.const 6 call $link
      i32.const 29 i32.const 6 call $layout ;; SET-LAYOUT
    )
    ;; The handler's name is at the pointer: "layout" is 6 long, "about" 5.
    (func (export "start") (param $args i32)
      local.get $args i32.load offset=4 i32.const 6 i32.eq
      if
        i32.const 512 call $current ;; FRAME
        i32.const 35 i32.const 6 i32.const 512 i32.load i32.const 512 i32.load offset=4 call $html
        i32.const 14 i32.const 6 i32.const 512 i32.load offset=8 i32.const 512 i32.load offset=12 call $html
        i32.const 45 i32.const 16 call $head
      else
        i32.const 41 i32.const 4 i32.const 9 i32.const 5 call $html
      end))
  (core instance $app (instantiate $app
    (with "storage" (instance $storage))
    (with "host" (instance
      (export "route" (func $route)) (export "link" (func $link)) (export "layout" (func $layout))
      (export "head" (func $head)) (export "html" (func $html))
      (export "current" (func $current)) ;; FRAME
    ))))
  (func $init (canon lift (core func $app "init")))
  (func $start (param "handler" string) (param "req" $request)
    (canon lift (core func $app "start") (memory $memory) (realloc $realloc)))
  (instance $handler
    (export "request" (type $request))
    (export "init" (func $init)) (export "start" (func $start)))
  (export "appos:framework/handler@0.1.0" (instance $handler)))
