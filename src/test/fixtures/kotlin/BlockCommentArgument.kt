fun regions(config: Map<String, String>): List<String?> {
    return listOf(
        config.get(/* key */ "region"),
        config.get("region" /* key */),
    )
}
