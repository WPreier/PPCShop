// Co-author: OpenAI Codex. Version 3.
// Vorlage für alle Belege von PPCShop (ppc-docgen, ShopPlan Kap. 12).
// Fassung 3 (Deutsch und Englisch). Daten kommen aufbereitet aus Rust (/daten.json, crate
// ppc-docgen, Modul ansicht); hier wird nur gesetzt, nicht gerechnet.
//
// Gestaltung (Auslegung bis zur Vorgabe durch PPC, Kap. 23): Schrift
// Source Sans 3, Akzentfarbe unten, Wortmarke statt Logo, Anschriftfeld
// nach DIN 5008 Form B (Fensterkuvert DL/C5 links).

#let d = json("/daten.json")
// Beschriftung in der Sprache des Belegs.
#let t(de, en) = if d.sprache == "en" { en } else { de }
#let farbe = rgb(if d.layout == none { "#1f4e79" } else { d.layout.color })
#let grau = rgb("#5a5a5a")
#let linie = 0.5pt + rgb("#b0b0b0")

#set document(
  title: d.titel + " " + d.nummer,
  author: d.verkaeufer.zeilen.at(0),
  date: datetime(year: d.jahr, month: d.monat, day: d.tag),
)
#set text(font: "Source Sans 3", size: if d.layout != none { d.layout.size * 1pt } else if d.art == "auftragsbestaetigung" { 11pt } else { 10pt }, lang: d.sprache, region: t("AT", "GB"))
#set par(justify: false, leading: 0.55em)

// E-Rechnung einbetten (PDF/A-3b, AFRelationship /Alternative).
#for name in d.eingebettet {
  pdf.attach(
    name,
    read("/" + name, encoding: none),
    relationship: "alternative",
    mime-type: "text/xml",
    description: if name == "factur-x.xml" {
      "Factur-X/ZUGFeRD EN 16931 (UN/CEFACT CII)"
    } else {
      "ebInterface 6.1"
    },
  )
}

#set page(
  paper: "a4",
  margin: (left: 25mm, right: 20mm, top: 20mm, bottom: 32mm),
  footer: context [
    #set text(size: 8pt, fill: grau)
    #line(length: 100%, stroke: linie)
    #v(-0.4em)
    #grid(
      columns: (1fr, 1fr, 1fr, auto),
      column-gutter: 4mm,
      ..d.fuss.map(spalte => spalte.join[\ ]),
      align(right)[
        #t("Seite", "Page") #counter(page).display() #t("von", "of") #counter(page).final().first() \
        #d.nummer
      ],
    )
  ],
)

// Kopf: Wortmarke rechts (Logo folgt, Kap. 23).
#place(top + right, align(right)[
  #text(size: 22pt, weight: "bold", fill: farbe)[PPC] \
  #text(size: 9pt, fill: grau)[#d.verkaeufer.zeilen.at(0)]
])

// Anschriftfeld (DIN 5008 Form B: 45 mm von oben, 85 × 45 mm) und Angaben rechts.
#place(top + left, dy: 25mm, block(width: 85mm, height: 45mm)[
  #text(size: 7pt, fill: grau)[#d.absender]
  #v(1.5mm)
  #text(size: 10pt)[#d.kaeufer.zeilen.join[\ ]]
])
#place(top + right, dy: 25mm, block(width: 75mm)[
  #set text(size: 9.5pt)
  #grid(
    columns: (auto, 1fr),
    row-gutter: 0.45em,
    column-gutter: 3mm,
    ..d.kopf.map(p => (text(fill: grau)[#p.text], align(right)[#p.wert])).flatten(),
  )
])
#v(72mm)

#text(size: 16pt, weight: "bold", fill: farbe)[#d.titel #d.nummer]
#v(0.4em)
#d.einleitung
#v(0.6em)

#if d.lieferadresse != none [
  #text(fill: grau)[#t("Lieferanschrift:", "Delivery address:")] #d.lieferadresse.zeilen.join(", ")
  #v(0.4em)
]

// Positionen.
#let kopfzelle(inhalt, rechts: false) = {
  set text(weight: "bold", fill: white, size: 9.5pt)
  if rechts { align(right, inhalt) } else { inhalt }
}
#let zeile-inhalt(z) = [
  #z.bezeichnung
  #for zu in z.zusatz [ \ #text(size: 9pt, fill: grau)[#zu]]
]

