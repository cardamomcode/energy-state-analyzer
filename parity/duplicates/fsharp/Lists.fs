module Replacements.Lists

let lists (com: Compiler) (ctx: Context) (range: Range) (kind: Type) (info: CallInfo) (args: Expr list) =
    match info.Name, args with
    | "Head", [ value ] -> Helper.call com "list" "head" kind [ value ] range |> Some
    | "IsEmpty", [ value ] -> Helper.call com "list" "empty" kind [ value ] range |> Some
    | "Tail", [ value ] -> Helper.call com "list" "tail" kind [ value ] range |> Some
    | _ -> ctx.Unknown info.Name

let describe (compiler: Compiler) (call: CallInfo) =
    let label = call.Name.TrimStart('_')
    let parent = compiler.Resolve call.Owner
    let count = List.length call.Parameters
    sprintf "%s.%s/%d" parent label count

let report (com: Compiler) (range: Range) message detail =
    let location = com.Locate range
    com.Log location message
    com.Count location
    com.Explain location detail
