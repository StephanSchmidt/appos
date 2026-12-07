;; A test app that asks what the site offers: init registers GET / (handler
;; "ask") and, on the line marked OFFER, a link "Join" in the region
;; "sign-up". "ask" sets the page to AVAILABLE or MISSING, as
;; features::available("sign-up") says, and adds the href of the first link
;; registry::links("sign-up") gives to <head>. For the features tests
;; (web.rs); testing.rs leaves out the OFFER line for an app that only asks.
(component
  (type $pairs (list (tuple string string)))
  (type $request (record
    (field "method" string) (field "path" string)
    (field "params" $pairs) (field "query" $pairs) (field "form" $pairs)
    (field "base" string) (field "origin" string) (field "htmx" bool) (field "now" string)))
  (import "appos:framework/registry@0.1.0" (instance $registry
    (type $link-r (record (field "label" string) (field "href" string)))
    (export "link" (type $link (eq $link-r)))
    (export "add-route" (func (param "method" string) (param "path" string) (param "handler" string)))
    (export "add-link" (func (param "region" string) (param "label" string) (param "path" string)))
    (export "links" (func (param "region" string) (result (list $link))))))
  (import "appos:framework/features@0.1.0" (instance $features
    (export "available" (func (param "name" string) (result bool)))))
  (import "appos:framework/page@0.1.0" (instance $page
    (export "add-header" (func (param "html" string)))
    (export "set-html" (func (param "name" string) (param "html" string)))))
  (alias export $registry "add-route" (func $route))
  (alias export $registry "add-link" (func $link))
  (alias export $registry "links" (func $links))
  (alias export $features "available" (func $available))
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
  (core func $link (canon lower (func $link) (memory $memory)))
  (core func $links (canon lower (func $links) (memory $memory) (realloc $realloc)))
  (core func $available (canon lower (func $available) (memory $memory)))
  (core func $head (canon lower (func $head) (memory $memory)))
  (core func $html (canon lower (func $html) (memory $memory)))
  (core module $app
    (import "storage" "memory" (memory 2))
    (import "host" "route" (func $route (param i32 i32 i32 i32 i32 i32)))
    (import "host" "link" (func $link (param i32 i32 i32 i32 i32 i32)))
    ;; The list comes back at the pointer: its elements' pointer and count.
    (import "host" "links" (func $links (param i32 i32 i32)))
    (import "host" "available" (func $available (param i32 i32) (result i32)))
    (import "host" "head" (func $head (param i32 i32)))
    (import "host" "html" (func $html (param i32 i32 i32 i32)))
    ;; "GET" 0, "/" 3, "ask" 4, "sign-up" 7, "Join" 14, "page" 18,
    ;; "AVAILABLE" 22, "MISSING" 31
    (data (i32.const 0) "GET/asksign-upJoinpageAVAILABLEMISSING")
    (func (export "init")
      i32.const 0 i32.const 3 i32.const 3 i32.const 1 i32.const 4 i32.const 3 call $route
      i32.const 7 i32.const 7 i32.const 14 i32.const 4 i32.const 3 i32.const 1 call $link ;; OFFER
    )
    (func (export "start") (param $args i32)
      i32.const 7 i32.const 7 call $available
      if
        i32.const 18 i32.const 4 i32.const 22 i32.const 9 call $html
      else
        i32.const 18 i32.const 4 i32.const 31 i32.const 7 call $html
      end
      i32.const 7 i32.const 7 i32.const 512 call $links
      i32.const 512 i32.load offset=4
      if
        ;; A link is its label (pointer, length), then its href.
        i32.const 512 i32.load i32.load offset=8
        i32.const 512 i32.load i32.load offset=12
        call $head
      end))
  (core instance $app (instantiate $app
    (with "storage" (instance $storage))
    (with "host" (instance
      (export "route" (func $route)) (export "link" (func $link)) (export "links" (func $links))
      (export "available" (func $available)) (export "head" (func $head)) (export "html" (func $html))))))
  (func $init (canon lift (core func $app "init")))
  (func $start (param "handler" string) (param "req" $request)
    (canon lift (core func $app "start") (memory $memory) (realloc $realloc)))
  (instance $handler
    (export "request" (type $request))
    (export "init" (func $init)) (export "start" (func $start)))
  (export "appos:framework/handler@0.1.0" (instance $handler)))
