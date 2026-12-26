module ImpedanceMismatch

// flagged — every caller converts the name in the same way before the lookup
let flaggedWheelLookup wheel name =
    loadDistribution wheel (canonicalize name)

let flaggedLazyLookup wheel (request: Request) =
    loadDistribution wheel (canonicalize request.Name)

let flaggedCachedLookup (cache: Cache) name =
    let wheel = cache.Find name
    loadDistribution wheel (canonicalize name)

// flagged — every caller passes the same constant, in a tuple of arguments
let flaggedReadSettings path = Store.Open(path, "readonly")

let flaggedReadHistory path = Store.Open(path, "readonly")

let flaggedReadIndex (root: Root) = Store.Open(root.Index, "readonly")

let cleanWriteJournal path = Store.Open(path, "append")

// flagged at the definition — the file defines the function, so its only argument counts
let describe (label: string) = "[" + label + "]"

let flaggedHeading (title: string) = describe (title.Trim())

let flaggedFooter (note: string) = describe (note.Trim())

let flaggedCaption (figure: Figure) = describe (figure.Caption.Trim())

// clean — the callers convert in different ways
let cleanEncoded store record = saveRecord store (encode record)

let cleanCompressed store record = saveRecord store (compress record)

let cleanPlain store record = saveRecord store record

// clean — two calls are too few to agree
let cleanFirstOfTwo queue job = enqueue queue (serialize job)

let cleanSecondOfTwo queue job = enqueue queue (serialize job)

// clean — the only argument of a function defined elsewhere: composing, not adapting
let cleanComposed first second third =
    [ wrap (encode first); wrap (encode second); wrap (encode third) ]

// flagged — a piped value is the last argument, and a pipe through a function converts it
let flaggedPiped first second third =
    [
        first |> canonicalize |> publish index
        second |> canonicalize |> publish index
        publish index (canonicalize third)
    ]

// clean — a union case gives a value its type; a typed function asks its callers for it
let cleanTyped root =
    [
        joinPath root (Path "settings.json")
        joinPath root (Path "history.json")
        joinPath root (Path "index.json")
    ]
