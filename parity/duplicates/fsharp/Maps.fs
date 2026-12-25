module Replacements.Maps

let maps (com: Compiler) (ctx: Context) (range: Range) (kind: Type) (info: CallInfo) (args: Expr list) =
    if ctx.IsStrict then
        None
    else
        Helper.call com "map" (info.Name.ToLower()) kind args range |> Some

let describe (c: Compiler) (i: CallInfo) =
    let method = i.Name.TrimStart('_')
    let container = c.Resolve i.Owner
    let size = List.length i.Parameters
    sprintf "%s.%s/%d" container method size

let report (com: Compiler) (range: Range) (failure: exn) =
    let place = com.Locate range
    com.Log place failure.Message
    com.Count place
    raise failure
