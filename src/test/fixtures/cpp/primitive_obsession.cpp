// clean — not flagged by primitive obsession
std::string cleanDistinctTypes(std::string name, int age) {
    return name;
}

// flagged — primitive obsession
int flaggedSwapRisk(int x, int y) {
    return x + y;
}

// clean — not flagged by primitive obsession
int cleanDeclaratorShapes(int value, int* pointer, int& reference) {
    return value + *pointer + reference;
}

// flagged — primitive obsession (low)
int flaggedStringlyTyped(std::string status) {
    if (status == "pending") {
        return 1;
    } else if (status == "active") {
        return 2;
    } else if (status == "closed") {
        return 3;
    }
    return 0;
}

// flagged — boolean blindness
bool flaggedBooleanBlindness(bool compress, bool notify) {
    return compress && notify;
}

// flagged — boolean blindness (non-adjacent)
bool flaggedNonAdjacentBooleanBlindness(bool compress, std::string name, bool notify) {
    return compress && notify && !name.empty();
}

// clean — not flagged by primitive obsession: inequality excludes values instead of choosing a state
int cleanInequalityChecks(std::string status) {
    return status != "draft" && status != "review" && status != "final" ? 1 : 0;
}

// flagged — primitive obsession (swap risk): a reference to a primitive is that primitive
std::size_t flaggedConstReferences(const std::string& first, const std::string& last) {
    return first.size() + last.size();
}

// clean — not flagged by primitive obsession: an input and an output reference are different types
void cleanInputAndOutput(const std::string& source, std::string& target) {
    target = source;
}

// flagged — primitive obsession (swap risk): const on a value says nothing to the caller
int flaggedConstValue(const int width, int height) {
    return width * height;
}

// flagged — primitive obsession (boolean blindness): a reference to a boolean is a boolean, not a swap risk
bool flaggedBooleanReferences(const bool& compress, const bool& notify) {
    return compress && notify;
}
