#import "@preview/payqr-swiss:0.6.0": swiss-qr-bill

#set page(
  paper: "a4",
  margin: 10mm,
)

#set text(font: "Roboto")

#align(right)[
  #image(
    "logo.svg",
    width: 45mm,
  )
]
#set text(size: 9pt)

// Address lines; empty lines are skipped and the country is left out for
// domestic (CH) addresses, as Swiss Post recommends.
#let address(name, street, building, postal-code, city, country) = {
  let lines = (
    name,
    (street + " " + building).trim(),
    (postal-code + " " + city).trim(),
  )
  if upper(country.trim()) != "CH" {
    lines.push(country)
  }
  lines.filter(line => line.trim() != "").join(linebreak())
}

// Envelope window (Swiss C5/C4, window right). Measured from the page's
// top-left corner; adjust to your envelopes.
#let window-x = 118mm
#let window-y = 50mm
#let window-width = 82mm
#let window-height = 45mm
#let page-margin = 10mm

// Billing address, positioned to show through the envelope window. Long
// lines wrap at the window width.
#place(
  top + left,
  dx: window-x - page-margin,
  dy: window-y - page-margin - 5mm,
)[
  #text(size: 7pt)[*Rechnungsadresse*]
]
#place(
  top + left,
  dx: window-x - page-margin,
  dy: window-y - page-margin,
)[
  #block(width: window-width, height: window-height, clip: true)[
    #address(
      "{{debtor-name}}",
      "{{debtor-street}}",
      "{{debtor-building}}",
      "{{debtor-postal-code}}",
      "{{debtor-city}}",
      "{{debtor-country}}",
    )
  ]
]

// Left column: kept narrower than the gap to the window so nothing runs
// underneath it.
#let left-column = block(width: 85mm)[
  *Rechnungssteller*

  #address(
    "{{creditor-name}}",
    "{{creditor-street}}",
    "{{creditor-building}}",
    "{{creditor-postal-code}}",
    "{{creditor-city}}",
    "{{creditor-country}}",
  )

  *Kunde*

  #address(
    "{{client-name}}",
    "{{client-street}}",
    "{{client-building}}",
    "{{client-postal-code}}",
    "{{client-city}}",
    "{{client-country}}",
  )
]

// Show the left column, then continue below the window however short the
// column is. Measuring the column (instead of a position after it) keeps the
// layout stable: the added space never moves what is measured.
#context {
  let top = here().position().y
  let bottom = top + measure(left-column).height
  let window-bottom = window-y + window-height
  left-column
  if bottom < window-bottom {
    v(window-bottom - bottom)
  }
}

#let notes = "{{notes}}"
#if notes.trim() != "" {
  block(width: 90%, inset: (top: 2em))[
    = Bemerkungen

    #notes
  ]
}

#block(width: 90%, inset: (top: 2em))[
  = Leistungen

  #table(
    inset: 1em,
    columns: (1fr, auto, auto, auto, auto),
    align: (x, y) => if x < 2 { left } else { right },
    stroke: (x, y) => if y == 0 {
      (bottom: 1pt + black)
    } else if y > 0 and {{table-rows}} > 0 and y == {{table-rows}} {
      (top: 0.5pt + black, bottom: 2pt + black)
    } else {
      (bottom: 0.2pt + black)
    },
    table.header([*Beschreibung*], [*Typ*], [*Anzahl*], [*Preis*], [*Total (CHF)*]),
    {{table-contents}}
  )
]

// The QR bill fills the bottom 105mm of the page. If the content above ends
// inside that strip (plus a small gap), move the QR bill to the next page.
// The marker is measured instead of the check itself: the page break would
// move the check's own position and the layout would never converge.
#metadata(none) <content-end>
#context {
  let qr-bill-top = page.height - 105mm
  if locate(<content-end>).position().y > qr-bill-top - 5mm {
    pagebreak()
  }
}

#place(
  bottom + left,
  dx: -10mm,
  dy: 10mm,
)[
  #swiss-qr-bill(
    account: "{{account}}",
    creditor-name: "{{creditor-name}}",
    creditor-street: "{{creditor-street}}",
    creditor-building: "{{creditor-building}}",
    creditor-postal-code: "{{creditor-postal-code}}",
    creditor-city: "{{creditor-city}}",
    creditor-country: "{{creditor-country}}",
    amount: {{amount}},
    currency: "{{currency}}",
    debtor-name: "{{debtor-name}}",
    debtor-street: "{{debtor-street}}",
    debtor-building: "{{debtor-building}}",
    debtor-postal-code: "{{debtor-postal-code}}",
    debtor-city: "{{debtor-city}}",
    debtor-country: "{{debtor-country}}",
    reference-type: "{{reference-type}}",
    reference: "{{reference}}",
    additional-info: "{{additional-info}}",
    language: "de",
  )
]
