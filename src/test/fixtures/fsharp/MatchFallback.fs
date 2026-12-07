module MatchFallback

let textInBody command =
    match command with
    | "go" -> List.map (fun _ -> "going") [ 1 ]
    | "stop" -> [ "stopped" ]

let guardedWildcard command ready =
    match command with
    | "go" -> "going"
    | _ when ready -> "waiting"

let variable command =
    match command with
    | "go" -> "going"
    | other -> other

let wildcard command =
    match command with
    | "go" -> "going"
    | _ -> "unknown"
