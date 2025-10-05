# ReplyChain Language Specification (Draft)

## 1. Overview
ReplyChain programs resemble comment threads. Each function is a thread headed by `@name`; each executable statement is a reply introduced by `>` and indented to denote nesting depth. Execution flows depth-first, returning the value of the last reply in a block. The language is statically typed, memory safe, and supports asynchronous reply queues, structural typing, ownership with borrowing, and error handling via dedicated `@error` threads.

```
@main
> say "hi"
> if true
    > say "nested reply"
> say "bye"
```

## 2. Lexical Structure
- **Identifiers**: `[A-Za-z_][A-Za-z0-9_]*`. Thread names begin with `@` followed immediately by an identifier (`@main`, `@std.io`).
- **Keywords**: `if`, `else`, `loop`, `each`, `in`, `break`, `continue`, `spill`, `case`, `when`, `spawn`, `await`, `stream`, `guard`, `async`, `detach`, `cancel`, `let`, `mut`, `borrow`, `borrow mut`, `dup`, `tap`, `return`, `oops`, `say`, `match`, `type`, `trait` (set subject to expansion).
- **Literals**: integers, floats, booleans (`true`, `false`), strings (`"..."`), capability literals (`name#mode`), unit `()`, and collection literals (`[a, b]`, `{ key: value }`).
- **Whitespace**: indentation uses spaces (tabs forbidden). Indent width is significant: a deeper reply must indent strictly more spaces than its parent; dedent closes reply blocks.
- **Comments**: `//` to end of line; `/* ... */` for block comments (non-nesting).

## 3. Program Structure
- A source file may define multiple threads. `@main` is the entry point.
- Nested namespaces use reply indentation: `@std
> @io
    > ...` compiles to namespace `std::io`.
- Files default-export top-level threads; cross-file references resolved via `call @module.thread`.

## 4. Statements & Replies
- Each `>` line is a reply; the content after `>` may be an expression, control flow keyword, or declaration.
- Blocks form via indentation. The last reply within a block yields the block value unless terminated early (`return`, `break`).
- `return expr` exits the current thread with `expr`.

## 5. Expressions
- **Calls**: `call @thread args` or `expr(args)` for local lambdas.
- **Pipelines**: `expr -> func` (value pass) and `expr ->> func` (value + original for chaining).
- **Ownership ops**: `dup expr` clones when permitted; `tap expr` creates shared borrow; `borrow expr` produces immutable borrow; `borrow mut expr` produces mutable borrow inside scope.
- **Lambdas**: `\(params) -> expr` (subject to refinement).

## 6. Types
- Static inference with annotations `name: Type` and thread signatures `@foo (arg: Type) -> Return`.
- **Primitives**: `Int`, `Float`, `Bool`, `String`, `Unit`.
- **Composite**: tuples `(A, B)`, records `{ field: Type }`, enums `type Result<T, E> = win(T) | fail(E)`.
- **Generics**: parameters `<T>` on types and threads.
- **Traits**: `@trait Comparable
> requires eq(self, other)` defines interface namespaces; implementations declared via `@impl Trait for Type` threads.
- **Type inference**: Hindley-Milner style with constraints, no runtime casts. Conversions explicit.

## 7. Control Flow
- **Conditional**: `if cond` block with optional `else` or `else if` replies.
- **Loops**: `loop` (infinite) with `break` / `continue`; `each item in collection` iterates; `while cond` sugar from `loop` + guard.
- **Pattern Matching**: `spill expr` followed by `case` replies.
```
> spill response
    > case win(score)
        > say "gg" ->> format score
    > case fail(err) when err.severity > 3
        > raise alert(err)
    > case _
        > say "meh"
```
- Pattern forms: literals, identifiers (binding), tuple/record destructuring, enum constructors. Guarded cases use `when condition`.

## 8. Error Handling & `@error`
- Every thread has paired `@error` handler thread, implicitly declared. Use `oops? expr` to propagate `Result` errors to the handler.
- `@error` is defined like a thread but handles `fail` cases. Example:
```
@fetch
> let response = oops? http.get url
> parse response

@fetch@error
> case fail(err)
    > say warn err.message
    > return default
```
- Explicit error returns via `return fail(err)`; success uses `win(value)` or plain `value` depending on signature.

## 9. Async & Reply Queues
- `spawn @thread args` returns `Task<T>` handle; executing thread enters `guard async` block to ensure structured concurrency.
- `await task` suspends until completion; `oops? await` propagates failure.
- `stream @producer args` yields `Stream<T>`; consumption via `each item in stream` handles asynchronous replies sequentially.
- `cancel task` requests termination; `detach task` transfers lifetime management to caller, disallowed inside `guard async` unless explicitly listed.

## 10. Ownership & Borrowing
- Values move on assignment by default. Borrowing (`borrow`, `borrow mut`, `tap`) creates scoped references tracked by the compiler. No lifetime syntax exposed; borrow validity inferred from reply indentation (scope).
- Mutation requires mutable borrow; `let mut name` introduces owned mutable binding.
- Capability resources (files, sockets) require `guard resource` blocks to enforce cleanup.

## 11. Modules & Imports
- Files declare namespaces via nested `@name` replies.
- `call @module.thread` automatically imports target module if within project scope; external packages declared in manifest (pending design).
- Visibility keywords: `pub` to expose threads/types outside module.

## 12. Standard Library Snapshot
- `@std.core`: primitives, `Option`, `Result`, ownership helpers, formatting (`format`), logging (`say` variants).
- `@std.collections`: `List`, `Map`, persistent data structures.
- `@std.async`: `Task`, `Stream`, scheduling, structured concurrency utilities.
- `@std.io`: file/net capabilities with guard helpers.

## 13. Tooling Expectations
- Compiler CLI `replyc`: `replyc build`, `replyc run`, `replyc test`, `replyc repl`.
- Formatter `replyfmt` enforces indentation, spacing around `>` and keywords.
- Diagnostics present thread context with quoted replies and meme-flavored messages when `--meme` flag set.

## 14. Future Extensions
- Macro system using reply annotations.
- Effect typing integrated with async queues.
- Alternative backends (WASM) via shared IR.

