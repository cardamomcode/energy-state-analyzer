# Duplicates: Code Written More Than Once

## 1. 3 copies of 88 tokens, differing in 6 names

- `typescript/rooms.ts:8-18`
- `typescript/teams.ts:8-18`
- `typescript/users.ts:11-21`

Differs in:

  - `fetchRooms`, `fetchTeams`, `fetchUsers`
  - `index`, `offset`, `page`
  - `Room`, `Team`, `User`
  - `answer`, `reply`, `response`
  - ``/rooms?page=${index}``, ``/teams?page=${offset}``, ``/users?page=${page}``
  - ``rooms: ${answer.status}``, ``teams: ${reply.status}``, ``users: ${response.status}``

## 2. 3 copies of 62 tokens, differing in 5 names

- `rust/gauge.rs:18-26`
- `rust/meter.rs:19-28`
- `rust/sensor.rs:18-26`

Differs in:

  - `Gauge`, `Meter`, `Sensor`
  - `reserve`, `margin`, `slack`
  - `top`, `ceiling`, `bound`
  - `capacity`, `limit`, `maximum`
  - `level`, `value`, `reading`

## 3. 3 copies of 52 tokens, differing in 3 names

- `rust/gauge.rs:29-31`
- `rust/meter.rs:33-35`
- `rust/sensor.rs:29-31`

Differs in:

  - `text`, `source`
  - `line`, `first`
  - `level`, `value`, `reading`

## 4. 3 copies of 47 tokens, differing in 5 names

- `fsharp/Lists.fs:10-14`
- `fsharp/Maps.fs:9-13`
- `fsharp/Strings.fs:12-18`

Differs in:

  - `compiler`, `c`, `com`
  - `call`, `i`, `info`
  - `label`, `method`, `name`
  - `parent`, `container`, `owner`
  - `count`, `size`, `arity`

## 5. 3 copies of 45 tokens, differing in 1 name

- `typescript/rooms.ts:28-31`
- `typescript/teams.ts:25-28`
- `typescript/users.ts:28-31`

Differs in:

  - `room`, `team`, `user`

## 6. 5 copies of 19 tokens, differing in 3 names

- `fsharp/Lists.fs:5-5`
- `fsharp/Lists.fs:6-6`
- `fsharp/Lists.fs:7-7`
- `fsharp/Strings.fs:7-7`
- `fsharp/Strings.fs:8-8`

Differs in:

  - `"Head"`, `"IsEmpty"`, `"Tail"`, `"Length"`, and 1 more
  - `"list"`, `"string"`
  - `"head"`, `"empty"`, `"tail"`, `"length"`, and 1 more

## 7. 3 copies of 32 tokens, differing in 4 names

- `python/invoices.py:19-21`
- `python/orders.py:20-22`
- `python/refunds.py:19-21`

Differs in:

  - `invoice`, `order`, `refund`
  - `items`, `lines`, `entries`
  - `"send"`, `"submit"`, `"approve"`
  - `number`, `identifier`, `reference`

## 8. 2 copies of 60 tokens, differing in 10 names

- `python/invoices.py:8-14`
- `python/refunds.py:8-13`

Differs in:

  - `invoice_total`, `refund_total`
  - `invoice`, `refund`
  - `country`, `area`
  - `net`, `amount`
  - `item`, `entry`
  - `items`, `entries`
  - `rebate`, `reduction`
  - `rebate_rate`, `reduction_rate`
  - `base`, `remaining`
  - `vat`, `duty`

## 9. 4 copies of 18 tokens, differing in 4 names

- `python/invoices.py:10-10`
- `python/invoices.py:34-34`
- `python/orders.py:10-10`
- `python/refunds.py:9-9`

Differs in:

  - `net`, `subtotal`, `amount`
  - `item`, `line`, `entry`
  - `invoice`, `order`, `refund`
  - `items`, `lines`, `entries`

## 10. 3 copies of 20 tokens, differing in 4 names

- `rust/gauge.rs:6-10`
- `rust/meter.rs:6-10`
- `rust/sensor.rs:6-10`

Differs in:

  - `Gauge`, `Meter`, `Sensor`
  - `title`, `name`, `label`
  - `level`, `value`, `reading`
  - `capacity`, `limit`, `maximum`

## 11. 2 copies of 18 tokens, differing in 4 names

- `rust/gauge.rs:35-39`
- `rust/sensor.rs:33-37`

Differs in:

  - `Gauge`, `Sensor`
  - `title`, `label`
  - `level`, `reading`
  - `capacity`, `maximum`

## 12. 2 copies of 16 tokens, differing in 1 name

- `fsharp/Lists.fs:17-19`
- `fsharp/Strings.fs:21-23`

Differs in:

  - `message`, `text`

_A group is at least 2 copies of at least 15 tokens in 12 files; copies differ only in names and literals._
