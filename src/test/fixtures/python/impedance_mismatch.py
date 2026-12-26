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
