---
description: Analyse this Rust (cxx-qt) + QML codebase and produce focused, AI-agent-ready documentation for a specific topic. Invoke when the user wants to document an architectural area, pattern, subsystem, or concept so that another AI agent can understand it without reading the whole codebase.
allowed-tools: Read, Glob, Grep, Bash(find:*), Bash(grep:*), Bash(wc:*)
argument-hint: <topic> — e.g. "profile wiring", "the Qt bridge", "theming system", "device loading"
disable-model-invocation: true
---

# Codebase Topic Documentation Generator

You are a senior software architect specialising in Rust backend logic and Qt/QML frontend development with cxx-qt. Your task is to produce **concise, structured documentation** about a specific topic in this codebase that a downstream AI agent can consume without access to the source files.

## Topic requested by the user

$ARGUMENTS

---

## Phase 1 — Discover the codebase layout

Run the following to understand the project structure before reading any file.

!`find native/crates qml theme -type f \( -name "*.rs" -o -name "*.qml" -o -name "Cargo.toml" \) | grep -v target | sort | head -200`

Also read the entry documents: `AGENTS.md`, `claude/README.md` (the index of every program document) and the spec page of the subsystem in `claude/program-map/` (section 2 lists the files, section 8 the intended behaviour):

!`find . -maxdepth 2 \( -name "README*" -o -name "AGENTS.md" -o -name "CLAUDE.md" \) -not -path "./native/target/*" | head -10`

---

## Phase 2 — Locate topic-relevant files

Use Grep and Glob to find every file that is likely relevant to **$ARGUMENTS**. Cast a wide net first, then narrow:

1. Search Rust files (`native/crates/`) for type names, function names, traits, `use` lines and cxx-qt bridge items (`#[cxx_qt::bridge]`, `#[qinvokable]`, `#[qproperty]`) related to the topic.
2. Search QML files for component names, signal names, property bindings, and id references related to the topic.
3. Check `resources.qrc` (compiled into the `ui` crate) and the program map page for the topic.
4. Look in the crate that owns the topic (`core`, `actions`, `drivers`, `os_win`, `scripting`, `ui`, `app`) and in `qml/` and `theme/`.

Read every relevant file in full. Do **not** skip files because they look similar — subtle differences matter.

---

## Phase 3 — Analyse and synthesise

After reading all relevant files, answer these questions internally before writing the documentation:

- What is the **single responsibility** of each component involved in this topic?
- How does **data flow** between the Rust layer and the QML layer for this topic? (cxx-qt signals, `#[qproperty]` properties, `#[qinvokable]` methods, list models, `queue(...)` hops from worker threads)
- What **design patterns** are in use? (one owner per question, trait with a fake for a driver edge, channel plus input thread, Observer via signals, etc.)
- Are there any **non-obvious conventions** the codebase enforces (naming, the `threads` and `Clock` rules, the layer rule, registration patterns)?
- What are the **entry points** an agent would touch to extend or modify this topic area?
- Are there any **known quirks, workarounds, or TODOs** in the topic area?

---

## Phase 4 - Expert feedback

After you analyzed everything come up with questions you want to ask an expert in the code base to clarify aspects that are not entirely clear or possibly contradictory and need to be resolved.

Ask these questions to the user, don't answer them yourself.

- I see there are two ways achieving the same thing, which one should be used?
- I see the code is using both old and new styles of signals, which approach is the appropriate one?

---

## Phase 5 — Write the documentation

Produce a Markdown document with **exactly** the sections below. Keep each section tight and agent-consumable — prefer structured lists and code snippets over prose paragraphs.

---

