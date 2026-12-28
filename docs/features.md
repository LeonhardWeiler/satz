# Features

What each major feature does, how to start it and what is hard to find. The full list of features is in [comparison.md](comparison.md#was-satz-hat).

## Documents and autosave

Satz keeps every document in the browser and autosaves it while you work. It asks the browser never to delete them; while the browser refuses, the projects screen says so, and only a saved file is safe.

- **Start:** Ctrl Alt N or the projects screen opens the start screen with page formats, the example poster and booklet. Ctrl O opens a `.satz`, SVG, PDF or Figma file; dropping a file on the window does the same.
- **From another web app:** a page that opens Satz with `window.open` gets the message `'satz-ready'` and can then send 1 `.satz` `File` with `postMessage`. Satz asks before it opens the file.
- **SVG and PDF files** open as editable layers, but text becomes outlines. A font that is neither in the file nor added to Satz is replaced with Source Serif 4. Mesh and repeating gradients, GIF and WebP images, SVG filters other than a single blur or shadow, and masks too intricate to convert are left out; a message names what a file lost.
- **Figma files** open with a page for each frame and component; layers outside of them share 1 page. Text becomes outlines, components and instances become plain layers. Noise, glass, inner shadows and background blurs are left out; a message names them. A file with several pages is placed with its pages next to each other.
- **Hard to find:** only 1 Satz tab autosaves, whichever documents are open. Another tab shows "Not autosaving" until the first one closes, then it takes over and merges what the first tab saved in the same document with its own edits. Ctrl Alt Z opens the version history, and restoring a version is one undo step.

## Working together

- **Start:** Ctrl Alt O or the people button shares the project and gives 2 links. With one, others edit live; with the other they only see it live. Undo takes back only your own edits. You see the pointer, selection and caret of the others with their name; a click on their circle beside the button goes to their page. The dot on the button is filled while you are connected.
- **Hard to find:** without a connection you go on working, and your edits are sent with the next one. Opening the link again leads to the copy in your browser. Who only views can use "Make a copy" to get an own project that is not shared; it is also in the command palette. Fonts you added are sent along; for the others they work only in this project, so a copy or a saved `.satz` does not have them. "Stop sharing" ends both links for everyone and each keeps their copy. Your own name is set in the share dialog. The server deletes a project nobody opened for 90 days; the copies stay.

## Pages, spreads and masters

- **Start:** `.` opens the page overview; Ctrl Alt P adds a page. PgUp, PgDn, Home and End move between spreads.
- **Hard to find:** Ctrl Shift click on a master layer overrides it on the page. In the overview, Ctrl and Shift click and a dragged band select pages, and the selection drags to its new place. Shift G shows or hides the layout grids; guides are dragged from the rulers (Shift R).

## Drawing and arranging

- **Start:** the tools have one-letter keys: V move, F frame, R rectangle, O ellipse, L line, Y polygon, S star, P pen, T text, I eyedropper.
- **Hard to find:** Alt dragging a layer duplicates it, Shift keeps 45° steps and the ratio, Ctrl turns snapping off and Ctrl click picks a layer inside a group. Holding Alt shows the distances to the layers around. Dragging the centre of a layer onto another swaps their places. With two or more layers in a row, the gap between them shows in the panel and drags on the canvas.

## Paths

- **Start:** double-click a selected shape, or draw with the pen (P).
- **Hard to find:** Ctrl click on a point turns it smooth or back into a corner. Shift click adds points to the selection. The bucket fills or empties the area that lines enclose.

## Text

- **Start:** T and a click or drag makes a text frame. Ctrl Alt H and Ctrl Alt C switch it to auto height or auto fit; double-clicking a side handle does the same.
- **Hard to find:** a triple click selects the whole story. Text threads from the port on the right edge of a frame to another frame; double-clicking the port unthreads it. Tab types a tab outside table cells and Escape leaves the text. Ctrl Alt Shift N inserts the page number. A soft hyphen (Insert character) sets where a word may break and turns the dictionary off for that word. GREP styles in a text style give what a regular expression matches another style.

## Colour and output

- **Start:** the document's colour mode and ICC profile are in Settings (Ctrl ,). Ctrl Alt Y opens preflight, Ctrl Shift E exports.
- **Hard to find:** Export shows the preflight errors first when there are any. In preflight, the inks can be switched off one at a time to check separations, and a click on an issue shows its layer. CMYK values copy and paste as text.

## Interface

- **Start:** Ctrl K opens the command palette with every command, layer and page; ? lists the shortcuts, which can be changed in Settings.
- **Hard to find:** Shift W hides the whole interface and brings it back. Alt 1 and Alt 2 hide the side panels, F6 moves the focus between the areas. Fields take expressions and units such as `10+5` or `1cm`, and dragging a field's label scrubs its value. On a touch screen two fingers pinch to zoom and slide to pan.
