function f(x: number) {
  return x & 0xFF | 0b101 | 0o17 + 1_000 + 10n + 0x01;
}
