# Duplicates: Code Written More Than Once

## 1. 4 copies of 52 tokens, differing in 9 names

- `python/invoices.py:10-14`
- `python/orders.py:9-14`
- `python/refunds.py:9-13`
- `python/test_orders.py:9-13`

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

## 2. 3 copies of 70 tokens, differing in 6 names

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

## 3. 3 copies of 52 tokens, differing in 3 names

- `rust/gauge.rs:29-31`
- `rust/meter.rs:33-35`
- `rust/sensor.rs:29-31`

Differs in:

  - `text`, `source`
  - `line`, `first`
  - `level`, `value`, `reading`

_Showing the 3 that repeat the most code of 7 groups. A group is at least 3 copies of at least 30 tokens in 13 files; copies differ only in names and literals._
