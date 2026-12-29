Write a function `fetch(id: int)` that simulates a slow request: it takes 0.2 seconds, and then returns a result: the error
`id N is broken` if the id is divisible by 4, else the text `item N`. Fetch the ids 1 to 8 at the same time, with at most 4
requests running at once. Print the texts of all that worked, in the order of the ids and joined with `, `; then the number of
failures as `failed: N`; then `fast` if everything took less than 1 second, else `slow`.
