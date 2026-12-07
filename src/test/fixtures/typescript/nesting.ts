// clean — not flagged by nesting
function cleanShallowNesting(x: number): number {
    if (x > 0) {
        if (x > 10) {
            return x;
        }
    }
    return 0;
}

// flagged — nesting (medium)
function flaggedDeepNesting(x: number): number {
    if (x > 0) {
        if (x > 1) {
            if (x > 2) {
                if (x > 3) {
                    if (x > 4) {
                        return x;
                    }
                }
            }
        }
    }
    return 0;
}

// flagged — nesting (high)
function flaggedSevereNesting(x: number): number {
    if (x > 0) {
        if (x > 1) {
            if (x > 2) {
                if (x > 3) {
                    if (x > 4) {
                        if (x > 5) {
                            if (x > 6) {
                                return x;
                            }
                        }
                    }
                }
            }
        }
    }
    return 0;
}

// flagged — nesting
function flaggedTryNesting(x: number): number {
    try {
        try {
            try {
                try {
                    try {
                        return x;
                    } catch (e) {
                        return 0;
                    }
                } catch (e) {
                    return 0;
                }
            } catch (e) {
                return 0;
            }
        } catch (e) {
            return 0;
        }
    } catch (e) {
        return 0;
    }
}

// flagged — nesting (medium): a do-while loop is a level like a while loop
function flaggedDoWhileNesting(x: number): number {
    if (x > 0) {
        do {
            if (x > 2) {
                if (x > 3) {
                    if (x > 4) {
                        return x;
                    }
                }
            }
            x--;
        } while (x > 1);
    }
    return 0;
}

// flagged — nesting (medium): a switch is a level like an if
function flaggedSwitchNesting(kind: string, x: number): number {
    switch (kind) {
        case "deep":
            if (x > 1) {
                if (x > 2) {
                    if (x > 3) {
                        if (x > 4) {
                            return x;
                        }
                    }
                }
            }
    }
    return 0;
}

// clean — not flagged by nesting: three levels inside a switch
function cleanSwitchNesting(kind: string, x: number): number {
    switch (kind) {
        case "shallow":
            if (x > 1) {
                if (x > 2) {
                    if (x > 3) {
                        return x;
                    }
                }
            }
    }
    return 0;
}
