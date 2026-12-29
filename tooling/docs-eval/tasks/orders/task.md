The file `orders.json` in the current folder holds a list of objects with `customer` (string), `items` (a list of objects with
`price` in cents and `count`, both integers) and optionally `discount` (a percentage, integer).

Compute the total per customer over all orders, in cents: the discount applies to the whole order, rounded down to a cent.
Orders with a missing or non-string customer, or without an `items` list, are skipped, and each prints `skipped order I` (I is
the position, from 0) to standard output. Then write `totals.json`: an object from customer to total, sorted by customer, with an
indentation of 2, followed by a line break. Finally print the content of that file.
