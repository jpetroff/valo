Define a record type `account` with an owner (string), a balance in cents (integer, 0 if not given) and a history (a list of
strings, empty if not given). It has the methods `deposit(cents)` and `withdraw(cents)`, which return a result with the changed
account. Both add an entry to the history: `+500` for a deposit, `-500` for a withdrawal. An amount that is not positive is the
error `invalid amount: N`; withdrawing more than the balance is the error `insufficient funds: need N more` (N in cents).
Printing an account shows `Ann: 12.05` (owner, balance in units with two digits).

With these, start with an account for `Ann` and do in order: deposit 1500, withdraw 295, withdraw 5000, deposit 0, withdraw 5.
A failed operation prints its error and leaves the account as it was. Afterwards print the account, and then its history joined
with spaces.
