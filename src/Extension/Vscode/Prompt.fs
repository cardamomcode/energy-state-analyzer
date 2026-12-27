// # Prompt
//
// This narrow VS Code facade exposes a question with several answers. Values are native host objects carried through Fable bindings;
// callers supply the appropriate live objects and handle host failures. ../RuleFocus/Command.fs is its
// caller.
//
// Reading path: [Source guide](../../../docs/source-guide.md).

module Energy.Extension.Vscode.Prompt

open System.Threading.Tasks

open Fable.Core

/// What a question says above its answers and in its empty search box.
type Question = { Title: string; Placeholder: string }

/// Ask a question whose answers are items with `label`, `description`, and `picked`, of which any number
/// can be chosen; the description is searched too. The result is the chosen items, or `None` when the
/// question was dismissed.
[<Emit("((question) => $0.showQuickPick($1, { canPickMany: true, matchOnDescription: true, title: question.Title, placeHolder: question.Placeholder }))($2)")>]
let pickMany (hostWindow: obj) (items: obj array) (question: Question) : Task<obj array option> = nativeOnly
