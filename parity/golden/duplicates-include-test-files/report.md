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

## 3. 3 copies of 60 tokens, differing in 10 names

- `python/invoices.py:8-14`
- `python/refunds.py:8-13`
- `python/test_orders.py:8-13`

Differs in:

  - `invoice_total`, `refund_total`, `expected_total`
  - `invoice`, `refund`, `order`
  - `country`, `area`, `region`
  - `net`, `amount`, `subtotal`
  - `item`, `entry`, `line`
  - `items`, `entries`, `lines`
  - `rebate`, `reduction`, `discount`
  - `rebate_rate`, `reduction_rate`, `discount_rate`
  - `base`, `remaining`, `taxable`
  - `vat`, `duty`, `tax`

_Showing the 3 that repeat the most code of 7 groups. A group is at least 3 copies of at least 30 tokens in 13 files; copies differ only in names and literals._
