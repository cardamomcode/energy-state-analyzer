// # Extension
//
// The extension composition root owns activation state, parser caches, presentation handles, commands, and
// event registrations. Activation initializes the runtime and requests analysis; editor/configuration
// events refresh the active document. After grammar awaits, identity checks discard results for a
// different document or activation. Deactivation disposes presentation resources and clears state without
// canceling pending loads.
//
// Reading path: [Source guide](../../docs/source-guide.md).

module Energy.Extension.Extension

// decision: the composition root owns lifecycle, decorations, diagnostics, commands and every event
// subscription.
//
// Owning all of them means opening all Extension and Vscode bindings, so the import-breadth finding
// is suppressed for this file.
//esa-ignore: coherence
open System.Collections.Generic
open System.Threading.Tasks

open Fable.Core

open Energy.Core.AnalysisError
open Energy.Extension.Analysis
open Energy.Extension.Configuration
open Energy.Extension.Decorations
open Energy.Extension.Diagnostics
open Energy.Extension.Grammar
open Energy.Extension.RuleFocus.Command
open Energy.Extension.RuleFocus.Model
open Energy.Extension.Vscode.Diagnostics
open Energy.Extension.Vscode.Document
open Energy.Extension.Vscode.Host
open Energy.Extension.Vscode.Identity
open Energy.Extension.Vscode.Workspace

/// Composition root: owns lifecycle state and event wiring only. Detection and presentation stay
/// in their domain modules, and the grammar caches are reset for every activation.

type private ExtensionState =
    {
        Grammar: GrammarContext
        Diagnostics: obj
        mutable Decorations: DecorationSet
        // The last analysis failure shown as a notification; analysis re-runs on every edit, so an
        // unchanged failure must not notify again.
        mutable NotifiedFailure: string option
        // The analysis waiting for typing to pause in the active document.
        EditDebounce: Debounce.Debouncer
        // The rules whose findings are shown.
        RuleFocus: FocusState
    }

/// Current activation's grammar caches, diagnostics collection, and replaceable decoration handles; None
/// means analysis has no active owner.
let mutable private state: ExtensionState option = None

/// Extension-host console used for lifecycle and analysis diagnostics.
let console = JS.console

/// Remove an editor's decorations and its document's diagnostics when analysis is ignored or unsupported.
let private clearIgnored editor current =
    let document = editorDocument editor
    applyDecorations editor current.Decorations []
    deleteDiagnostics current.Diagnostics (documentUri document)

/// Unwrap an analysis outcome for presentation, clearing findings on failure and notifying the user
/// once per distinct failure.
///
/// decision: a failed analysis, such as an invalid `.esaconfig.json`, shows a notification. An editor
/// that only logs the failure and paints nothing is indistinguishable from an editor showing clean code.
let private violationsOrNotify current outcome =
    match outcome with
    | Ok violations ->
        current.NotifiedFailure <- None
        violations
    | Error analysisError ->
        let message = analysisErrorMessage analysisError

        if current.NotifiedFailure <> Some message then
            current.NotifiedFailure <- Some message
            showErrorMessage window ("Energy State Analyzer: " + message)

        []

/// Check object identity against the active editor's document after asynchronous work; no active editor
/// returns false.
let private isCurrentDocument document =
    match activeTextEditor window with
    | null -> false
    | editor -> sameObject (editorDocument editor) document

