// # DebounceTests
//
// The editor analyzes once after typing pauses. These cases drive the debouncer with recorded timers, so
// no real time passes: they pin that a burst of requests runs the action once, that the last request
// wins, and that cancelling leaves nothing to run.
//
// Reading path: [Source guide](../docs/source-guide.md).

module Energy.Tests.DebounceTests

open System.Collections.Generic
open Scriptorium.Nib.Assertion
open type Scriptorium.Quill.Test

open Energy.Extension.Debounce

/// Recorded timers: scheduled callbacks are kept by handle until fired or cancelled.
type private FakeClock =
    {
        Scheduled: Dictionary<int, int * (unit -> unit)>
        mutable NextHandle: int
    }

let private createClock () =
    {
        Scheduled = Dictionary()
        NextHandle = 0
    }

let private timersOf (clock: FakeClock) : Timers =
    {
        Schedule =
            fun delay action ->
                clock.NextHandle <- clock.NextHandle + 1
                clock.Scheduled.Add(clock.NextHandle, (delay, action))
                box clock.NextHandle
        Cancel = fun handle -> clock.Scheduled.Remove(unbox<int> handle) |> ignore
    }

/// Fire every callback still scheduled, as if all delays had elapsed.
let private elapse (clock: FakeClock) =
    let due = clock.Scheduled.Values |> Seq.map snd |> Seq.toList
    clock.Scheduled.Clear()
    due |> List.iter (fun action -> action ())

let tests =
    testList (
        "Editor debounce",
        [
            test (
                "a burst of requests runs only the last action, once",
                fun _ ->
                    let clock = createClock ()
                    let timers = timersOf clock
                    let debouncer = createDebouncer ()
                    let runs = List<string>()

                    for keystroke in [ "a"; "ab"; "abc" ] do
                        schedule timers 250 debouncer (fun () -> runs.Add keystroke)

                    assertThat clock.Scheduled.Count (isEqualTo 1)
                    assertThat runs.Count (isEqualTo 0)

                    elapse clock
                    assertThat (List.ofSeq runs) (isEqualTo [ "abc" ])
            )
            test (
                "the action waits for the requested delay",
                fun _ ->
                    let clock = createClock ()
                    let debouncer = createDebouncer ()
                    schedule (timersOf clock) 250 debouncer ignore

                    assertThat (clock.Scheduled.Values |> Seq.map fst |> Seq.toList) (isEqualTo [ 250 ])
            )
            test (
                "nothing is pending after the action runs, and a later request schedules again",
                fun _ ->
                    let clock = createClock ()
                    let timers = timersOf clock
                    let debouncer = createDebouncer ()
                    let mutable runs = 0

                    schedule timers 250 debouncer (fun () -> runs <- runs + 1)
                    elapse clock
                    assertThat debouncer.Pending.IsNone isTrue

                    schedule timers 250 debouncer (fun () -> runs <- runs + 1)
                    elapse clock
                    assertThat runs (isEqualTo 2)
            )
            test (
                "cancelling leaves nothing to run and is safe when nothing is pending",
                fun _ ->
                    let clock = createClock ()
                    let timers = timersOf clock
                    let debouncer = createDebouncer ()
                    let mutable runs = 0

                    cancelPending timers debouncer
                    schedule timers 250 debouncer (fun () -> runs <- runs + 1)
                    cancelPending timers debouncer

                    assertThat clock.Scheduled.Count (isEqualTo 0)
                    assertThat debouncer.Pending.IsNone isTrue

                    elapse clock
                    assertThat runs (isEqualTo 0)
            )
        ]
    )
