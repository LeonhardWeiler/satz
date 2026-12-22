# Satz im Vergleich

Stand 21.11.2026, Satz bei `a0cbfc8`. Verglichen mit Adobe InDesign, Affinity
(Publisher/Designer, seit 2025 eine App), QuarkXPress, Scribus, Figma, Penpot,
Canva und Adobe Illustrator. Die Funktionen der anderen Programme stammen aus
meinem Wissen über ihre aktuellen Versionen und sind nicht einzeln in den
Programmen nachgeprüft. „Hat Satz“ wurde im Code geprüft.

## Die Programme kurz

| Programm    | Zielgruppe                | Stärke gegenüber Satz                                                                                   |
| ----------- | ------------------------- | ------------------------------------------------------------------------------------------------------- |
| InDesign    | Verlage, Agenturen, Druck | Langdokumente (Bücher, Index, Fußnoten), verschachtelte Stile, Preflight-Profile, IDML, Skripte         |
| Affinity    | Grafiker, Selbständige    | Raster, Vektor und Layout in einer Datei, Live-Filter, IDML-Import, Datenzusammenführung                |
| QuarkXPress | Verlage                   | Ähnlich InDesign, plus HTML5-Export                                                                     |
| Scribus     | Open Source               | PDF/X und Farbseparation, Python-Skripte, Rendering-Frames (LaTeX)                                      |
| Figma       | UI-Design, Teams          | Echtzeit-Zusammenarbeit, Komponenten und Varianten, Bibliotheken, Plugins, Kommentare, Grid-Auto-Layout |
| Penpot      | Open-Source-Figma         | Flex- und Grid-Layout wie in CSS, Selbst-Hosting, SVG als Dateiformat                                   |
| Canva       | Laien, Marketing          | Vorlagen, Markenpaket, „Magic Resize“, Bild-KI, Hintergrund entfernen                                   |
| Illustrator | Vektorgrafik              | Pinsel, Formerstellung, variable Strichbreiten, Verlaufsgitter, Vektorisieren, Text auf Pfad            |

Satz hat davon schon: Musterseiten mit Überschreiben, verkettete
Rahmen, Knuth-Plass-Umbruch mit Silbentrennung (de, en, fr, it, es, nl),
Absatzumbruch-Optionen (Zeilen zusammenhalten, Absatz nicht trennen, mit
nächstem zusammenhalten), Aufzählungen und Nummerierung, Tabulatoren
mit Füllzeichen, Initialen, Einzüge, Tabellen, Inhaltsverzeichnis,
verankerte Objekte, maximale Zeilenzahl, Versalhöhe als Rahmenoberkante,
Grundlinienraster, Spalten, Text- und Absatzstile mit GREP-Stilen, Hoch-
und Tiefstellung, Grundlinienversatz, OpenType-Features, Achsen variabler
Schriften, Glyphenpalette, Suchen und Ersetzen, Textumfluss um Objekte
(umfließen, überspringen), lokale Schriften und WOFF/WOFF2, CMYK,
Volltonfarben, eigene CMYK-Profile, Überdrucken, Farbvariablen mit Modi,
Separationen, Farbauftrag, Gamut-Warnung, PDF/X-4 und X-1a mit Beschnitt und
Schnittmarken, PDF-Seitenbereich und JPEG-Neuberechnung, PNG- und JPEG-Export,
Verpacken als ZIP, SVG, PDF und Figma als Vektoren öffnen und platzieren,
Versionsverlauf, Abschnitte mit eigener Seitennummerierung, Seiten verschieben,
Auto Layout, Constraints, Masken, boolesche Operationen, Pfadbearbeitung mit
Fülleimer, Spiegeln, Pipette, Bild füllen und einpassen, gestrichelte,
gepunktete, wellige und Zickzack-Linien, Text in Konturen, Bildzuschnitt
und Bildanpassung, Hilfslinien, Snapping mit Abständen, Befehlspalette,
frei belegbare Tastenkürzel, offline als PWA.

## Was Satz hat

### Documents and files