/// Show the outcome of loading a document's language and analyzing it, unless the editor moved on
/// while the language was loading.
///
/// invariant: nothing is written when the document is no longer the active one, or when the
/// extension state was replaced in the meantime.
/// decision: the decorations and the Problems panel show the findings of the rule focus alone. The SARIF
/// export is a report and keeps every rule.
let private present (current: ExtensionState) editor loaded =
    let document = editorDocument editor

    match loaded with
    | _ when
        not (isCurrentDocument document)
        || not (state |> Option.exists (fun active -> sameObject active current))
        ->
        ()
    | Error analysisError ->
        console.error ("Error loading analysis module:", analysisErrorMessage analysisError)
        applyDecorations editor current.Decorations []
        updateProblemsPanel current.Diagnostics document []
    | Ok None ->
        console.log ("⚠️ Unsupported language: " + documentLanguageId document)
        clearIgnored editor current
    | Ok(Some(loaded: Energy.Extension.LoadedLanguage.LoadedLanguage)) ->
        console.log ("📄 Analyzing " + loaded.ModuleName + " file: " + documentFileName document)
        let violations = analyzeDocument loaded document |> violationsOrNotify current
        console.log ("🔍 Found " + string<int> violations.Length + " energy violations")
        let shown = focused current.RuleFocus.Focus violations
        applyDecorations editor current.Decorations shown
        updateProblemsPanel current.Diagnostics document shown

/// Analyze the active editor, re-reading it after grammar loads to avoid writing onto a tab switched during the await.
///
/// decision: re-reads the active editor after grammar loading because users can change tabs while
/// the promise is pending; decorations must never be written onto the newly active document.
let private analyzeActiveEditor () : Task<unit> =
    task {
        console.log ("🔍 Analyzing active editor...")

        match state, activeTextEditor window with
        | _, null -> console.log ("❌ No active editor found")
        | None, _ -> ()
        | Some current, editor ->
            let document = editorDocument editor

            match isDocumentIgnored document with
            | Error analysisError ->
                // decision: an `.esaignore` that cannot be read is told to the user like any failed
                // analysis, and the document shows nothing until the file is corrected.
                violationsOrNotify current (Error analysisError)
                |> ignore<Energy.Core.Violation.EnergyViolation list>

                clearIgnored editor current
            | Ok true ->
                console.log ("🚫 Ignored by .esaignore: " + documentFileName document)
                clearIgnored editor current
            | Ok false ->
                let! loaded = getOrLoadLanguage (documentLanguageId document) current.Grammar

                present current editor loaded
    }

/// How long the active document must be free of edits before it is re-analyzed.
///
/// decision: 250 ms. Long enough that a burst of keystrokes produces one analysis, short enough that
/// findings still appear to follow the edit. Only edits wait; every other trigger analyzes at once.
let private editQuietMilliseconds = 250

/// Start active-editor analysis without awaiting completion, as required by synchronous event handlers.
/// Grammar loading and stale-document checks happen in analyzeActiveEditor.
///
/// invariant: an immediate analysis cancels the one waiting on an edit, since it reads the same current
/// text and the delayed run would only repeat it.
let private requestAnalysis () =
    state
    |> Option.iter (fun current -> Debounce.cancelPending Debounce.hostTimers current.EditDebounce)

    analyzeActiveEditor () |> ignore

/// Analyze the active editor once edits pause, replacing any analysis already waiting.
///
/// decision: analysis reads the active editor when the timer fires, not when the edit happened, so a tab
/// switch during the wait analyzes the newly active document and never a stale one.
let private requestAnalysisAfterEdits () =
    state
    |> Option.iter (fun current ->
        Debounce.schedule Debounce.hostTimers editQuietMilliseconds current.EditDebounce (fun () ->
            analyzeActiveEditor () |> ignore))

/// Show the active editor under a focus that has just become another.
///
/// decision: every document's diagnostics and every editor's highlights are removed before the active
/// editor is analyzed again. Only the active editor is ever analyzed, so the findings of another open
/// document or a second visible editor would otherwise stay as the previous focus showed them. They come
/// back under the new focus when that editor is next made active.
let private presentNewFocus () =
    state
    |> Option.iter (fun current ->
        clearDiagnostics current.Diagnostics
        disposeDecorations current.Decorations
        current.Decorations <- createDecorations (getEnergyColors ()))

    requestAnalysis ()

