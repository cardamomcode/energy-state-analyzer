# A test file: two unrelated helper classes and seven long functions. None of it is sprawl here.
import unittest


class PipelineError(Exception):
    pass


class Recorder:
    def __init__(self):
        self.seen = []

    def record(self, value):
        self.seen.append(value)


def long_case(recorder, start):
    recorder.record(start)
    recorder.record(start + 1)
    recorder.record(start + 2)
    recorder.record(start + 3)
    recorder.record(start + 4)
    recorder.record(start + 5)
    recorder.record(start + 6)
    recorder.record(start + 7)
    recorder.record(start + 8)
    recorder.record(start + 9)
    recorder.record(start + 10)
    recorder.record(start + 11)
    recorder.record(start + 12)
    recorder.record(start + 13)
    recorder.record(start + 14)
    recorder.record(start + 15)
    recorder.record(start + 16)
    recorder.record(start + 17)
    recorder.record(start + 18)
    recorder.record(start + 19)
    return recorder.seen

def test_take_case(recorder, start):
    recorder.record(start)
    recorder.record(start + 1)
    recorder.record(start + 2)
    recorder.record(start + 3)
    recorder.record(start + 4)
    recorder.record(start + 5)
    recorder.record(start + 6)
    recorder.record(start + 7)
    recorder.record(start + 8)
    recorder.record(start + 9)
    recorder.record(start + 10)
    recorder.record(start + 11)
    recorder.record(start + 12)
    recorder.record(start + 13)
    recorder.record(start + 14)
    recorder.record(start + 15)
    recorder.record(start + 16)
    recorder.record(start + 17)
    recorder.record(start + 18)
    recorder.record(start + 19)
    return recorder.seen


def test_skip_case(recorder, start):
    recorder.record(start)
    recorder.record(start + 1)
    recorder.record(start + 2)
    recorder.record(start + 3)
    recorder.record(start + 4)
    recorder.record(start + 5)
    recorder.record(start + 6)
    recorder.record(start + 7)
    recorder.record(start + 8)
    recorder.record(start + 9)
    recorder.record(start + 10)
    recorder.record(start + 11)
    recorder.record(start + 12)
    recorder.record(start + 13)
    recorder.record(start + 14)
    recorder.record(start + 15)
    recorder.record(start + 16)
    recorder.record(start + 17)
    recorder.record(start + 18)
    recorder.record(start + 19)
    return recorder.seen


def test_first_case(recorder, start):
    recorder.record(start)
    recorder.record(start + 1)
    recorder.record(start + 2)
    recorder.record(start + 3)
    recorder.record(start + 4)
    recorder.record(start + 5)
    recorder.record(start + 6)
    recorder.record(start + 7)
    recorder.record(start + 8)
    recorder.record(start + 9)
    recorder.record(start + 10)
    recorder.record(start + 11)
    recorder.record(start + 12)
    recorder.record(start + 13)
    recorder.record(start + 14)
    recorder.record(start + 15)
    recorder.record(start + 16)
    recorder.record(start + 17)
    recorder.record(start + 18)
    recorder.record(start + 19)
    return recorder.seen


def test_last_case(recorder, start):
    recorder.record(start)
    recorder.record(start + 1)
    recorder.record(start + 2)
    recorder.record(start + 3)
    recorder.record(start + 4)
    recorder.record(start + 5)
    recorder.record(start + 6)
    recorder.record(start + 7)
    recorder.record(start + 8)
    recorder.record(start + 9)
    recorder.record(start + 10)
    recorder.record(start + 11)
    recorder.record(start + 12)
    recorder.record(start + 13)
    recorder.record(start + 14)
    recorder.record(start + 15)
    recorder.record(start + 16)
    recorder.record(start + 17)
    recorder.record(start + 18)
    recorder.record(start + 19)
    return recorder.seen


def test_merge_case(recorder, start):
    recorder.record(start)
    recorder.record(start + 1)
    recorder.record(start + 2)
    recorder.record(start + 3)
    recorder.record(start + 4)
    recorder.record(start + 5)
    recorder.record(start + 6)
    recorder.record(start + 7)
    recorder.record(start + 8)
    recorder.record(start + 9)
    recorder.record(start + 10)
    recorder.record(start + 11)
    recorder.record(start + 12)
    recorder.record(start + 13)
    recorder.record(start + 14)
    recorder.record(start + 15)
    recorder.record(start + 16)
    recorder.record(start + 17)
    recorder.record(start + 18)
    recorder.record(start + 19)
    return recorder.seen


def test_window_case(recorder, start):
    recorder.record(start)
    recorder.record(start + 1)
    recorder.record(start + 2)
    recorder.record(start + 3)
    recorder.record(start + 4)
    recorder.record(start + 5)
    recorder.record(start + 6)
    recorder.record(start + 7)
    recorder.record(start + 8)
    recorder.record(start + 9)
    recorder.record(start + 10)
    recorder.record(start + 11)
    recorder.record(start + 12)
    recorder.record(start + 13)
    recorder.record(start + 14)
    recorder.record(start + 15)
    recorder.record(start + 16)
    recorder.record(start + 17)
    recorder.record(start + 18)
    recorder.record(start + 19)
    return recorder.seen
