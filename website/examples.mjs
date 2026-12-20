export const examples = [
  {
    id: "english",
    title: "Controlled English",
    file: "examples/english.syl",
    edition: "genesis",
    source: "Let left be 7\nLet right be 5\nLet total be left plus right\n\nYield if total exceeds 10\n    then total\n    else 0\n",
    output: "12\n",
  },
  {
    id: "symbolic",
    title: "Conventional notation",
    file: "examples/symbolic.syl",
    edition: "genesis",
    source: "left = 7\nright = 5\ntotal = left + right\n\nYield if total > 10\n    then total\n    else 0\n",
    output: "12\n",
  },
  {
    id: "function",
    title: "Typed function",
    file: "examples/evolution/add.syl",
    edition: "evolution",
    source: "Function add(a: Int, b: Int) returns Int\n    Return a + b\nEnd function\n\nYield add(10, 20)\n",
    output: "30\n",
  },
  {
    id: "ownership",
    title: "Read-only borrow",
    file: "examples/evolution/borrow-basic.syl",
    edition: "evolution",
    source: "Function inspect(value: borrow Text) returns Int\n    Display value\n    Return 0\nEnd function\n\nmessage = \"Hello\"\nstatus = inspect(message)\nDisplay message\nYield status\n",
    output: "Hello\nHello\n0\n",
  },
];
