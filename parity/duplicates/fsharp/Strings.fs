/// Replacements for one type: each function is called by the same dispatcher, so all of them
/// take the same parameters, and that is no copy.
module Replacements.Strings

let strings (com: Compiler) (ctx: Context) (range: Range) (kind: Type) (info: CallInfo) (args: Expr list) =
    match info.Name, args with
    | "Length", [ value ] -> Helper.call com "string" "length" kind [ value ] range |> Some
    | "ToUpper", [ value ] -> Helper.call com "string" "upper" kind [ value ] range |> Some
    | _ -> None

/// A whole function that the other two modules repeat.
let describe (com: Compiler) (info: CallInfo) =
    let name = info.Name.TrimStart('_')
    let owner = com.Resolve info.Owner
    let arity = List.length info.Parameters
    sprintf "%s.%s/%d" owner name arity

/// Differs from the others as a whole; the three steps in the middle do not.
let report (com: Compiler) (range: Range) message =
    let text = sprintf "strings: %s" message
    let location = com.Locate range
    com.Log location text
    com.Count location
    text