- Start screen with page formats, orientation, page count, custom sizes and the example poster and booklet
- New, open, save and rename `.satz` files; drag and drop of documents and images
- Autosave in the browser, kept across reloads with its unsaved mark; only 1 tab autosaves, another shows "Not autosaving", warns before it closes with unsaved edits and takes over once the first closes, merging the edits of both
- Version history from the document's own history since it was opened; saved files hold only the state; each version names the page it changed and previews on the canvas, restoring one is undoable
- Installs as an app and works offline
- Fonts: bundled, uploaded TTF, OTF, WOFF and WOFF2, and the fonts of the computer; missing fonts are found there

### Pages, spreads and masters

- Add, duplicate, reorder and delete pages with undo; page size per page
- Facing pages as spreads from a first right page; layers across the spine
- Page overview with thumbnails and a master column; a click opens a page or master, Ctrl and Shift click and a dragged band select them, the selection drags to its new place; assign masters
- Masters and master spreads with left and right pages, prefixes and page numbers counted per section
- Override master layers on a page and reset them
- Layout grids with presets, guides from the rulers, snapping to page, guides and layers

### Layers and shapes

- Rectangle with per-corner radius, ellipse as arc or ring, polygon, star, line with arrows, pen paths, frames, text
- Path edit mode: move, add, delete, smooth or corner points, marquee and shift selection of points, a bucket that fills or empties the areas that lines enclose
- Group, ungroup, masks, booleans (union, subtract, intersect, exclude), flatten shapes and text to outlines
- Move, resize, rotate, flip, align, distribute, swap places by dragging centres; the gap between layers in a row shows in the panel and drags on the canvas
- Auto layout with direction, gap, padding, alignment, hug, fill and absolute children; a frame that would hug only filling layers turns fixed with a note; constraints in frames
- Layers tree with drag and drop, hide, lock, rename and keyboard navigation; a locked layer stays put when the canvas, the arrow keys, align or flip change its selection, the panel still edits it
- Copy, paste, duplicate, alt-drag, eyedropper; text cut or copied within a text keeps its formatting, styles and swatches
- Distances on alt, smart guides, snapping that ctrl turns off

### Paint

- Several fills and strokes per layer: solid, linear and radial gradients, images
- Stroke weight (or one per side of rectangles and frames), alignment, joins, caps, dashed and dotted lines
- Opacity, blend modes, shadows and blur
- RGB and CMYK documents, spot colours with tints, swatches, an uploaded CMYK ICC profile or FOGRA51; CMYK values copy and paste as text
- A colour wheel in the picker for harmonies (complementary, analogous, triadic, split complementary, square), each colour picked or all added as swatches
- Variables (colour, number, font, boolean) in collections with modes per frame and page; text shows only where its boolean condition is true

### Images

- SVG, PDF and Figma files open as a document or are placed as editable layers
- Place at their ppi, crop in the frame, fit, fill or cover, adjust brightness, contrast and saturation
- Embedded in the document or, per document, linked to their files (Chromium): read again on the next visit, followed when the file changes, relinked when gone, embedded on demand

### Text

- Frames that are auto width, auto height (with a min height) or fixed; fit frame to text
- Fonts, size, leading, tracking, case, decoration, OpenType features, variable font axes, indents, alignment, tab stops with alignment and leaders (Tab types a tab outside table cells, Escape leaves the text)
- Knuth-Plass line breaking, hyphenation per language, baseline grid, columns with column rules, paragraph shading, insets, vertical alignment, max lines, trim
- Text styles with GREP styles (what a regular expression matches in their paragraphs takes another text style), special characters, lorem ipsum, find and replace across stories
- Table of contents from the paragraphs of chosen text styles, one level each, with dot leaders and page numbers; updates on demand
- Anchored objects: layers pasted into a text sit in its line or keep their offset to their character, and follow it onto other pages
- Tables of text cells whose rows grow to their text; insert and delete rows and columns, merge and split cells, set column widths and row heights, Tab to the next cell
- Threaded frames across pages, text wrap around or jumping over layers with separate horizontal and vertical offsets

### Output

- PDF export as screen, PDF/X-4 or PDF/X-1a, every page or a range
- PNG and JPEG export, a package as zip
- Preflight: bleed, image resolution, separations, ink coverage and gamut

### Interface

