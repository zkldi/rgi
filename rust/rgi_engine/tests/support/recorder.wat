;; Record the callback sequence as a JSON string. Ticks write '@', 'A', ...
;; from -1ms, events write 'a' + payload. Stop on the first tick at 3ms.
(module
    (memory (export "memory") 1)
    (global $cursor (mut i32) (i32.const 1))
    (global $result (mut i64) (i64.const 0))
    (data (i32.const 0) "\"")
    (func $append (param $byte i32)
        (i32.store8 (global.get $cursor) (local.get $byte))
        (global.set $cursor (i32.add (global.get $cursor) (i32.const 1))))
    (func (export "reserve_input") (param i32) (result i32) (i32.const 1024))
    (func (export "setup") (param i32 i32) (result i32) (i32.const 0))
    (func (export "on_tick") (param $t i64) (result i32)
        (call $append (i32.add (i32.const 65) (i32.wrap_i64 (i64.div_s (local.get $t) (i64.const 1000)))))
        (if (i64.eq (local.get $t) (i64.const 3000)) (then
            (call $append (i32.const 34))
            (global.set $result (i64.shl (i64.extend_i32_u (global.get $cursor)) (i64.const 32)))
            (return (i32.const 1))))
        (i32.const 0))
    (func (export "on_event") (param $t i64) (result i32)
        (call $append (i32.add (i32.const 97) (i32.load8_u (i32.const 1024))))
        (i32.const 0))
    (func (export "result") (result i64) (global.get $result))
)
