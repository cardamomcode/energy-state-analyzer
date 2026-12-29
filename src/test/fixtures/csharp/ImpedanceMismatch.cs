public static class ImpedanceMismatch
{
    // flagged — every caller converts the name in the same way before the lookup
    public static Distribution FlaggedWheelLookup(Wheel wheel, string name)
    {
        return LoadDistribution(wheel, Canonicalize(name));
    }

    public static Distribution FlaggedLazyLookup(Wheel wheel, Request request)
    {
        return LoadDistribution(wheel, Canonicalize(request.Name));
    }

    public static Distribution FlaggedCachedLookup(Cache cache, string name)
    {
        var wheel = cache.Find(name);
        return LoadDistribution(wheel, Canonicalize(name));
    }

    // flagged — every caller passes the same constants, one of them by name
    public static Store FlaggedReadSettings(string path)
    {
        return OpenStore(path, "readonly", create: false);
    }

    public static Store FlaggedReadHistory(string path)
    {
        return OpenStore(path, "readonly", create: false);
    }

    public static Store FlaggedReadIndex(Root root)
    {
        return OpenStore(root.Index, "readonly", create: false);
    }

    public static Store CleanWriteJournal(string path)
    {
        return OpenStore(path, "append", create: true);
    }

    // flagged — the only argument of a method counts too
    public static string Describe(string label)
    {
        return "[" + label + "]";
    }

    public static string FlaggedHeading(string title)
    {
        return Describe(title.Trim());
    }

    public static string FlaggedFooter(string note)
    {
        return Describe(note.Trim());
    }

    public static string FlaggedCaption(Figure figure)
    {
        return Describe(figure.Caption.Trim());
    }

    // clean — the callers convert in different ways
    public static void CleanEncoded(Store store, Record record)
    {
        SaveRecord(store, Encode(record));
    }

    public static void CleanCompressed(Store store, Record record)
    {
        SaveRecord(store, Compress(record));
    }

    public static void CleanPlain(Store store, Record record)
    {
        SaveRecord(store, record);
    }

    // clean — two calls are too few to agree
    public static void CleanFirstOfTwo(Queue queue, Job job)
    {
        Enqueue(queue, Serialize(job));
    }

    public static void CleanSecondOfTwo(Queue queue, Job job)
    {
        Enqueue(queue, Serialize(job));
    }

    // clean — a method this file does not define: the file cannot say whose it is
    public static Wrapped[] CleanComposed(Item first, Item second, Item third)
    {
        return new[] { Wrap(Encode(first)), Wrap(Encode(second)), Wrap(Encode(third)) };
    }

    // flagged — every caller handles the result with the same method
    public static string[] FlaggedTrimmed(Source first, Source second, Source third)
    {
        return new[] { ReadLine(first).Trim(), ReadLine(second).Trim(), ReadLine(third).Trim() };
    }

    // clean — each caller does its own work on the result
    public static object[] CleanHandledApart(Id first, Id second, Id third)
    {
        return new object[] { FindUser(first).Get("name"), FindUser(second).Get("mail"), FindUser(third) };
    }

    // clean — a method on a value: chaining is how the value is used
    public static int[] CleanChained(Counts counts, Key first, Key second, Key third)
    {
        return new[] { counts.Get(first).Total(), counts.Get(second).Total(), counts.Get(third).Total() };
    }

    // clean — a method on a value and a built-in: this file defines neither
    public static object[] CleanLibraryConstants(Headers headers, int first, int second, int third)
    {
        var kinds = new[] { headers.Get("accept", ""), headers.Get("content-type", ""), headers.Get("etag", "") };
        var sizes = new[] { Math.Max(first, 0), Math.Max(second, 0), Math.Max(third, 0) };
        return new object[] { kinds, sizes };
    }

    // the methods the cases above call: a finding is reported at the definition
    public static Distribution LoadDistribution(Wheel wheel, string name)
    {
        return wheel.Find(name);
    }

    public static Store OpenStore(string path, string mode, bool create = true)
    {
        return new Store(path, mode, create);
    }

    public static void SaveRecord(Store store, Stored record)
    {
        store.Add(record);
    }

    public static void Enqueue(Queue queue, string job)
    {
        queue.Add(job);
    }

    public static string ReadLine(Source source)
    {
        return source.Next();
    }

    public static User FindUser(Id id)
    {
        return Users.Get(id);
    }
}
