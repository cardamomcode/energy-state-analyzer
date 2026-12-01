// # Debounce
//
// Typing produces a document-change event per keystroke, and analyzing on each one repeats work whose
// result is replaced before anyone reads it. A debouncer holds at most one pending action: every new
// request cancels the previous one and restarts the wait, so the action runs once after the input goes
// quiet. Timer operations are injected, which keeps the behavior testable without real time.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Extension.Debounce

open Fable.Core

/// The two timer operations a debouncer needs. Schedule returns an opaque handle that Cancel accepts.
type Timers =
    {
        Schedule: int -> (unit -> unit) -> obj
        Cancel: obj -> unit
    }

/// One debounced action's pending timer, owned by whoever owns the action's lifetime.
///
/// invariant: Pending is Some exactly while a scheduled action has neither run nor been cancelled.
type Debouncer = { mutable Pending: obj option }

[<Emit("setTimeout($1, $0)")>]
let private setTimeout (delayMilliseconds: int) (action: unit -> unit) : obj = nativeOnly

[<Emit("clearTimeout($0)")>]
let private clearTimeout (handle: obj) : unit = nativeOnly

/// The JavaScript host's timers.
let hostTimers =
    {
        Schedule = setTimeout
        Cancel = clearTimeout
    }

/// Create a debouncer with nothing pending.
let createDebouncer () : Debouncer = { Pending = None }

/// Cancel the pending action, if any, so it never runs.
let cancelPending (timers: Timers) (debouncer: Debouncer) : unit =
    debouncer.Pending |> Option.iter timers.Cancel
    debouncer.Pending <- None

/// Replace any pending action with this one, to run once after the delay unless replaced or cancelled
/// first.
let schedule (timers: Timers) (delayMilliseconds: int) (debouncer: Debouncer) (action: unit -> unit) : unit =
    cancelPending timers debouncer

    debouncer.Pending <-
        Some(
            timers.Schedule delayMilliseconds (fun () ->
                debouncer.Pending <- None
                action ())
        )
