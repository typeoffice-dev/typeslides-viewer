# The deck that did not build: the slide area's list of errors (viewer.md 「빌드와 오류」 빌드하지
# 못함). Each error is one sentence chosen by its diagnostic code ($code), which may count what the
# diagnostic names ($count), never the builder's own text, and where it stands: the slide and the
# element by its words or by its area ($area).

viewer-diagnostic = { $code ->
    [syntax] The source has a syntax error.
    [module-unresolved] A module the source imports cannot be found.
    [component-unknown] The source uses a component that does not exist.
    [prop-unknown] A property the component does not have is set.
    [prop-conflict] Properties that cannot be used together are set.
    [value-invalid] A property has a value it cannot take.
    [child-not-allowed] An element stands where it is not allowed.
    [child-ambiguous] It is unclear which place an element belongs to.
    [child-count] An element has too many or too few children.
    [text-not-allowed] Text stands where text is not allowed.
    [unit-missing] A value has no unit.
    [unit-invalid] A value has a unit it cannot take.
    [value-range] A value is out of its range.
    [enum-invalid] A value is not one of the choices.
    [colour-invalid] A colour value cannot be read.
    [required-missing] A required property is missing.
    [adjust-partial] Only some of a shape's adjustments are set.
    [adjust-unknown] An adjustment the shape does not have is set.
    [layout-unknown] A slide layout that does not exist is used.
    [placeholder-unpaired] A placeholder has no match in its layout.
    [key-duplicate] Two elements have the same key.
    [reference-dangling] A reference points to an element that does not exist.
    [chart-range-outside] A chart range reaches past its data.
    [asset-missing] A file the presentation uses is missing.
    [preserved-invalid] Preserved content cannot be read.
    [part-invalid] The content of a part cannot be read.
    [library-invalid] The library cannot be read.
    [design-unknown] A design that does not exist is used.
    [design-alias] A design is used by another name.
    [design-content-hidden] { $count ->
        [one] { $count } item of content is not shown in this design.
       *[other] { $count } items of content are not shown in this design.
    }
    [design-needs-contract] This design needs a newer version of its component.
    [frame-in-box] An element inside a layout box has its own position.
    [layout-estimated] The layout was estimated.
    [layout-overflow] Content overflows its box.
    [layout-off-slide] An element lies outside the slide.
    [layout-overlap] Elements overlap.
    [gap-below-limit] The gap of a layout is too small to keep its items in order.
    [layout-items-overflow] Items overflow their layout.
    [layout-items-shrunk] Items are smaller than their size for lack of room.
    [font-substituted] A font is missing and another is drawn in its place.
    [density] The slide holds too much content.
    [style-divergent] A format differs from the other slides.
    [override-redundant] A format is set to the value it already has.
    [hex-theme] A colour value is written in place of a theme colour.
    [contrast-low] Text has low contrast with its background.
    [contrast-theme-slot] A theme colour pair has low contrast.
    [letter-spacing-cjk] CJK text has letter spacing it should not have.
    [line-pitch-tight] The line spacing is too tight.
    [alignment-drift] Elements are slightly out of alignment.
    [size-unanchored] A text size is not one of the set sizes.
    [repetition-run] Too many slides of one form follow one another.
    [rhythm-breathing-dense] Dense slides follow one another with no pause.
    [plan-invalid] The plan file cannot be read.
    [plan-slide-missing] A slide in the plan is missing.
    [plan-slide-unplanned] A slide is not in the plan.
    [plan-title-mismatch] A slide title differs from the plan.
    [morph-unpaired] An element has no match for its morph.
    [deck-types-stale] The source's type definitions are out of date.
    [alt-text-missing] A picture has no alternative text.
    [slide-title-missing] A slide has no title.
    [slide-title-duplicate] Two slides have the same title.
    [reading-order] The reading order differs from what is seen.
    [table-header-missing] A table has no header row.
    [comparison-unequal] Compared items differ in length.
    [focus-competing] Several elements compete for attention.
    [term-variant] A term is written in more than one way.
    [term-translation] A term's translation differs from the glossary.
    [term-spelling-split] One term is spelt in more than one way.
    [glossary-invalid] The glossary cannot be read.
    [data-missing] A data file is missing.
    [data-format] A data file's format cannot be read.
    [data-encoding] A data file's encoding cannot be read.
    [data-ref-invalid] A data reference is not valid.
    [data-column-missing] A column the data does not have is used.
    [data-value-missing] The data has an empty value.
    [data-value-error] The data has an error value.
    [data-type] A data value is of the wrong kind.
    [footnote-unplaced] A footnote has no place to go.
    [agenda-highlight-unknown] The agenda item to highlight does not exist.
    [translation-missing] A translation is missing.
    [translation-stale] A translation is older than its source.
    [override-unresolved] A variant override has nothing to apply to.
    [variant-invalid] A document variant cannot be read.
    [library-update-available] A newer library version is available.
    [library-version-unknown] A library version that does not exist is pinned.
    [library-text-missing] A library component's text is missing.
    [kit-invalid] A kit cannot be read.
    [batch-invalid] The batch settings do not match the presentation or the data.
    [batch-value-type] A batch row's value does not fit its variable.
    [batch-name-duplicate] Two batch rows make the same file name.
    [batch-range-below] There is a value just below the batch range.
    [lint-import-scope] A module is imported that may not be imported.
    [lint-statement-subset] The source uses a statement form it may not use.
    [lint-expression-subset] The source uses an expression form it may not use.
    [lint-convenience-first] A convenience component could write this.
    [lint-library-first] A library component could write this.
    [lint-map-key] Elements made from a list have no key.
    [import-renamed] A module imports a package by its earlier name.
   *[other] The source has a problem.
}
viewer-element-area = { $area ->
    [slide] Slide
    [shape] Shape
    [drawing] Picture
    [text] Text
    [table] Table
    [theme] Theme
    [timing] Animation
    [media] Media
    [chart] Chart
    [diagram] Diagram
    [math] Equation
    [revision] Revision
   *[other] Element
}