#if d.zeilen.len() > 0 {
  if d.mit_preisen {
    table(
      columns: (8mm, 25mm, 1fr, 13mm, 13mm, 21mm, 14mm, 21mm),
      stroke: (x, y) => if y == 0 { none } else { (bottom: linie) },
      fill: (x, y) => if y == 0 { farbe },
      inset: (x: 1mm, y: 1.6mm),
      table.header(
        kopfzelle[#t("Pos.", "No.")], kopfzelle[#t("Art.-Nr.", "Item no.")], kopfzelle[#t("Bezeichnung", "Description")],
        kopfzelle(rechts: true)[#t("Menge", "Qty")], kopfzelle[#t("Einh.", "Unit")],
        kopfzelle(rechts: true)[#t("Preis/Einh. €", "Unit price €")], kopfzelle(rechts: true)[#t("USt", "VAT")],
        kopfzelle(rechts: true)[#t("Betrag €", "Amount €")],
      ),
      ..d.zeilen.map(z => (
        z.nr, text(size: 9.5pt)[#z.artikelnummer], zeile-inhalt(z),
        align(right)[#z.menge], z.einheit, align(right)[#z.einzelpreis],
        align(right)[#z.steuer], align(right)[#z.betrag],
      )).flatten(),
    )
  } else {
    table(
      columns: (8mm, 26mm, 1fr, 16mm, 14mm),
      stroke: (x, y) => if y == 0 { none } else { (bottom: linie) },
      fill: (x, y) => if y == 0 { farbe },
      inset: (x: 1mm, y: 1.6mm),
      table.header(
        kopfzelle[#t("Pos.", "No.")], kopfzelle[#t("Art.-Nr.", "Item no.")], kopfzelle[#t("Bezeichnung", "Description")],
        kopfzelle(rechts: true)[#t("Menge", "Qty")], kopfzelle[#t("Einh.", "Unit")],
      ),
      ..d.zeilen.map(z => (
        z.nr, text(size: 9.5pt)[#z.artikelnummer], zeile-inhalt(z),
        align(right)[#z.menge], z.einheit,
      )).flatten(),
    )
  }
}

// Offene Posten der Mahnung.
#if d.posten.len() > 0 {
  table(
    columns: (1fr, 28mm, 28mm, 30mm),
    stroke: (x, y) => if y == 0 { none } else { (bottom: linie) },
    fill: (x, y) => if y == 0 { farbe },
    inset: (x: 1mm, y: 1.6mm),
    table.header(
      kopfzelle[#t("Beleg", "Document")], kopfzelle[#t("vom", "of")], kopfzelle[#t("fällig seit", "due since")],
      kopfzelle(rechts: true)[#t("offen €", "open €")],
    ),
    ..d.posten.map(p => (p.nummer, p.datum, p.faellig, align(right)[#p.offen])).flatten(),
  )
}

// Summen.
#if d.mit_preisen {
  v(0.3em)
  align(right, block(width: 90mm, grid(
    columns: (1fr, 28mm),
    row-gutter: 0.5em,
    ..d.summen.map(s => (s.text, align(right)[#s.wert])).flatten(),
    grid.cell(colspan: 2, line(length: 100%, stroke: 0.8pt + farbe)),
    text(weight: "bold", size: 11pt)[#d.zahlbar_text],
    align(right, text(weight: "bold", size: 11pt)[#d.zahlbar €]),
  )))
}

#for vermerk in d.vermerke [
  #v(0.3em)
  #text(weight: "bold")[#vermerk]
]

// Zahlung mit EPC-QR-Code und Zahlungsreferenz.
#v(0.8em)
#block(breakable: false, width: 100%, grid(
  columns: if d.zahlcode { (1fr, 30mm) } else { (1fr,) },
  column-gutter: 5mm,
  [
    #for z in d.zahlung [#z \ ]
    #if d.zahlhinweis [
      #v(0.3em)
      #t("Zahlungsreferenz (Verwendungszweck):", "Payment reference (remittance information):")
      #text(weight: "bold", size: 11pt)[#d.zahlungsreferenz_gruppiert] \
      #text(size: 9pt, fill: grau)[#t("Bitte geben Sie diese Referenz bei der Überweisung an.", "Please quote this reference with your bank transfer.")]
    ] else if d.zahlungsreferenz != "" [
      #v(0.3em)
      #text(size: 9.5pt, fill: grau)[#t("Referenz für Rückfragen:", "Reference for enquiries:") #d.zahlungsreferenz_gruppiert]
    ]
  ],
  ..if d.zahlcode {
    (align(center)[
      #image("/zahlcode.svg", width: 28mm, alt: t("EPC-QR-Code zum Bezahlen", "EPC QR code for payment"))
      #text(size: 7pt, fill: grau)[#t("Überweisung per Banking-App", "Transfer by banking app")]
    ],)
  } else { () },
))

#for h in d.hinweise [
  #v(0.4em)
  #text(size: 9.5pt)[#h]
]

#if d.eingebettet.len() > 0 [
  #v(0.6em)
  #text(size: 8.5pt, fill: grau)[#t("Eingebettete Rechnungsdaten:", "Embedded invoice data:") #d.eingebettet.join(t(" und ", " and ")) (PDF/A-3).]
]
#v(1fr)
#align(right, text(size: 6.5pt, fill: grau)[#t("Vorlage", "Template") #d.vorlage])
