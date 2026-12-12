pub(super) fn component() -> Vec<u8> {
    wat::parse_str(
        r#"
        (component
          (core module $m (func (export "activate")) (func (export "deactivate")))
          (core instance $i (instantiate $m))
          (func (export "activate") (canon lift (core func $i "activate")))
          (func (export "deactivate") (canon lift (core func $i "deactivate"))))
    "#,
    )
    .unwrap()
}

pub(super) fn dispatch_component() -> Vec<u8> {
    wat::parse_str(
        r#"
        (component
          (core module $m
            (memory (export "memory") 1)
            (global $heap (mut i32) (i32.const 128))
            (data (i32.const 0) "\00\00\00\00\10\00\00\00\02\00\00\00")
            (func (export "activate"))
            (func (export "deactivate"))
            (func (export "realloc") (param i32 i32 i32 i32) (result i32)
              (local $address i32)
              (local.set $address (global.get $heap))
              (global.set $heap (i32.add (global.get $heap) (local.get 3)))
              (local.get $address))
            (func (export "dispatch") (param i32 i32 i32 i32 i32 i32 i32 i32) (result i32)
              (i32.store (i32.const 4) (local.get 4))
              (i32.store (i32.const 8) (local.get 5))
              (i32.const 0)))
          (core instance $i (instantiate $m))
          (func (export "activate") (canon lift (core func $i "activate")))
          (func (export "deactivate") (canon lift (core func $i "deactivate")))
          (func (export "dispatch")
            (param "operation" string) (param "payload" string)
            (param "session" string) (param "workspace" string)
            (result (result string (error string)))
            (canon lift (core func $i "dispatch")
              (memory (core memory $i "memory")) (realloc (core func $i "realloc")))))
        "#,
    )
    .unwrap()
}
