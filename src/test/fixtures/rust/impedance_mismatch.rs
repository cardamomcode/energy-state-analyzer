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

// flagged at the definition — the file defines the function, so its only argument counts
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

// clean — the only argument of a function defined elsewhere: composing, not adapting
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

// flagged at the first call — every caller converts the error in the same way
fn flagged_converted(first: &str, second: &str, third: &str) -> Result<Vec<Parsed>, Failure> {
    let first = parse_source(first).map_err(Failure::Parse)?;
    let second = parse_source(second).map_err(Failure::Parse)?;
    let third = parse_source(third).map_err(Failure::Parse)?;
    Ok(vec![first, second, third])
}

// flagged at the first call — every caller unwraps the result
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

// clean — a constant passed to a method on a value: how the value is meant to be used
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

// flagged together — a module that imports the function calls the same one
fn flagged_imported(value: &str) {}

fn flagged_imported_calls() {
    flagged_imported(canonicalize(a));
    flagged_imported(canonicalize(b));
}

mod flagged_importing {
    use super::flagged_imported;

    fn call() {
        flagged_imported(canonicalize(c));
        flagged_imported(canonicalize(d));
    }
}

mod flagged_unrelated {
    fn flagged_imported(value: &str) {}
}
