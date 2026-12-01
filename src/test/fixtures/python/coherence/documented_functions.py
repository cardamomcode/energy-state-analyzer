# Seven short functions, each longer than twenty lines only because of its documentation.


def load_records(records, limit):
    """Apply the load step to a batch of records.

    The batch is processed in order and the limit bounds how many
    records are kept. Records past the limit are dropped.

    Args:
        records: The batch to process.
        limit: The largest number of records to keep.

    Returns:
        The kept records, in their original order.

    Raises:
        ValueError: When the limit is negative.
    """
    # Reject a limit that cannot be honoured.
    if limit < 0:
        raise ValueError(limit)

    # Keep the head of the batch.
    kept = records[:limit]

    # Step 0 leaves the kept records in order.
    return kept


def store_records(records, limit):
    """Apply the store step to a batch of records.

    The batch is processed in order and the limit bounds how many
    records are kept. Records past the limit are dropped.

    Args:
        records: The batch to process.
        limit: The largest number of records to keep.

    Returns:
        The kept records, in their original order.

    Raises:
        ValueError: When the limit is negative.
    """
    # Reject a limit that cannot be honoured.
    if limit < 0:
        raise ValueError(limit)

    # Keep the head of the batch.
    kept = records[:limit]

    # Step 1 leaves the kept records in order.
    return kept


def prune_records(records, limit):
    """Apply the prune step to a batch of records.

    The batch is processed in order and the limit bounds how many
    records are kept. Records past the limit are dropped.

    Args:
        records: The batch to process.
        limit: The largest number of records to keep.

    Returns:
        The kept records, in their original order.

    Raises:
        ValueError: When the limit is negative.
    """
    # Reject a limit that cannot be honoured.
    if limit < 0:
        raise ValueError(limit)

    # Keep the head of the batch.
    kept = records[:limit]

    # Step 2 leaves the kept records in order.
    return kept


def stamp_records(records, limit):
    """Apply the stamp step to a batch of records.

    The batch is processed in order and the limit bounds how many
    records are kept. Records past the limit are dropped.

    Args:
        records: The batch to process.
        limit: The largest number of records to keep.

    Returns:
        The kept records, in their original order.

    Raises:
        ValueError: When the limit is negative.
    """
    # Reject a limit that cannot be honoured.
    if limit < 0:
        raise ValueError(limit)

    # Keep the head of the batch.
    kept = records[:limit]

    # Step 3 leaves the kept records in order.
    return kept


def merge_records(records, limit):
    """Apply the merge step to a batch of records.

    The batch is processed in order and the limit bounds how many
    records are kept. Records past the limit are dropped.

    Args:
        records: The batch to process.
        limit: The largest number of records to keep.

    Returns:
        The kept records, in their original order.

    Raises:
        ValueError: When the limit is negative.
    """
    # Reject a limit that cannot be honoured.
    if limit < 0:
        raise ValueError(limit)

    # Keep the head of the batch.
    kept = records[:limit]

    # Step 4 leaves the kept records in order.
    return kept


def split_records(records, limit):
    """Apply the split step to a batch of records.

    The batch is processed in order and the limit bounds how many
    records are kept. Records past the limit are dropped.

    Args:
        records: The batch to process.
        limit: The largest number of records to keep.

    Returns:
        The kept records, in their original order.

    Raises:
        ValueError: When the limit is negative.
    """
    # Reject a limit that cannot be honoured.
    if limit < 0:
        raise ValueError(limit)

    # Keep the head of the batch.
    kept = records[:limit]

    # Step 5 leaves the kept records in order.
    return kept


def flush_records(records, limit):
    """Apply the flush step to a batch of records.

    The batch is processed in order and the limit bounds how many
    records are kept. Records past the limit are dropped.

    Args:
        records: The batch to process.
        limit: The largest number of records to keep.

    Returns:
        The kept records, in their original order.

    Raises:
        ValueError: When the limit is negative.
    """
    # Reject a limit that cannot be honoured.
    if limit < 0:
        raise ValueError(limit)

    # Keep the head of the batch.
    kept = records[:limit]

    # Step 6 leaves the kept records in order.
    return kept
