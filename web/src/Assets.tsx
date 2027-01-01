import { useState } from 'react'
import { FALLBACK } from './types'
import { createPortal } from 'react-dom'
import { ContextMenu } from './ContextMenu'
import { Button, Section, SectionLevel } from './controls'
import { useEditor, type Editor } from './editor'
import { Icon } from './icons'
import { addFonts, canFindFonts, findFonts, readLocalFonts, relink, removeFont, useLocalFonts } from './file'
import { Swatches } from './Swatches'
import { TextStyles } from './Text'
import { Variables } from './Variables'
import './Assets.css'

export function Assets({ editor }: { editor: Editor }) {
  const fonts = useEditor(editor, (e) => e.snapshot.fonts)
  const missingFonts = useEditor(editor, (e) => e.snapshot.missingFonts)
  const lentFonts = useEditor(editor, (e) => e.snapshot.lentFonts)
  const locals = useLocalFonts()
  const [fontMenu, setFontMenu] = useState<DOMRect | null>(null)
  return (
    <SectionLevel value="h2">
      <div className="panel assets" role="tabpanel" aria-label="Assets" onPointerDownCapture={editor.gesture}>
        <Swatches editor={editor} />
        <Section title="Fonts" onAdd={(e) => (canFindFonts && !locals.length ? setFontMenu(e.currentTarget.getBoundingClientRect()) : addFonts(editor))}>
          {fontMenu &&
            createPortal(
              <ContextMenu
                anchor={() => fontMenu}
                side="bottom"
                label="Add font"
                onClose={() => setFontMenu(null)}
                items={[
                  { label: 'Font files…', run: () => addFonts(editor) },
                  { label: 'Use local fonts', run: () => void readLocalFonts(editor) },
                ]}
              />,
              document.body,
            )}
          <ul className="fonts">
            <li>
              <span className="swatch-name">{fonts[0]?.family}</span>
            </li>
            {fonts.slice(editor.engine.fontsBundled()).map((f) => (
              <li key={f.hash}>
                <span className="swatch-name" title={f.name}>
                  {f.name}
                </span>
                {lentFonts.includes(f.hash) ? (
                  <span title="This font belongs to the shared project and works only in it">
                    <Icon name="people" />
                  </span>
                ) : (
                  <Button variant="icon" label={`Remove ${f.name}`} tip="Remove font" onClick={() => void removeFont(editor, f.hash).catch((e: unknown) => editor.fail(`Could not remove ${f.name}: ${(e as Error).message}.`))} icon="minus" />
                )}
              </li>
            ))}
            {missingFonts.map(({ font }) => (
              <li key={font.hash} className="missing" title={`Missing: its text is set in ${FALLBACK.family}`}>
                {font.name}
              </li>
            ))}
          </ul>
          {canFindFonts && missingFonts.length > 0 && (
            <Button variant="secondary" onClick={() => void findFonts(editor)}>
              Find missing fonts on this computer
            </Button>
          )}
        </Section>
        <LinkedImages editor={editor} />
        <Variables editor={editor} />
        <TextStyles editor={editor} />
      </div>
    </SectionLevel>
  )
}

function LinkedImages({ editor }: { editor: Editor }) {
  const { links, images } = useEditor(editor, (e) => e.snapshot)
  const missing = Object.keys(links).filter((h) => !(h in images))
  const read = Object.keys(links).filter((h) => !missing.includes(h))
  if (!Object.keys(links).length) return null
  return (
    <Section title="Linked images">
      <ul className="fonts">
        {Object.entries(links).map(([hash, name]) => (
          <li key={hash} className={missing.includes(hash) ? 'missing' : undefined} title={missing.includes(hash) ? 'Missing: the layers it fills show empty' : undefined}>
            <span className="swatch-name" title={name}>
              {name}
            </span>
            {missing.includes(hash) && <Button variant="icon" label={`Relink ${name}`} tip="Relink" onClick={() => void relink(editor, hash)} icon="folder" />}
          </li>
        ))}
      </ul>
      {read.length > 0 && (
        <Button variant="secondary" onClick={() => editor.apply({ type: 'embed', images: read })}>
          Embed linked images
        </Button>
      )}
    </Section>
  )
}
