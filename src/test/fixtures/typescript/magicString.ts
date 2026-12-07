// clean — not flagged by magic string
function cleanValues(name: string, config: Record<string, number>): [string, number] {
    const message = `user ${name} not found`;
    console.log("something went wrong");
    return [message, config["timeout"]];
}

// flagged — magic string
function flaggedMagicString(status: string): number {
    if (status === "pending") {
        return 1;
    }
    if (status === "pending") {
        return 2;
    }
    return 0;
}

// flagged — magic string
function flaggedDictKey(config: Record<string, number>, other: Record<string, number>): number {
    return config["retries"] + other["retries"];
}

// flagged — magic string
function flaggedCasePattern(event: string, other: string): number {
    switch (event) {
        case "started":
            return 1;
    }
    switch (other) {
        case "started":
            return 2;
    }
    return 0;
}

// clean — not flagged by magic string
function cleanCaseResult(event: string): string {
    switch (event) {
        case "opened":
            return "result";
        default:
            return "result";
    }
}

// flagged — magic string
function flaggedInequality(status: string, other: string): boolean {
    return status !== "archived" && other != "archived";
}

// flagged — magic string
function flaggedGetKey(params: URLSearchParams, headers: Headers): string | null {
    return params.get("region") ?? headers.get("region");
}

// clean — not flagged by magic string: URLs, paths, free functions, and extra arguments are not key lookups
function cleanGetNonKey(client: Client, cache: Cache): void {
    client.get("https://example.com/health");
    client.get("https://example.com/health");
    client.get("/api/status");
    client.get("/api/status");
    get("zone");
    get("zone");
    cache.get("tier", load);
    cache.get("tier", load);
}

// flagged — magic string: optional chaining and non-null assertion still read as a key lookup
function flaggedOptionalGetKey(params: URLSearchParams | undefined, headers: Headers | null): string | null {
    return params?.get("tenant-id") ?? headers!.get("tenant-id");
}

// flagged — magic string: a template without a substitution is the same string as a quoted one
function flaggedPlainTemplate(mode: string, other: string): boolean {
    return mode === `backticked` || other === "backticked";
}

// clean — not flagged by magic string; a template with a substitution is not one fixed value
function cleanTemplate(mode: string, other: string, name: string): boolean {
    return mode === `hello ${name}` || other === `hello ${name}`;
}
