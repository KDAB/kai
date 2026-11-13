---
name: review-qt
description: Qt specific technical review priorities
category: Review
---

# Qt Technical Review Checklist

### Containers & Views

- Prefer contiguous containers for most use-cases: use `std::vector<T>` or `QVector<T>`.
- Expose and accept views/spans for non-owning access: use `QSpan` (where available) and `QStringView` / `QLatin1StringView` for string parameters.
- Reserve capacity when sizes are known: call `container.reserve(n)`.
- Prefer `emplace_back` / move semantics over copying large objects.
- For strings, flag unnecessary `QString` temporaries and concatenations; prefer `QStringView` for read-only params and `QStringBuilder`/reserve for heavy concatenation paths.
- Audit APIs for implicit-sharing detaches and document ownership/view expectations.
- Check for `Q_DECLARE_TYPEINFO` on custom types to optimize Qt container performance.
- Check that Qt containers are const in C++ range-based loops to avoid detaching

### Modernity

- Replace legacy Qt macros (e.g., `Q_FOREACH`, `foreach`) with C++ range-based loops.
- Use `auto` appropriately; prefer modern C++ features where applicable.

### Qt-Specific APIs

- Use Qt 6 APIs where available; drop Qt 5 legacy patterns.
- Prefer `QStringView` over `const QString&` for read-only string parameters.
- Check implicit-sharing behavior and potential detach operations (COW semantics).
- Verify Qt parent-child ownership vs. smart pointers—document ownership clearly.
- Ensure proper use of the Qt property system, signals/slots, and meta-object features.
- Check for Qt Test best practices (QCOMPARE, QVERIFY, test data functions).

### Testing & Documentation

- New logic must have unit tests covering edge cases.
- Verify Qt Test usage and test-data practices.
- Public APIs require Doxygen-style comments.
- Document Qt-specific patterns (property system, ownership, etc.).

---

**Apply these checks rigorously. No compromises on performance or correctness.**
