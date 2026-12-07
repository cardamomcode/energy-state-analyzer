def kind(s, t):
    if s == r"raw" or t == "raw":
        return 1
    if s == """tri""" or t == 'tri':
        return 2
    if s == b"by" or t == b'by':
        return 3
    return 0
