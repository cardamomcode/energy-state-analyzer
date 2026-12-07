fun textInBody(command: String): String {
    return when (command) {
        "go" -> "else -> going"
        "stop" -> "stopped"
    }
}

fun fallback(command: String): String {
    return when (command) {
        "go" -> "going"
        else-> "unknown"
    }
}
