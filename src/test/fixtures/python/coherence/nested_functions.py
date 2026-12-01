# Seven module-level functions, each with one inner helper: fourteen `def`s, seven responsibilities.


def read_invoice(path):
    def step():
        return open(path).read()

    return step()


def price_order(order):
    def step():
        return order.total

    return step()


def render_badge(user):
    def step():
        return user.name

    return step()


def schedule_visit(day):
    def step():
        return day

    return step()


def archive_thread(thread):
    def step():
        return thread.close()

    return step()


def measure_latency(samples):
    def step():
        return sum(samples)

    return step()


def announce_release(version):
    def step():
        return "released " + version

    return step()
