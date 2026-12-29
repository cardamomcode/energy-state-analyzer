module ImpedanceMismatch

// the functions the cases below call: a finding is reported at the definition
let loadDistribution (wheel: Wheel) name = wheel.Find name

let openStore (path: string, mode: string) = Store(path, mode)

let saveRecord (store: Store) record = store.Add record

let enqueue (queue: Queue) job = queue.Add job

let publish (index: Index) name = index.Add name

let joinPath (root: Path) (path: Path) = root.Join path

let removePrefix (name: string) = name.Substring 1

let tryLimit key = Map.tryFind key limits

let tryFindUser key = Map.tryFind key users

// flagged — every caller converts the name in the same way before the lookup
let flaggedWheelLookup wheel name =
    loadDistribution wheel (canonicalize name)

let flaggedLazyLookup wheel (request: Request) =
    loadDistribution wheel (canonicalize request.Name)

let flaggedCachedLookup (cache: Cache) name =
    let wheel = cache.Find name
    loadDistribution wheel (canonicalize name)

// flagged — every caller passes the same constant, in a tuple of arguments
let flaggedReadSettings path = openStore (path, "readonly")

let flaggedReadHistory path = openStore (path, "readonly")

let flaggedReadIndex (root: Root) = openStore (root.Index, "readonly")

let cleanWriteJournal path = openStore (path, "append")

// flagged — the only argument of a function counts too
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

// clean — a function this file does not define: the file cannot say whose it is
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

// flagged — every caller pipes the result into the same function
let flaggedLowered first second third =
    [
        removePrefix first |> Naming.lowerFirst
        removePrefix second |> Naming.lowerFirst
        removePrefix third |> Naming.lowerFirst
    ]

// flagged — every caller supplies the same default
let flaggedDefaulted first second third =
    [
        tryLimit first |> Option.defaultValue 0
        tryLimit second |> Option.defaultValue 0
        tryLimit third |> Option.defaultValue 0
    ]

// clean — each caller does its own work on the result
let cleanHandledApart first second third =
    [
        tryFindUser first |> Option.map nameOf
        tryFindUser second |> Option.map mailOf
        tryFindUser third |> Option.defaultValue anonymous
    ]

// clean — a function of a core module: this file does not define it
let cleanChained first second third =
    [
        List.map render first |> String.concat ", "
        List.map render second |> String.concat ", "
        List.map render third |> String.concat ", "
    ]

// clean — a built-in: this file does not define it
let cleanBuiltin first second third =
    [ defaultArg first false; defaultArg second false; defaultArg third false ]

// flagged — a method called on its own object is a function of its type
type FlaggedLedger() =
    member this.Record(key, value) = entries.Add(key, value)

    member this.Fill(first, second, third) =
        this.Record(first, canonicalize first)
        this.Record(second, canonicalize second)
        this.Record(third, canonicalize third)

// clean — the method is another type's
type CleanJournal() =
    inherit Journal()

    member this.Fill(first, second, third) =
        this.Append(first, canonicalize first)
        this.Append(second, canonicalize second)
        this.Append(third, canonicalize third)

type CleanArchive() =
    member this.Append(key, value) = entries.Add(key, value)
