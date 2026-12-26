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
