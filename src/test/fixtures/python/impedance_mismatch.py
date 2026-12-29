# flagged — every caller converts the name in the same way before the lookup
def flaggedWheelLookup(wheel, name):
    return load_distribution(wheel, canonicalize(name))


def flaggedLazyLookup(wheel, request):
    return load_distribution(wheel, canonicalize(request.name))


def flaggedCachedLookup(cache, name):
    wheel = cache.find(name)
    return load_distribution(wheel, canonicalize(name))


# flagged — every caller passes the same constants, one of them by name
def flaggedReadSettings(path):
    return open_store(path, "readonly", create=False)


def flaggedReadHistory(path):
    return open_store(path, "readonly", create=False)


def flaggedReadIndex(root):
    return open_store(root.index, "readonly", create=False)


def cleanWriteJournal(path):
    return open_store(path, "append", create=True)


# flagged at the definition — the file defines the function, so its only argument counts
def describe(label):
    return "[" + label + "]"


def flaggedHeading(title):
    return describe(title.strip())


def flaggedFooter(note):
    return describe(note.strip())


def flaggedCaption(figure):
    return describe(figure.caption.strip())


# clean — the callers convert in different ways
def cleanEncoded(store, record):
    save_record(store, encode(record))


def cleanCompressed(store, record):
    save_record(store, compress(record))


def cleanPlain(store, record):
    save_record(store, record)


# clean — two calls are too few to agree
def cleanFirstOfTwo(queue, job):
    enqueue(queue, serialize(job))


def cleanSecondOfTwo(queue, job):
    enqueue(queue, serialize(job))


# clean — the only argument of a function defined elsewhere: composing, not adapting
def cleanComposed(first, second, third):
    return [wrap(encode(first)), wrap(encode(second)), wrap(encode(third))]


# flagged at the definition — a method called on its own object is defined in this file
class Journal:
    def record(self, entry):
        self.entries.append(entry)

    def flaggedOpened(self, event):
        self.record(summarize(event))

    def flaggedClosed(self, event):
        self.record(summarize(event))

    def flaggedFailed(self, event):
        self.record(summarize(event))


# flagged at the first call — every caller takes the same part of the result
def flaggedGuessed(first, second, third):
    return [guess_type(first)[0], guess_type(second)[0], guess_type(third)[0]]


# flagged at the first call — every caller handles the result with the same method
def flaggedStripped(first, second, third):
    return [read_line(first).strip(), read_line(second).strip(), read_line(third).strip()]


# clean — each caller does its own work on the result
def cleanHandledApart(first, second, third):
    return [find_user(first).get("name"), find_user(second).get("mail"), find_user(third)]


# clean — a method on a value: chaining is how the value is used
def cleanChained(counts, first, second, third):
    return [counts.get(first).total(), counts.get(second).total(), counts.get(third).total()]


# clean — a constant passed to a method on a value, and to a built-in: how each is meant to be called
def cleanLibraryConstants(metadata, first, second, third):
    summary = [metadata.get("Summary", ""), metadata.get("Author", ""), metadata.get("License", "")]
    owners = [getattr(first, "owner", None), getattr(second, "owner", None), getattr(third, "owner", None)]
    return summary, owners


# flagged separately — overloads with different arities resolve to different definitions
def flaggedOverload(value):
    return value


def flaggedOverload(value, mode):
    return value


def flaggedOverloadCalls():
    return [
        flaggedOverload(encode("a")),
        flaggedOverload(encode("b")),
        flaggedOverload(encode("c")),
        flaggedOverload("a", encode("b")),
        flaggedOverload("c", encode("d")),
        flaggedOverload("e", encode("f")),
    ]


# flagged together — one overload has a default, so the calls cannot be told apart
def flaggedDefaulted(value):
    return value


def flaggedDefaulted(value, mode=None):
    return value


def flaggedDefaultedCalls():
    return [
        flaggedDefaulted(encode("a")),
        flaggedDefaulted(encode("b")),
        flaggedDefaulted(encode("c"), first),
        flaggedDefaulted(encode("d"), second),
    ]


# clean — a method and an imported function of the same name are two callees, each called too rarely
class CleanSender:
    def cleanSend(self, value):
        self.sent.append(value)

    def cleanSendBoth(self, first, second, third):
        self.cleanSend(encode(first))
        self.cleanSend(encode(second))
        cleanSend(encode(third))


# clean — a function nested in another is not what the calls outside it call
def cleanNestingOne():
    def print(value):
        return value


def cleanNestingTwo():
    def print(value, end):
        return value


def cleanPrinted(first, second, third):
    print(encode(first))
    print(encode(second))
    print(encode(third))
    print(first, encode(second))
    print(second, encode(third))
    print(third, encode(first))
