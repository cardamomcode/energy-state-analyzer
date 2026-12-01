# The finding belongs on the first import below, not on the function-local import at the end.
from example.services import AppState, Container, CreateRequest, DeleteRequest, FetchRequest, RecordId, ServiceToken, SyncCursor, ThreadState, UpdateRequest


def do_something():
    return 1


def load_later():
    import json

    return json.dumps({})
