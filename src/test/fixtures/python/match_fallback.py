def text_in_body(command):
    match command:
        case "go":
            return "case _"
        case "stop":
            return "stopped"


def guarded_wildcard(command, ready):
    match command:
        case "go":
            return "going"
        case _ if ready:
            return "waiting"


def capture(command):
    match command:
        case "go":
            return "going"
        case other:
            return other


def wildcard(command):
    match command:
        case "go":
            return "going"
        case _:
            return "unknown"