/// Register editor, document, configuration, and close handlers with the extension context. Edits analyze
/// only the active document, once typing pauses; color changes replace decoration handles before analysis,
/// and closing a supported document deletes its diagnostics.
let private subscribeEvents context =
    onDidChangeActiveTextEditor window (fun _ -> requestAnalysis ())
    |> addSubscription context

    onDidChangeTextDocument workspace (fun event ->
        match activeTextEditor window with
        | null -> ()
        | editor when sameObject (textDocumentFromEvent event) (editorDocument editor) -> requestAnalysisAfterEdits ()
        | _ -> ())
    |> addSubscription context

    onDidChangeConfiguration workspace (fun event ->
        match state with
        | Some current when affectsConfiguration event "energyStateAnalyzer.colors" ->
            disposeDecorations current.Decorations
            current.Decorations <- createDecorations (getEnergyColors ())
            requestAnalysis ()
        | Some _ when affectsConfiguration event "energyStateAnalyzer" -> requestAnalysis ()
        | _ -> ())
    |> addSubscription context

    onDidCloseTextDocument workspace (fun document ->
        if Map.containsKey (documentLanguageId document) moduleNames then
            state
            |> Option.iter (fun current -> deleteDiagnostics current.Diagnostics (documentUri document)))
    |> addSubscription context

/// Create activation-owned caches and presentation handles, register commands and
/// event subscriptions, then request initial analysis. Failures propagate to the caller, and resources
/// created before a failure are not rolled back.
let private start (context: obj) : Task<unit> =
    task {
        let grammar =
            {
                ExtensionPath = extensionPath context
                LoadedLanguages = Dictionary()
                InFlightLoads = Dictionary()
            }

        let decorations = createDecorations (getEnergyColors ())
        let diagnostics = createDiagnosticCollection Vscode.Host.languages "energyState"
        let ruleFocus = Energy.Extension.RuleFocus.Command.register context

        state <-
            Some
                {
                    Grammar = grammar
                    Diagnostics = diagnostics
                    Decorations = decorations
                    NotifiedFailure = None
                    EditDebounce = Debounce.createDebouncer ()
                    RuleFocus = ruleFocus
                }

        onFocusChanged ruleFocus presentNewFocus

        addSubscription context diagnostics
        console.log ("🎨 Decoration types created")
        console.log ("📋 Diagnostics collection created")

        registerCommand commands "energy-state-analyzer.analyze" (fun () ->
            showInformationMessage window "Energy State Analyzer: Manual analysis triggered!"
            requestAnalysis ())
        |> addSubscription context

        registerAsyncCommand
            commands
            "energy-state-analyzer.exportSarif"
            (Energy.Extension.SarifExport.createCommand (fun () -> state |> Option.map _.Grammar))
        |> addSubscription context

        let scans = Energy.Extension.WorkspaceScan.createCache ()
        let grammar () = state |> Option.map _.Grammar
        Energy.Extension.Hotspots.View.register context scans grammar

        Energy.Extension.HighEnergyFiles.View.register context scans grammar (fun () -> ruleFocus.Focus)
        |> onFocusChanged ruleFocus

        Energy.Extension.Duplicates.View.register context grammar

        subscribeEvents context
        requestAnalysis ()
    }

/// Start the extension, logging and showing any initialization failure to the user.
///
/// decision: this is the boundary where every activation failure is reported, so the protected region
/// is the single call that does the work; the work itself lives in `start`, outside any handler.
let activate (context: obj) : Task<unit> =
    task {
        console.log ("🚀 Activating Energy State Analyzer...")

        try
            do! start context
            console.log ("✅ Energy State Analyzer activated successfully!")
        with error ->
            console.error ("Failed to activate Energy State Analyzer:", box error)
            showErrorMessage window ("Energy State Analyzer failed to activate: " + string<exn> error)
    }

/// Cancel the analysis waiting on an edit, dispose the current decoration handles and diagnostic
/// collection, then clear activation state. Pending grammar loads are not canceled; analysis checks the
/// active state before presenting their results.
let deactivate () =
    state
    |> Option.iter (fun current ->
        Debounce.cancelPending Debounce.hostTimers current.EditDebounce
        disposeDecorations current.Decorations
        dispose current.Diagnostics)

    state <- None
