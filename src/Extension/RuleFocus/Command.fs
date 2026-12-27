// # Command
//
// The rule focus of an activation: the commands that set and clear it, where it is kept between sessions,
// and the status bar entry that says the editor is showing only some rules. Model.fs decides what a focus is.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.RuleFocus.Command

open System.Threading.Tasks

open Fable.Core.JsInterop

open Energy.Extension.RuleFocus.Model
open Energy.Extension.Vscode.Host
open Energy.Extension.Vscode.Prompt
open Energy.Extension.Vscode.Session

/// The focus of an activation, and who is told when it changes.
type FocusState =
    {
        mutable Focus: Focus
        mutable Listeners: (unit -> unit) list
        /// The status bar entry, in sight only while the focus is narrowed.
        Status: obj
    }

/// The key the focus is kept by in the workspace's state, and the context key the manifest's menus read.
///
/// decision: the focus is kept in the workspace's state and not in the settings. It is a way of looking
/// at the findings for a while, so it must not reach `settings.json`, a colleague, or the command line.
let private focusKey = "energyStateAnalyzer.ruleFocus"

/// The command that asks which rules to show.
let private focusCommand = "energy-state-analyzer.focusRules"

/// The command that shows every rule again.
let private clearCommand = "energy-state-analyzer.clearRuleFocus"

/// Call `changed` whenever the focus becomes another.
let onFocusChanged (state: FocusState) (changed: unit -> unit) : unit =
    state.Listeners <- state.Listeners @ [ changed ]

/// Tell the menus and the status bar what the focus is.
///
/// decision: a narrowed focus is named in the status bar, where it is in sight with the side bar closed. An
/// editor that silently shows fewer findings is indistinguishable from cleaner code.
let private announce (state: FocusState) : unit =
    setContext commands focusKey (isNarrowed state.Focus)

    if isNarrowed state.Focus then
        let rules = describe state.Focus

        showStatus
            state.Status
            {
                Text = "$(filter) Energy: " + rules
                Tooltip = $"Energy State Analyzer shows only the findings of: %s{rules}. Select to change the focus."
            }
    else
        hideStatus state.Status

/// Make a focus the current one, keep it for the next session, and tell everyone who listens.
let private focusNow (context: obj) (state: FocusState) (focus: Focus) : unit =
    if focus <> state.Focus then
        state.Focus <- focus
        updateWorkspaceState context focusKey (storedNames focus |> List.toArray)
        announce state
        state.Listeners |> List.iter (fun changed -> changed ())

/// Ask which rules to show. Dismissing the question leaves the focus as it is.
let private choose (context: obj) (state: FocusState) : Task<unit> =
    task {
        let offered =
            choicesOf state.Focus
            |> List.map (fun choice ->
                createObj
                    [
                        "label" ==> choice.Name
                        "description" ==> choice.RuleId
                        "picked" ==> choice.Picked
                    ])
            |> List.toArray

        let! picked =
            pickMany
                window
                offered
                {
                    Title = "Focus on Rules"
                    Placeholder = "Choose the rules to show findings of. Choose none to show all."
                }

        picked
        |> Option.iter (fun chosen ->
            chosen
            |> Array.toList
            |> List.map (fun item -> string<obj> item?label)
            |> ofStoredNames
            |> focusNow context state)
    }

/// Read the focus kept for the workspace, register its commands, and return it for those who show findings.
let register (context: obj) : FocusState =
    let state =
        {
            Focus = workspaceState context focusKey |> Array.toList |> ofStoredNames
            Listeners = []
            Status = createStatusEntry window focusCommand
        }

    addSubscription context state.Status
    announce state

    registerAsyncCommand commands focusCommand (fun () -> choose context state)
    |> addSubscription context

    registerCommand commands clearCommand (fun () -> focusNow context state allRules)
    |> addSubscription context

    state
