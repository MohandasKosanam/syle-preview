# Core library API · 0.0.1-candidate

The candidate uses ordinary opt-in Evolution sources. Stage a copy of the canonical [`library/core`](../../library/core/) directory under the entry source's directory and retain its [`VERSION`](../../library/core/VERSION) file. Import desired modules by exact downward path. Store that local source copy with the project to pin the candidate. The compiler treats the version marker as external metadata and resolves only the `.syl` files named by explicit imports. The examples carry a byte-identical staged copy. [Offline module rules](../../specification/evolution/EVOLUTION-v0.0.2.md#offline-local-modules) · [Candidate decision](../decisions/ADR-0017-minimal-library-and-authority.md)

```syl
Import "core/math.syl" as math
Import "core/arrays.syl" as arrays

values = [4, -2, 4]
Yield math::abs(arrays::sum(values))
```

Arguments are evaluated once in source order under ordinary call rules. Scalars copy. Borrowed arguments use available names of the indicated type and supported access mode. Shared arguments can use the same owner repeatedly. Exclusive array arguments permit mutation of existing elements for the call's duration. Every borrowed owner remains with the caller. Nothing enters the candidate from the caller via an implicit clone or move. Array lengths range from 0 through 4,096. `newIntArray(0, 0)` and `newBoolArray(0, false)` construct typed empty arrays.

