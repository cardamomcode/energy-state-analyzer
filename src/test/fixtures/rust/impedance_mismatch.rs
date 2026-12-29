// flagged — every caller converts the name in the same way before the lookup
fn flagged_wheel_lookup(wheel: &Wheel, name: &str) -> Distribution {
    load_distribution(wheel, canonicalize(name))
}

fn flagged_lazy_lookup(wheel: &Wheel, request: &Request) -> Distribution {
    load_distribution(wheel, canonicalize(&request.name))
}

fn flagged_cached_lookup(cache: &Cache, name: &str) -> Distribution {
    let wheel = cache.find(name);
    load_distribution(&wheel, canonicalize(name))
}

// flagged — every caller passes the same constant
fn flagged_read_settings(path: &Path) -> Store {
    open_store(path, "readonly")
}

fn flagged_read_history(path: &Path) -> Store {
    open_store(path, "readonly")
}

fn flagged_read_index(root: &Root) -> Store {
    open_store(&root.index, "readonly")
}

fn clean_write_journal(path: &Path) -> Store {
    open_store(path, "append")
}

// flagged — the only argument of a function counts too
fn describe(label: String) -> String {
    format!("[{label}]")
}

fn flagged_heading(title: &str) -> String {
    describe(title.to_string())
}

fn flagged_footer(note: &str) -> String {
    describe(note.to_string())
}

fn flagged_caption(figure: &Figure) -> String {
    describe(figure.caption.to_string())
}

// clean — the callers convert in different ways
fn clean_encoded(store: &mut Store, record: &Record) {
    save_record(store, encode(record));
}

fn clean_compressed(store: &mut Store, record: &Record) {
    save_record(store, compress(record));
}

fn clean_plain(store: &mut Store, record: Record) {
    save_record(store, record);
}

// clean — two calls are too few to agree
fn clean_first_of_two(queue: &mut Queue, job: &Job) {
    enqueue(queue, serialize(job));
}

fn clean_second_of_two(queue: &mut Queue, job: &Job) {
    enqueue(queue, serialize(job));
}

// clean — a function this file does not define: the file cannot say whose it is
fn clean_composed(first: &Item, second: &Item, third: &Item) -> Vec<Wrapped> {
    vec![wrap(encode(first)), wrap(encode(second)), wrap(encode(third))]
}

// clean — ownership dictates the clone and the borrow, not the shape of the function
fn clean_dictated(index: &mut Index, first: &Key, second: &Key, third: &Key) {
    register(index, first.clone());
    register(index, second.clone());
    register(index, third.clone());
}

fn clean_dictated_view(index: &mut Index, first: &String, second: &String, third: &String) {
    lookup(index, first.as_str());
    lookup(index, second.as_str());
    lookup(index, Arc::clone(third));
}

// clean — a tuple struct gives a value its type; a typed function asks its callers for it
fn clean_typed(route: &mut Route, first: f64, second: f64, third: f64) {
    extend(route, Meters(first));
    extend(route, Meters(second));
    extend(route, Meters(third));
}

// flagged — every caller converts the error in the same way
fn flagged_converted(first: &str, second: &str, third: &str) -> Result<Vec<Parsed>, Failure> {
    let first = parse_source(first).map_err(Failure::Parse)?;
    let second = parse_source(second).map_err(Failure::Parse)?;
    let third = parse_source(third).map_err(Failure::Parse)?;
    Ok(vec![first, second, third])
}

// flagged — every caller unwraps the result
fn flagged_unwrapped(first: usize, second: usize, third: usize) -> [u32; 3] {
    [narrow(first).unwrap(), narrow(second).unwrap(), narrow(third).unwrap()]
}

// clean — each caller does its own work on the result
fn clean_handled_apart(first: &str, second: &str, third: &str) -> Vec<usize> {
    let first = measure(first).map(|size| size + 1).unwrap_or(0);
    let second = measure(second).map(|size| size * 2).unwrap_or(1);
    let third = measure(third).unwrap_or_default();
    vec![first, second, third]
}

// clean — a constructor returns an object made to be used, and a method on a value is chained
fn clean_built(counts: &mut Counts, first: Key, second: Key, third: Key) {
    Builder::new(first).configure(counts);
    Builder::new(second).configure(counts);
    Builder::new(third).configure(counts);
    counts.entry(first).or_default();
    counts.entry(second).or_default();
    counts.entry(third).or_default();
}

// clean — a method on a value: this file does not define it
fn clean_library_constants(dfa: &Dfa, first: StateId, second: StateId, third: StateId) -> [Pattern; 3] {
    [dfa.match_pattern(first, 0), dfa.match_pattern(second, 0), dfa.match_pattern(third, 0)]
}

// flagged separately — same-named functions in different modules resolve separately
mod flagged_module_identity {
    pub mod first {
        pub fn parse(value: &str) -> &str { value }

        pub fn call() {
            parse(canonicalize(a));
            parse(canonicalize(b));
            parse(canonicalize(c));
        }
    }

    pub mod second {
        pub fn parse(value: &str) -> &str { value }

        pub fn call() {
            parse(canonicalize(a));
            parse(canonicalize(b));
            parse(canonicalize(c));
        }
    }
}

// flagged separately — Rust method overloads do not count the receiver
struct FlaggedOverloadedStore;

impl FlaggedOverloadedStore {
    fn put(&mut self, value: &str) {}

    fn put(&mut self, value: &str, mode: &str) {}

    fn fill(&mut self) {
        self.put(canonicalize(a));
        self.put(canonicalize(b));
        self.put(canonicalize(c));
        self.put(a, canonicalize(b));
        self.put(c, canonicalize(d));
        self.put(e, canonicalize(f));
    }
}

// clean — a function that a module imports: an import is not followed to what it names
fn clean_imported(value: &str) {}

fn clean_imported_calls() {
    clean_imported(canonicalize(a));
    clean_imported(canonicalize(b));
}

mod clean_importing {
    use super::clean_imported;

    fn call() {
        clean_imported(canonicalize(c));
        clean_imported(canonicalize(d));
    }
}

mod clean_unrelated {
    fn clean_imported(value: &str) {}
}

// the functions the cases above call: a finding is reported at the definition
fn load_distribution(wheel: &Wheel, name: Name) -> Distribution {
    wheel.find(name)
}

fn open_store(path: &Path, mode: &str) -> Store {
    Store::open(path, mode)
}

fn save_record(store: &mut Store, record: Stored) {
    store.push(record)
}

fn enqueue(queue: &mut Queue, job: Bytes) {
    queue.push(job)
}

fn register(index: &mut Index, key: Key) {
    index.insert(key)
}

fn lookup(index: &Index, key: &str) -> Option<Entry> {
    index.get(key)
}

fn extend(route: &mut Route, length: Meters) {
    route.push(length)
}

fn parse_source(text: &str) -> Result<Parsed, ParseError> {
    Parsed::read(text)
}

fn narrow(value: usize) -> Option<u32> {
    u32::try_from(value).ok()
}

fn measure(text: &str) -> Option<usize> {
    text.find(' ')
}