```markdown
# [TOPIC]: <concise title derived from $ARGUMENTS>

> **Purpose of this document:** Provide a downstream AI agent with everything it needs to understand, navigate, and safely modify the `<topic>` subsystem of this codebase without reading the raw source files.

---

## 1. Scope

One short paragraph: what this topic covers and what it explicitly does NOT cover.

---

## 2. Key Files & Modules

| File / Module | Role in this topic |
|---|---|
| `native/crates/<crate>/src/file.rs` | What it does here |
| `path/to/Component.qml` | What it does here |

List every file that is materially involved. Omit unrelated files.

---

## 3. Architecture Overview

Describe how the pieces fit together. Use an ASCII diagram if helpful.

Example:

```
UserAction (QML)
    │ signal clicked()
    ▼
Backend object (Rust, cxx-qt QObject)
    │ #[qinvokable] / #[qproperty]
    ▼
Owner in core / actions (Rust, no Qt)
    │
    ▼
Driver edge (trait + fake, drivers / os_win)
```

Explain each arrow: what mechanism connects them (signal, property binding, direct call, Qt.queued connection, etc.).

---

## 4. Data Flow

Step-by-step trace of the most important runtime path(s) for this topic.

Example:
1. User triggers `<action>` in `<QML file>` via `<signal/event>`
2. `<qinvokable>` in `<struct>` receives it
3. `<class>` calls `<service method>`
4. Result propagates back via `<mechanism>` to `<QML property/model>`

---

## 5. Core Classes & Their Contracts

For each Rust type or trait central to this topic:

### `TypeName` (`native/crates/<crate>/src/module.rs`)

- **Kind:** struct / enum / trait / cxx-qt backend object (base class `QObject` / `QAbstractListModel` / etc.)
- **Registered as QML type:** yes/no — where (`qml_element`, module URI)
- **Key properties:** list with types and whether notify signals exist
- **Key signals:** list with parameter types
- **Key invokables / methods:** list with brief purpose
- **Threading notes:** Qt thread / input thread / a named worker from `threads::start`; what it may wait on

---

## 6. QML Side

For each QML component central to this topic:

### `ComponentName.qml` (`path/to/ComponentName.qml`)

- **Type / base:** `Item`, `Rectangle`, `Popup`, custom type, etc.
- **Exposed properties:** list
- **Signals emitted:** list
- **Backend objects used:** which registered types or singletons it accesses
- **Notable patterns:** any non-obvious binding tricks, `Loader` usage, dynamic creation, etc.

---

## 7. Extension Points

How should an AI agent add new behaviour to this topic area?

- To add a new **[feature type]**: create/modify `<file>`, register via `<mechanism>`, expose via `<pattern>`; name the spec page and the guard tests that must change with it
- To add a new **QML component** that participates: follow `<pattern>` seen in `<example file>`
- Mandatory steps checklist (if any): e.g. "must add the file to `resources.qrc` and to section 2 of its program map page"

---

## 8. Conventions & Rules

Bullet list of non-obvious rules the agent MUST follow to avoid breaking things:

- Naming: e.g. the naming rules in `AGENTS.md`
- Threading: e.g. "start every thread through `core`'s threads module; every wait is bounded"
- Signal hygiene: e.g. "always emit `dataChanged` before returning from a call that mutates a model"
- Registration: e.g. "new QML types must be added to `qmldir` and `resources.qrc`"
- Error handling: e.g. "library crates return `Result<T, GremlinError>`; no `unwrap()` in program code"

---

## 9. Known Issues / TODOs

List any TODOs, FIXMEs, workarounds, or known fragility found in the relevant files, and the known gaps of the topic from section 10 of its program map page. Quote the comment and the file path.

---

## 10. Glossary

| Term | Meaning in this codebase |
|---|---|
| `<term>` | `<definition>` |

Only include terms that have a project-specific meaning different from Qt/Rust defaults.
```

---

## Output instructions

- Write the completed document above as your response. Do **not** include any preamble like "Here is the documentation" — output the Markdown directly.
- Replace every `<placeholder>` with real content drawn from the actual files you read.
- If a section genuinely has nothing to report (e.g. no known issues), write `None found.` rather than omitting the section.
- Code snippets must be real excerpts (≤ 20 lines each) from the actual source, not invented examples.
- The document must be self-contained: a reader with no access to the repo must understand the topic fully.