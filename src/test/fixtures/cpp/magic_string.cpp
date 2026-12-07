// clean — not flagged by magic string
std::string cleanValues(std::string name, Config config) {
    std::string message = "user " + name + " not found";
    log("something went wrong");
    return message + config["timeout"];
}

// flagged — magic string
int flaggedMagicString(std::string status) {
    if (status == "pending") {
        return 1;
    }
    if (status == "pending") {
        return 2;
    }
    return 0;
}

// flagged — magic string
int flaggedDictKey(Config config, Config other) {
    return config["retries"] + other["retries"];
}

// clean — not flagged by magic string; C++ switch labels cannot be strings, so only results appear here
std::string cleanCaseResult(int code) {
    switch (code) {
        case 1:
            return "result";
        default:
            return "result";
    }
}

// flagged — magic string
bool flaggedInequality(std::string status, std::string other) {
    return status != "archived" && other != "archived";
}

// clean — not flagged by magic string; C++ map lookups use operator[] (a subscript) or at(), which is not modeled
std::string cleanKeyLookupLimitation(Config config) {
    return config.at("region") + config.at("region");
}

// flagged — magic string: a literal with an encoding prefix is the same string as a plain one
bool flaggedPrefixed(std::u8string mode, std::u8string other) {
    return mode == u8"prefixed" || other == u8"prefixed";
}

// flagged — magic string: a raw string is the same string as a plain one, whatever its delimiter
bool flaggedRaw(std::string mode, std::string other) {
    return mode == R"x(rawtext)x" || other == "rawtext";
}
