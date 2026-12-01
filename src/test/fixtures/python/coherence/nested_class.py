# A nested class owns its own methods; the outer class keeps only the two it declares.


class Ledger:
    class Entry:
        def amount(self):
            return self._amount

        def memo(self):
            return self._memo

        def posted(self):
            return self._posted

    def balance(self):
        return sum(entry.amount() for entry in self._entries)

    def append(self, entry):
        self._entries.append(entry)
