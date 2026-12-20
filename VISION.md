# Vision

**Human Expression. Machine Precision.** Syle should narrow the distance between the way a person describes a calculation and the way a machine performs it. “Near-Human-Level” describes the intended readability of supported expressions. Every accepted expression must have a formally defined computational meaning.

## The programmer's experience

A programmer might want to describe an operation in an English sentence, use a formula where the mathematics is clearest, or use a familiar programming construct. When two supported forms express the same operation, the programmer should be able to switch between them without changing types, evaluation order, effects or results. This is an experience goal. The spellings and the rules for establishing equivalence need approval.

Readable lines should suffice for small computations. Paragraphs and blocks should make larger computations easier to follow. Extra keywords must earn their place by improving clarity or precision. Controlled English is the sole human-language grammar. Mathematical and familiar programming notation share its deterministic semantics. Future Unicode data, international text processing, translated documentation and localized tools serve programmers across languages. A project may eventually import a scoped grammar extension or explicitly embed foreign code when its domain calls for it. A reader must be able to discover the rules in force from the program and its declared context.

When two meanings remain valid, the compiler should point to the expression, explain the competing interpretations and let the programmer disambiguate. Rewording a program should be a deliberate choice. It must never depend on a model's confidence or a remote service's availability.

## Independence and limits

Syle needs its own grammar, formal semantics, type system, intermediate representation and execution model. Core compilation and execution must work offline without AI. An AI wrapper, chatbot, prompt executor, unrestricted English interpreter or English-to-Python translator would fail that goal. AI may assist development. Any future language integration with AI must be optional and use standardized extension interfaces.

Memory safety, predictable resource use and explicit authority over external resources are part of the developer experience. Concise syntax cannot justify ambiguous behavior or unsound borrowing. Foreign code must have an identifiable boundary of trust.

## Engineering over time

Correctness comes first, followed in order by simplicity, performance, extensibility and long-term compatibility. Keep Syle lightweight to medium-weight. Use established techniques where they fit. A new mechanism needs a demonstrated problem or a specific requirement, and a novelty claim needs supporting research. Performance targets need reproducible evidence.

Genesis begins with a small usable language. Over time Syle should support more execution models, targets, human languages and foreign-language adapters. An open, publicly implementable specification, predictable edition changes, conformance tests and self-hosting should enable an ecosystem that survives its first compiler and hardware platform.

The founder's 100–200-year ambition is worldwide adoption as a **Universal Computing Communication Standard**. Adoption depends on independent implementers, users and institutions. The name describes a direction for design and stewardship. Syle is currently at the foundation stage.