- Command palette (ctrl k), editable keyboard shortcuts, help overlay
- Quick edit bar above the selection
- Resizable panels, hide panels, interface or rulers, length unit setting
- Fields take expressions with units, arrow steps and label scrubbing

## Was fehlt

Wert für Satz: **hoch** = typische Aufgaben im Ziel (Plakat, Broschüre, Druck)
scheitern ohne die Funktion; **mittel** = spart viel Zeit oder fällt Profis auf;
**niedrig** = nett, nischig oder außerhalb des Ziels. „Liste“ zeigt, wo der Punkt
am 05.10.2026 stand: B = geplant.

### Text und Typografie

| Funktion                                                      | Wer hat sie                              | Wert    | Liste     |
| ------------------------------------------------------------- | ---------------------------------------- | ------- | --------- |
| Rechtschreibprüfung                                           | alle außer Penpot                        | hoch    |           |
| Zeichenformate getrennt von Absatzformaten, „nächstes Format“ | InDesign, Affinity, Quark, Scribus       | mittel  |           |
| Manuelles Kerning                                             | alle Layoutprogramme                     | mittel  |           |
| Optischer Randausgleich, hängende Interpunktion               | InDesign, Affinity                       | mittel  |           |
| Spaltenspannende Absätze, ausgeglichene Spalten               | InDesign, Affinity                       | mittel  |           |
| Text auf Pfad                                                 | InDesign, Affinity, Scribus, Illustrator | mittel  |           |
| Fußnoten und Endnoten                                         | InDesign, Affinity, Quark                | mittel  |           |
| Textvariablen (Datum, Dateiname, Kapitel)                     | InDesign, Affinity                       | mittel  | B (Datum) |
| Text aus Word, RTF, Markdown platzieren                       | InDesign, Affinity, Quark, Scribus       | mittel  |           |
| Absatzlinien und -schattierung, Rahmen um Absätze             | InDesign, Affinity                       | niedrig |           |
| Index, Querverweise, lebende Kolumnentitel                    | InDesign, Affinity                       | niedrig |           |
| Bedingter Text                                                | InDesign                                 | niedrig | B         |
| Textmodus-Editor (Story Editor)                               | InDesign                                 | niedrig |           |
| Vertikaler Text, Rechts-nach-links                            | InDesign ME, Affinity (teilweise)        | niedrig |           |

### Formen, Pfade und Bilder

| Funktion                                                        | Wer hat sie                          | Wert    | Liste |
| --------------------------------------------------------------- | ------------------------------------ | ------- | ----- |
| Neigen (Scheren)                                                | InDesign, Affinity, Illustrator      | mittel  |       |
| Freihand-Bleistift und Pinsel                                   | Figma, Affinity, Illustrator, Penpot | mittel  |       |
| Effekte: Schatten innen, Schein, Hintergrundunschärfe, Rauschen | Figma, Affinity, InDesign            | mittel  |       |
| Verknüpfte Bilder mit Neu-Verknüpfen                            | InDesign, Affinity, Quark, Scribus   | mittel  | B     |
| Freistellungspfad aus Alphakanal, Beschneidungspfad             | InDesign, Affinity                   | mittel  |       |
| PSD, TIFF platzieren                                            | InDesign, Affinity, Quark, Scribus   | mittel  |       |
| Schritt und Wiederholen, Raster aus Kopien                      | InDesign, Affinity, Figma (Plugins)  | mittel  |       |
| Bild in Rahmen kacheln                                          | Figma, InDesign, Affinity            | niedrig |       |
| Formerstellung durch Ziehen über Flächen                        | Illustrator, Affinity                | niedrig |       |
| Variable Strichbreite, Pinselspitzen                            | Illustrator, Affinity                | niedrig |       |
| Eckenglättung (Squircle)                                        | Figma                                | niedrig |       |
| Kegel- und Rautenverlauf, Verlaufsgitter                        | Figma, Affinity, Illustrator         | niedrig |       |
| Hintergrund entfernen, Bild vektorisieren                       | Canva, Illustrator, Affinity         | niedrig |       |
| Transformation wiederholen                                      | InDesign, Illustrator, Affinity      | niedrig |       |

### Dokument und Layout

