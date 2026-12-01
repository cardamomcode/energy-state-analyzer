# Ten methods each repeat one function-local import: a lazy-import idiom, not ten imported names.


class Pipeline:
    def take(self, count):
        from example.services import operators as ops

        return ops.take(self, count)

    def skip(self, count):
        from example.services import operators as ops

        return ops.skip(self, count)

    def first(self):
        from example.services import operators as ops

        return ops.first(self)

    def last(self):
        from example.services import operators as ops

        return ops.last(self)

    def distinct(self):
        from example.services import operators as ops

        return ops.distinct(self)

    def filter(self, predicate):
        from example.services import operators as ops

        return ops.filter(self, predicate)

    def take_while(self, predicate):
        from example.services import operators as ops

        return ops.take_while(self, predicate)

    def skip_while(self, predicate):
        from example.services import operators as ops

        return ops.skip_while(self, predicate)

    def take_last(self, count):
        from example.services import operators as ops

        return ops.take_last(self, count)

    def skip_last(self, count):
        from example.services import operators as ops

        return ops.skip_last(self, count)
