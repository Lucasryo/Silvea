---
name: page-accessibility-audit
description: Audit the accessibility of a whole web page or flow. Use to check keyboard-only use, focus order and focus return, accessible names, headings and landmarks, form errors, color contrast in both themes, text zoom, reduced motion, live updates announced to a screen reader, or before the release of a new page.
---

# Audit page accessibility

Read AGENTS.md, CLAUDE.md, the project's style guide and UI rules (modals,
menus, animation, color), then the rules of the requested area. Report first.
Apply only on an implementation request or in audit-tree apply mode.

A component audit checks one control. This audit checks the page a person
actually crosses. Use the running app through a browser tool (the
`chrome-devtools` tools when available); source reading alone does not prove
focus, contrast or announcements.

## Static leads

- click handlers on a `div` or `span`;
- buttons whose only content is an icon, with no accessible name;
- images with no `alt`, and inputs with no label;
- a removed focus outline with no visible replacement;
- a positive `tabindex`.

A hit is a lead. A clickable `div` inside a real button, or a fix in
the shared component, changes the verdict.

## Walk the page

Take the accessibility snapshot, then use the page with the keyboard only,
in every theme, at 320 px wide and at 200% zoom.

| Lens | Pass condition |
|---|---|
| Keyboard | Every action is reachable and operable with Tab, Enter, Space, arrows and Escape; nothing traps focus |
| Focus | The order follows the reading order; focus is visible; a sheet or menu takes focus on open and returns it on close; focus survives a partial page update |
| Names | Every control, icon button, input and image has a name that says what it does; a figure has its label |
| Structure | One `h1`, headings in order, landmarks for navigation and main, lists and tables marked as such |
| Forms | Each error is text tied to its field and announced; required and invalid states are exposed |
| Color | Text and control contrast meets WCAG AA in every theme; no meaning by color alone (status, up and down) |
| Live updates | A toast, a loading state or an async result is announced; a live list update does not steal focus |
| Motion | `prefers-reduced-motion` removes non-essential motion |
| Target | A touch target is at least 24 px and does not overlap its neighbor |
| Language | The page `lang` matches the rendered locale |

Fix a failure in the shared component when the component causes it, so
every page gains the repair. Record which pages were walked; never call the
app accessible from one page.

Rank by flow: sign in, onboarding, the main task, checkout. Report each
failure with the page, the step, the WCAG criterion, the owner component,
the repair and the proof (snapshot or screenshot).
