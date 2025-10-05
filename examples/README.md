# Examples

Quick samples you can parse, run, or emit LLVM for using the `replyc` CLI. From the repo root:

- Parse: `cargo run -p replyc -- parse <file>`
- Run: `cargo run -p replyc -- run <file>`
- LLVM IR: `cargo run -p replyc -- llvm <file>`

Notes
- The runner currently prints `say` text and some raw heads; control flow is minimal.
- The LLVM emitter lowers only top-level `say` statements in `@main` to `puts` calls.

## hello.rc
- Path: `examples/hello.rc`
- Description: Single thread printing a greeting.
- Expected run output:
  - Hello, ReplyChain!

## if_else.rc
- Path: `examples/if_else.rc`
- Description: Simple `if`/`else`; condition is `true`.
- Expected run output:
  - then

## else_if.rc
- Path: `examples/else_if.rc`
- Description: `else if` chain; non-empty identifier is truthy, so first branch prints.
- Expected run output:
  - A

## while.rc
- Path: `examples/while.rc`
- Description: Demonstrates `while`; current runner executes body once if condition is truthy.
- Expected run output:
  - tick

## nested_thread.rc
- Path: `examples/nested_thread.rc`
- Description: Nested thread under `@std`; runner ignores nested threads for now.
- Expected run output:
  - done

## signature.rc
- Path: `examples/signature.rc`
- Description: Shows a signature and a `call @greet` placeholder; runner prints raw head for unknown statements.
- Expected run output:
  - starting
  - call @greet
  - done

