// clean — not flagged by primitive obsession
function cleanDistinctTypes(name: string, age: number): string {
    return `${name}:${age}`;
}

// flagged — primitive obsession
function flaggedSwapRisk(x: number, y: number): number {
    return x + y;
}

// flagged — primitive obsession (low)
function flaggedStringlyTyped(status: string): number {
    if (status === "pending") {
        return 1;
    } else if (status === "active") {
        return 2;
    } else if (status === "closed") {
        return 3;
    }
    return 0;
}

// flagged — boolean blindness
function flaggedBooleanBlindness(compress: boolean, notify: boolean): boolean {
    return compress && notify;
}

// flagged — boolean blindness (non-adjacent)
function flaggedNonAdjacentBooleanBlindness(compress: boolean, name: string, notify: boolean): boolean {
    return compress && notify && name.length > 0;
}

// clean — not flagged by primitive obsession: inequality excludes values instead of choosing a state
function cleanInequalityChecks(status: string): number {
    return status !== "draft" && status !== "review" && status !== "final" ? 1 : 0;
}

// flagged — primitive obsession (swap risk): every callback passed here can swap value and index
export function flaggedCallbackType(items: number[], predicate: (value: number, index: number) => boolean): number[] {
  return items.filter((value, index) => predicate(value, index));
}

// clean — not flagged by primitive obsession: the callback's parameters differ in type
export function cleanCallbackType(items: number[], predicate: (value: number, label: string) => boolean): number[] {
  return items.filter((value) => predicate(value, ""));
}
