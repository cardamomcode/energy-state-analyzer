# Two classes with no shared base or typed signature; one raises and catches the other.


class QuotaExceeded(Exception):
    pass


class Uploader:
    def send(self, payload):
        if len(payload) > self.limit:
            raise QuotaExceeded(len(payload))
        return self.client.put(payload)

    def send_or_skip(self, payload):
        try:
            return self.send(payload)
        except QuotaExceeded:
            return None