| Funktion                                                                  | Wer hat sie                          | Wert    | Liste      |
| ------------------------------------------------------------------------- | ------------------------------------ | ------- | ---------- |
| Objektformate (gespeicherte Füllung, Kontur, Effekte, Textrahmenoptionen) | InDesign, Figma (Styles), Affinity   | mittel  |            |
| Komponenten und Instanzen, Bibliotheken                                   | Figma, Penpot, Affinity (Symbole)    | mittel  |            |
| Auto Layout mit Umbruch (Wrap) und Grid-Layout                            | Figma, Penpot                        | mittel  |            |
| Formatwechsel mit Anpassung (Magic Resize, Liquid Layout)                 | Canva, InDesign                      | mittel  |            |
| Datenzusammenführung (Serienbrief aus CSV)                                | InDesign, Affinity, Scribus (Skript) | mittel  |            |
| Mehrere offene Dokumente, Projektübersicht                                | alle                                 | mittel  | B          |
| Kommentare, Echtzeit-Zusammenarbeit                                       | Figma, Penpot, Canva                 | mittel  | B (Server) |
| Ebenen über das ganze Dokument (wie InDesign-Ebenen)                      | InDesign, Affinity, Scribus          | niedrig |            |
| Buchdateien aus mehreren Dokumenten                                       | InDesign, Affinity                   | niedrig |            |
| Skripte und Plugins                                                       | InDesign, Scribus, Figma, Penpot     | niedrig |            |

### Farbe und Druck

| Funktion                                                                                | Wer hat sie                        | Wert    | Liste |
| --------------------------------------------------------------------------------------- | ---------------------------------- | ------- | ----- |
| SVG-Export                                                                              | alle                               | mittel  |       |
| Druckermarken über Schnittmarken hinaus: Passermarken, Farbkontrollstreifen, Seiteninfo | InDesign, Affinity, Quark, Scribus | mittel  |       |
| Druckbögen statt Seiten im PDF                                                          | InDesign, Affinity, Quark, Scribus | mittel  |       |
| Interaktives PDF: Links, Lesezeichen aus Überschriften                                  | InDesign, Affinity, Quark, Scribus | mittel  |       |
| Barrierefreies PDF (getaggt, Alternativtexte)                                           | InDesign, Affinity                 | mittel  |       |
| Ausschießen (Broschürendruck)                                                           | InDesign, Affinity                 | mittel  |       |
| EPUB- und HTML-Export                                                                   | InDesign, Quark                    | niedrig |       |
| Preflight-Profile, Live-Preflight mit Regeln                                            | InDesign                           | niedrig |       |
| Farbmischung aus Volltonfarben (Mixed Ink)                                              | InDesign                           | niedrig |       |

### Import und Austausch

| Funktion                  | Wer hat sie                          | Wert    | Liste |
| ------------------------- | ------------------------------------ | ------- | ----- |
| IDML-Import               | Affinity, Quark, Scribus (teilweise) | mittel  |       |
| PDF öffnen und bearbeiten | Affinity, Quark, Scribus             | niedrig |       |

## Empfehlung

Die größten Lücken für Plakat und Broschüre, nach Wert und Aufwand. Die
Empfehlungen 1–7 vom 02.10. (Absatzumbruch-Optionen, Tabulatoren, Spiegeln und
Pipette, Bild einpassen, Überdrucken, Abschnitte, PDF-Optionen) sind umgesetzt.

1. **Rechtschreibprüfung**: Der Browser kann sie im Texteditor nicht, weil Satz den
   Text selbst setzt. Eine Wortliste pro Sprache (Hunspell-Daten) in der Engine
   wäre der Weg; die Silbentrennung kennt die Sprachen schon.
2. **Zeichenformate**: Hervorhebungen werden heute pro Textstelle gesetzt und
   lassen sich nicht gemeinsam ändern.
3. **Manuelles Kerning**: Plakattitel brauchen es zwischen einzelnen Buchstaben.
4. **Schatten innen und Neigen**: klein, und Nutzer aus Figma oder Illustrator
   erwarten sie.

Bewusst nicht empfohlen: Skripte, Buchdateien, EPUB, Verlaufsgitter,
Vektorisieren. Sie kosten viel und passen nicht zum Ziel „Plakat und Broschüre“.
