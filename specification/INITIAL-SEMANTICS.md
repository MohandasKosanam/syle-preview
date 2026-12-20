# Initial semantics for the compiler proof

**PROPOSED in full.** This is one closed candidate profile for v0.0.1. All source examples in the package inherit that status. Decision IDs refer to the [open docket](decisions/SYL-002-decision-docket.md). The [acceptance program](GENESIS-ACCEPTANCE.md) uses a subset of these rules. The additional division operation makes failure ordering and selective branch evaluation observable.

## Source and statements · D-01, D-02

Decode strict UTF-8 without a BOM. Admit printable ASCII for token recognition, ASCII space and tab between tokens, and LF or CRLF as physical line breaks. Reject bare CR, malformed UTF-8, BOM and any other non-ASCII or control character. A printable ASCII character still needs a grammar role. There is no Unicode normalization or case folding. Preserve original byte offsets. Ignore leading/trailing horizontal whitespace and blank lines. A final newline is optional.

One nonblank line contains exactly one statement ending in a period. A period never joins or splits physical lines. Indentation has no meaning. Comments, nested blocks and continuation lines are outside this profile. Adjacent word characters form one token, so `Letx` differs from `Let x`. Spaces around punctuation are optional. The following grammar describes the entire candidate syntax. Quoted text is literal. Braces repeat zero or more times, brackets make an item optional, and the vertical bar separates alternatives. Physical line rules apply in addition.

~~~text
program    = { binding } yield
binding    = "Let" name ("be" | "=") expression "."
yield      = "Yield" expression "."
expression = conditional | comparison
conditional = "if" comparison "then" expression "else" expression
comparison = sum [ (">" | "exceeds" | "==") sum ]
sum        = product { ("+" | "plus") product }
product    = atom { "/" atom }
atom       = integer | name | "true" | "false" | "(" expression ")"
~~~

Match `==` as a single token. Keywords and operator words must be whole tokens. A missing or nonfinal Yield is a program-shape error. Exactly one Yield is required.

## Names, binding and safety · D-03, D-04, D-08

Names match ASCII `[A-Za-z_][A-Za-z0-9_]*`. Case is significant. Reserve exactly `Let Yield be plus exceeds if then else true false it`. The word `it` is reserved to diagnose implicit-reference attempts. It has no value. The diagnostic for this spelling asks for an explicit name even if only one name is visible. No rule binds “the result”, guesses an antecedent or searches other files.

Check in source order in one module scope. Check the initializer against earlier bindings, then introduce its new name. A duplicate declaration is invalid, even if its value or type matches. A reference before declaration (including a self-reference) is undefined. Both binding spellings declare fresh immutable values. Standalone assignment, rebinding, shadowing, explicit type annotations and imports are outside the proof. The intended product retains optional annotations and scoped composition.

A reference reads a typed scalar by value. Scalars have no address, aliasing, user-visible release, allocation, or resource authority in this profile. A binding is visible after declaration until top-level completion. This is the complete ownership argument for the proof's user values. Collections and borrowing need separate rules before introduction. Traces include SYL-MEM-001, SYL-MEM-002, SYL-GRAM-003 and SYL-SEC-001.

## Numbers, comparisons and branches · D-05, D-06, D-07

An integer literal is `-?(0|[1-9][0-9]*)` with adjacent sign and digits, interpreted as signed decimal in the inclusive range −2147483648 through 2147483647. Negative zero denotes zero. Leading zeroes, separators, fractions, exponent and radix prefixes are invalid. Scan a digit-led word such as `12x` as one invalid literal. A literal out of range fails static checking, including in an unchosen branch. A minus sign is available only in a signed literal.

Types are I32 and Bool. Infer expression types structurally and give bindings their initializer type. There are no implicit conversions. Checked addition and signed integer division take two I32 values and return I32. Division truncates toward zero. Overflow (including minimum I32 divided by −1) and division by zero are runtime failures. Even constant expressions with these operations compile if well typed. Optimization must preserve the stage of failure.

Division binds tighter than addition. Operators within each arithmetic level associate left. Comparisons bind below arithmetic and cannot chain. Both spellings of greater-than take I32 operands. Equality accepts two I32 or two Bool operands of the same type. Comparisons yield Bool. Bool values are exactly true and false, with internal bit layout left to the implementation. General logical connectives are deferred. Conditions require Bool, and both branch expressions must have the same type. Nesting follows the recursive grammar. Parentheses permit an arbitrary expression as an operand.

Check types and names in both arms before execution. Evaluate statements top to bottom, binary operands left to right and conditions once. Evaluate only the selected arm. A failure stops evaluation immediately. No scope, scheduling, target or optimizer choice changes which failure is observed first. Traces include SYL-LANG-002, SYL-GRAM-002, SYL-MEM-001 and SYL-EXEC-001.

## Result boundary · D-09, D-10, D-11

Enter at the first statement of the single input unit. The final Yield requires I32 and completes the computation with one value. The native executable adapter has a narrow host grant for the inherited result and error streams. On success it emits minimal signed decimal ASCII plus one LF byte on stdout (including on Windows), empty stderr and process status 0. The adapter must suppress text-mode newline conversion. There are no callable source functions, source-level console operations or general I/O in this profile.

On arithmetic failure produce no yield, empty stdout, the ASCII runtime code followed by LF on stderr and process status 1. The two codes are listed in [Diagnostics](DIAGNOSTICS.md). On static rejection the compiler fails, reports a diagnostic and produces no runnable artifact for that input. The program never starts. Compiler success/failure is distinct from the eventual program's process status. The fixtures assume writable captured streams and sufficient host resources. A host launch or output-capture failure invalidates the observation and must be reported separately.

The core must work offline. The closed grammar admits one meaning per valid expression after name and type checks. A future extension that introduces surviving distinct meanings requires an ambiguity error. User grammar injection and project-wide contextual guessing have no role in this proof. See SYL-AI-001, SYL-GRAM-001, SYL-GRAM-002, SYL-EXEC-001 and SYL-SEC-001.
