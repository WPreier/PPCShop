// Co-author: OpenAI Codex. Test acknowledgement only.
#set document(title: "ShopLab | Rücktritt · Withdrawal", author: "PPCShop")
#set page(paper: "a4", margin: 24mm)
#let job = json("/job.json")
#let style = job.layout
#set text(font: "Source Sans 3", size: if style == none { 12pt } else { style.size * 1pt }, fill: rgb("#173044"), lang: "de")
#let accent = rgb(if style == none { "#126659" } else { style.color })
#text(size: 18pt, weight: "bold")[PPC  /  ShopLab]
#v(8mm)
#block(width: 100%, fill: rgb("#ddf7ef"), inset: 12pt)[
  #text(fill: accent, weight: "bold")[TESTDOKUMENT  ·  SAMPLE ONLY]
]
#v(9mm)
#text(size: 22pt, weight: "bold")[Bestätigung des Rücktrittseingangs]
#v(4mm)
#if style != none and style.intro != "" [#style.intro] else [Wir haben Ihre Rücktrittserklärung zur Musterbestellung AU-2027-000001 erhalten. Diese Eingangsbestätigung enthält keine Aussage zur Prüfung oder Rückzahlung.
]
#v(9mm)
#line(length: 100%, stroke: 0.6pt + accent)
#v(9mm)
#set text(lang: "en")
#text(size: 22pt, weight: "bold")[Receipt of withdrawal notice]
#v(4mm)
We received your withdrawal notice for sample order AU-2027-000001. This acknowledgement confirms receipt only. Review and refund status are separate.
#if style != none [#style.note]
#v(1fr)
#text(size: 10pt, fill: accent)[Test-ID  ·  #job.id]
#parbreak()
#text(size: 10pt)[Kein echter Geschäftsvorgang. No actual transaction.]