All ordinary candidate calls are subject to existing R005 after argument preparation at 128 active function invocations excluding the root. The same depth check applies to nested calls such as `gcd` calling the private `signedGcd` and the exported `abs`, `lcm` calling those functions on the nonzero path, `clamp` calling `min` and `max`, and `contains` calling `indexOf`. A fault in a caller's argument expression can precede the library's own execution. A controlled fault keeps prior completed output, expires access grants, destroys remaining owners, emits the existing code plus LF on writable stderr and exits 1 without another result or final Yield. [Calls and faults](../../specification/evolution/EVOLUTION-v0.0.2.md#functions-and-calls)

## Checked integer mathematics

The [`math.syl`](../../library/core/math.syl) functions take and return target-width `Int`. P32 spans −2³¹ through 2³¹−1. P64 spans −2⁶³ through 2⁶³−1. The same source uses each profile's checked arithmetic. Native programs run as P64 on Windows x86-64. Time bounds count fixed-width operations. All use constant scalar auxiliary space with no managed heap allocation.

- `abs(value: Int) returns Int` returns zero or the nonnegative magnitude. Checked negation of the target's signed minimum faults R001. Time O(1).
- `min(first: Int, second: Int) returns Int` returns the smaller value, or their common value for a tie. It accepts either signed endpoint. Time O(1).
- `max(first: Int, second: Int) returns Int` returns the larger value, or their common value for a tie. It accepts either signed endpoint. Time O(1).
- `gcd(first: Int, second: Int) returns Int` uses signed Euclidean remainder on nonzero divisors, then normalizes the result to its nonnegative magnitude. Mixed signs and either zero are valid, and `gcd(0, 0)` is `0`. R001 occurs when the magnitude is unrepresentable, such as `gcd(MIN, 0)` or `gcd(MIN, MIN)`. `gcd(MIN, -1)` returns `1` because the existing `MIN % -1` rule returns zero. Time logarithmic in the smaller nonzero magnitude plus one, or constant when either input is zero.
- `lcm(first: Int, second: Int) returns Int` returns zero if either input is zero, including `lcm(MIN, 0)`. Otherwise it divides the first argument by the signed Euclidean divisor, multiplies by the second argument and takes the magnitude, in that order. Existing checked division, multiplication or negation yields R001 for an unrepresentable nonnegative result. `lcm(MIN, 1)` faults R001. Time follows the Euclidean step with constant additional work.
- `clamp(value: Int, firstBound: Int, secondBound: Int) returns Int` treats both bounds as unordered inclusive endpoints. It returns `value` within that interval and the closer endpoint when outside. Reversed bounds are valid and equal bounds always return the shared endpoint. There is no interval fault. Time O(1).

## Scalar arrays

The [`arrays.syl`](../../library/core/arrays.syl) functions use constant scalar auxiliary space and no managed heap allocation. Time is expressed in terms of array length `n`. Each operation begins after the ordinary arguments have been prepared, even when the array is empty or the fallback will be unused.

- `sum(values: borrow Array<Int>) returns Int` starts at zero and adds each element in ascending index order. It returns zero on empty input. Any unrepresentable intermediate addition faults R001, even if later elements would have reduced the total to a representable value. Time O(n).
- `sumOfSquares(values: borrow Array<Int>) returns Int` starts at zero and visits ascending indices. At each visit, check `value * value` before adding that projection to the checked partial sum. The first overflow faults R001 and stops traversal. Empty input returns zero. Time O(n).
- `contains(values: borrow Array<Int>, target: Int) returns Bool` tests whether any element matches by calling `indexOf`. It returns `false` for an empty array or an absent target, and stops at the first match. Worst-case time O(n).
- `indexOf(values: borrow Array<Int>, target: Int) returns Int` returns the first matching zero-based index in an ascending scan, or `-1` for an empty array or absent target. Worst-case time O(n).
- `count(values: borrow Array<Int>, target: Int) returns Int` counts every match including duplicates. It returns zero for an empty array or absent target. Each addition of one fits within the array limit. Time O(n).
- `minimumOr(values: borrow Array<Int>, fallback: Int) returns Int` returns the minimum on nonempty input and `fallback` on empty input. The fallback does not seed the nonempty reduction. Time O(n).
- `maximumOr(values: borrow Array<Int>, fallback: Int) returns Int` returns the maximum on nonempty input and `fallback` on empty input. The fallback does not seed the nonempty reduction. Time O(n).
- `isSorted(values: borrow Array<Int>) returns Bool` tests adjacent elements for nondecreasing order, allowing equal values. It returns `true` for empty and singleton inputs and stops at the first inversion. Worst-case time O(n).
- `reverseInPlace(values: borrow mutable Array<Int>) returns Int` swaps outer pairs toward the center, changes the caller's elements in place and returns the original length. Empty and singleton inputs perform no swaps. Time O(n).
- `sortInPlace(values: borrow mutable Array<Int>) returns Int` uses insertion sort to put the caller's elements in nondecreasing order and returns the original length. It preserves duplicates and shifts only strictly greater elements. Empty and singleton inputs perform no writes. Time O(n) for already sorted input and O(n²) in the worst case.
- `countTrue(values: borrow Array<Bool>) returns Int` counts all `true` elements with a checked addition of one per match. The array limit bounds the count. Empty input returns zero. Time O(n).
- `anyTrue(values: borrow Array<Bool>) returns Bool` stops at the first `true` and returns `false` when none exists, including on empty input. Worst-case time O(n).
- `allTrue(values: borrow Array<Bool>) returns Bool` stops at the first `false` and returns `true` when none exists, including on empty input. Worst-case time O(n).

Every indexed access remains subject to Evolution bounds checking. The library's loop bounds keep its accesses within valid input arrays. Both mutators use existing exclusive loans and preserve the allocation, length and caller ownership. [Array and loan rules](../../specification/evolution/EVOLUTION-v0.0.2.md#scalar-arrays) · [Checked summation](../../specification/evolution/EVOLUTION-v0.0.2.md#checked-mathematical-summation)

## Text

The [`text.syl`](../../library/core/text.syl) functions take named shared Text inputs, including empty Text. Contents are UTF-8. Byte counts and exact byte equality give no character counts, normalization or case folding. The length of any result is bounded to 65,536 content bytes.

- `isEmpty(value: borrow Text) returns Bool` tests `byteLength(value) == 0`. Time and auxiliary space O(1), with no managed allocation.
- `equalsEither(value: borrow Text, first: borrow Text, second: borrow Text) returns Bool` compares exact bytes with `first`, then compares with `second` only if the first comparison is false. Empty Text matches empty Text. Worst-case time is linear in the total input byte length, with constant auxiliary space and no managed allocation.
- `join3(first: borrow Text, middle: borrow Text, last: borrow Text) returns Text` allocates a fresh prefix by concatenating `first` and `middle`, even when both are empty. When `last` has no bytes, that prefix transfers directly to the caller. Otherwise a second concatenation produces the three inputs in order with no separator, then replaces and destroys the prefix. The caller obtains the final owner and keeps all input owners. At each concatenation a size above 65,536 faults R008 before that stage's allocation, and a permitted allocation that fails faults R006. A first-stage failure prevents the second stage. A second-stage controlled fault cleans up the live prefix. Time and peak additional managed bytes are linear in total input bytes plus constant allocation metadata. There are one or two allocations on a successful path.

[Text primitives and limits](../../specification/evolution/EVOLUTION-v0.0.2.md#text-operations) · [Authority effects](AUTHORITY.md)
