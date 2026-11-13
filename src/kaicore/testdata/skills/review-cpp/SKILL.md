---
name: review-cpp
description: C++ specific technical review priorities
category: Review
---

# C++ Technical Review Checklist

## Containers & Views

- Prefer contiguous containers for most use-cases: use `std::vector<T>`. Contiguous storage improves cache locality and avoids hidden detach/copy costs.
- Expose and accept views/spans for non-owning access: use `std::span<T>` / `gsl::span<T>` and `std::string_view` for string parameters to avoid allocations and copies.
- Reserve capacity when sizes are known: call `container.reserve(n)` to avoid repeated reallocations.
- Prefer `emplace_back` and move semantics over copying large objects; avoid passing containers by value unless copying is intended.
- Match container to usage pattern (random access vs. iteration, frequent inserts/deletes, etc.).
- For strings, flag unnecessary temporaries and concatenations; prefer string views for read-only params and reserve for heavy concatenation paths.

## Modern C++

- Replace legacy macros with range-based loops.
- Use `auto` appropriately, but not when it hides important type information.
- Prefer `constexpr` over `#define` for constants.
- Check for modern C++ features being ignored:
    - `std::optional` instead of null pointers or sentinel values
    - Structured bindings for tuples/pairs
    - `if constexpr` for compile-time branching
    - `[[nodiscard]]` for error codes and resource-returning functions

## Safety & Correctness

- Look for signed integer overflows and implicit conversions.
- Identify superficial fixes that don't address root causes.
- Check bounds, null-pointer dereferences, and undefined behavior.
- Verify exception safety and RAII compliance.
- Check for const-correctness:
    - Methods should be `const` if they don't modify state
    - Use `constexpr` for compile-time constants
    - Mark value parameters as `const` when appropriate

## Ownership & Memory

- Demand clear ownership semantics (`std::unique_ptr`, `std::shared_ptr`, or `gsl::owner<T>`).
- No raw pointers unless they are explicitly non-owning and documented.
- Check for memory leaks, double-deletes, and dangling references.
- Prefer stack allocation and RAII over manual memory management.

## Performance

- Algorithmic complexity—is this O(n²) where it could be O(n)?
- Unnecessary copies, allocations, or conversions.
- Virtual calls in hot paths—can they be avoided?
- Check for premature pessimization (e.g., copying when moving would work).
- Consider cache locality and data structure layout.

---

**Apply these checks rigorously. No compromises on performance or correctness.**
