# Energy State Report

**13 files scanned** — 6 with no findings, 7 with findings

| File | Score | High | Medium | Low |
| --- | --- | --- | --- | --- |
| fsharp/Lists.fs | 4 | 0 | 1 | 0 |
| fsharp/Maps.fs | 4 | 0 | 1 | 0 |
| fsharp/Strings.fs | 4 | 0 | 1 | 0 |
| python/invoices.py | 0 | 0 | 0 | 0 |
| python/orders.py | 0 | 0 | 0 | 0 |
| python/refunds.py | 0 | 0 | 0 | 0 |
| python/test_orders.py | 0 | 0 | 0 | 0 |
| rust/gauge.rs | 0 | 0 | 0 | 0 |
| rust/meter.rs | 5 | 0 | 1 | 1 |
| rust/sensor.rs | 0 | 0 | 0 | 0 |
| typescript/rooms.ts | 1 | 0 | 0 | 1 |
| typescript/teams.ts | 1 | 0 | 0 | 1 |
| typescript/users.ts | 1 | 0 | 0 | 1 |

**Total score: 20** (0 high, 4 medium, 4 low)

# Duplicates: Code Written More Than Once

## 1. 3 copies of 70 tokens, differing in 6 names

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

## 2. 3 copies of 52 tokens, differing in 9 names

- `python/invoices.py:10-14`
- `python/orders.py:9-14`
- `python/refunds.py:9-13`

Differs in:

  - `net`, `subtotal`, `amount`
  - `item`, `line`, `entry`
  - `invoice`, `order`, `refund`
  - `items`, `lines`, `entries`
  - `rebate`, `discount`, `reduction`
  - `rebate_rate`, `discount_rate`, `reduction_rate`
  - `base`, `taxable`, `remaining`
  - `vat`, `tax`, `duty`
  - `country`, `region`, `area`

## 3. 3 copies of 52 tokens, differing in 3 names

- `rust/gauge.rs:29-31`
- `rust/meter.rs:33-35`
- `rust/sensor.rs:29-31`

Differs in:

  - `text`, `source`
  - `line`, `first`
  - `level`, `value`, `reading`

## 4. 3 copies of 46 tokens, differing in 5 names

- `rust/gauge.rs:18-26`
- `rust/meter.rs:19-28`
- `rust/sensor.rs:18-26`

Differs in:

  - `Gauge`, `Meter`, `Sensor`
  - `reserve`, `margin`, `slack`
  - `top`, `ceiling`, `bound`
  - `capacity`, `limit`, `maximum`
  - `level`, `value`, `reading`

## 5. 3 copies of 45 tokens, differing in 1 name

- `typescript/rooms.ts:28-31`
- `typescript/teams.ts:25-28`
- `typescript/users.ts:28-31`

Differs in:

  - `room`, `team`, `user`

## 6. 3 copies of 34 tokens, differing in 5 names

- `fsharp/Lists.fs:11-14`
- `fsharp/Maps.fs:10-13`
- `fsharp/Strings.fs:13-16`

Differs in:

  - `label`, `method`, `name`
  - `call`, `i`, `info`
  - `parent`, `container`, `owner`
  - `compiler`, `c`, `com`
  - `count`, `size`, `arity`

## 7. 3 copies of 32 tokens, differing in 4 names

- `python/invoices.py:19-21`
- `python/orders.py:20-22`
- `python/refunds.py:19-21`

Differs in:

  - `invoice`, `order`, `refund`
  - `items`, `lines`, `entries`
  - `"send"`, `"submit"`, `"approve"`
  - `number`, `identifier`, `reference`

_A group is at least 3 copies of at least 30 tokens in 12 files; copies differ only in names and literals._
