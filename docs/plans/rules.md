# Accessibility rule coverage map

This planning aid supports [ADR-0008](../adr/0008-reuse.md) and the [implementation sequence](rendered-ui.md). The source inventory covers 39 [JSX accessibility rules](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y#supported-rules) reviewed on 2026-12-18. The groups reflect our proposed division of work. Each source rule appears once.

The middle column names related checks in the [axe-core catalog](https://github.com/dequelabs/axe-core/blob/develop/doc/rule-descriptions.md). Coverage and defaults vary. For example, [p-as-heading](https://github.com/dequelabs/axe-core/blob/develop/lib/rules/p-as-heading.json) is experimental and targets paragraphs. A dash leaves the mapping open. Verify the installed versions and configuration before using this for an integration.

## Compare semantics with rendered context (9)

| JSX rule | Related axe checks | Review question or boundary |
| --- | --- | --- |
| [alt-text](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/alt-text.md) | image-alt, input-image-alt, object-alt, area-alt | Compare the image, caption and surrounding task with the accessible name. A reviewer determines decorative intent. |
| [anchor-ambiguous-text](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/anchor-ambiguous-text.md) | identical-links-same-purpose | Group repeated link text by destination and containing section. Compare purposes in context. |
| [control-has-associated-label](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/control-has-associated-label.md) | button-name, label, select-name, label-content-name-mismatch | Compare visible label words and the focused control's computed name. Treat icon-only controls separately. |
| [heading-has-content](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/heading-has-content.md) | empty-heading, heading-order, p-as-heading | Check visually similar titles in sibling groups for missing or inconsistent heading levels. |
| [img-redundant-alt](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/img-redundant-alt.md) | image-redundant-alt | Show repeated content across alt text, adjacent captions and link names. |
| [label-has-associated-control](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/label-has-associated-control.md) | label, form-field-multiple-labels | Follow the native association and distinguish the host from the focused internal field. |
| [media-has-caption](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/media-has-caption.md) | video-caption | Compare available tracks with loaded and displayed captions. Review accuracy separately. |
| [no-interactive-element-to-noninteractive-role](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/no-interactive-element-to-noninteractive-role.md) | aria-allowed-role | Compare native behavior, exposed role and actual input response. |
| [no-noninteractive-element-to-interactive-role](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/no-noninteractive-element-to-interactive-role.md) | aria-allowed-role | Check the promised role against name, state and expected keyboard behavior. |

## Observe interaction (8)

| JSX rule | Related axe checks | Review question or boundary |
| --- | --- | --- |
| [aria-activedescendant-has-tabindex](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/aria-activedescendant-has-tabindex.md) | aria-valid-attr-value | Compare arrow-key changes to the active descendant, AX relationship and visual selection while DOM focus stays on the host. |
| [click-events-have-key-events](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/click-events-have-key-events.md) | — | Compare declared outcomes for click and role-appropriate keys from equivalent reset states. |
| [interactive-supports-focus](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/interactive-supports-focus.md) | focus-order-semantics, nested-interactive | Record actual reachability, including arrow navigation in composite controls. |
| [mouse-events-have-key-events](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/mouse-events-have-key-events.md) | — | Compare hover and focus disclosure, persistence and dismissal. |
| [no-aria-hidden-on-focusable](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/no-aria-hidden-on-focusable.md) | aria-hidden-focus | Record actual focus and AX exposure before and after the transition. |
| [no-autofocus](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/no-autofocus.md) | — | Record unexpected focus changes during hydration and intentional ones in dialogs. |
| [no-noninteractive-tabindex](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/no-noninteractive-tabindex.md) | focus-order-semantics | Inspect unexpected stops in context. A scroll region may intentionally receive focus. |
| [tabindex-no-positive](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/tabindex-no-positive.md) | tabindex | Relate positive values to observed forward and reverse paths. |

## Start with an existing browser check (13)

| JSX rule | Related axe checks | Review question or boundary |
| --- | --- | --- |
| [anchor-has-content](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/anchor-has-content.md) | link-name | Show the visible content and computed name of an unnamed link. |
| [aria-props](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/aria-props.md) | aria-valid-attr | Validate generated property names. |
| [aria-proptypes](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/aria-proptypes.md) | aria-valid-attr-value | Check dynamic values and reference targets per state. |
| [aria-role](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/aria-role.md) | aria-roles | Show authored and exposed roles when they diverge. |
| [aria-unsupported-elements](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/aria-unsupported-elements.md) | aria-prohibited-attr, aria-allowed-attr | Check generated element and attribute combinations. |
| [autocomplete-valid](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/autocomplete-valid.md) | autocomplete-valid | Inspect the final token sequence. A valid token can still describe the wrong purpose. |
| [html-has-lang](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/html-has-lang.md) | html-has-lang | Record the document language after rendering. |
| [iframe-has-title](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/iframe-has-title.md) | frame-title, frame-title-unique | Separate the frame name from coverage of its contents. |
| [lang](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/lang.md) | valid-lang, html-lang-valid | Check language codes on the document and its parts. |
| [no-distracting-elements](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/no-distracting-elements.md) | blink, marquee | Use existing checks for legacy tags. Probe animation preferences separately. |
| [role-has-required-aria-props](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/role-has-required-aria-props.md) | aria-required-attr | Check required attributes in each observed state. |
| [role-supports-aria-props](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/role-supports-aria-props.md) | aria-allowed-attr | Check allowed attributes for the effective role. |
| [scope](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/scope.md) | scope-attr-valid, td-headers-attr | Separate attribute placement from relationships between headers and data cells. |

## Keep the primary check in source (6)

| JSX rule | Related axe checks | Review question or boundary |
| --- | --- | --- |
| [anchor-is-valid](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/anchor-is-valid.md) | link-name | Check router intent in source. A name check alone says little about navigation. |
| [no-access-key](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/no-access-key.md) | accesskeys | Keep shortcut policy in source. A duplicate-key check cannot identify every OS conflict. |
| [no-noninteractive-element-interactions](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/no-noninteractive-element-interactions.md) | — | Use source information to distinguish delegation from an intended control. |
| [no-redundant-roles](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/no-redundant-roles.md) | — | Keep implementation redundancy in lint. |
| [no-static-element-interactions](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/no-static-element-interactions.md) | — | Use event props to identify candidates when source is available. |
| [prefer-tag-over-role](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/prefer-tag-over-role.md) | — | Prefer source review for native alternatives. |

## Deprecated upstream (3)

| JSX rule | Related axe checks | Review question or boundary |
| --- | --- | --- |
| [accessible-emoji](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/accessible-emoji.md) | — | Ask about meaning in context when symbols carry information. |
| [label-has-for](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/label-has-for.md) | label | Prefer label-has-associated-control and include wrapping labels. |
| [no-onchange](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y/blob/main/docs/rules/no-onchange.md) | — | Consider unexpected context changes separately. |
