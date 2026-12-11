import { definePlugin } from 'vite-plus/lint/plugins'
import dismissInPopover from './dismiss-in-popover.ts'
import messagePeriod from './message-period.ts'
import noCachedRejection from './no-cached-rejection.ts'
import noEngineLiteral from './no-engine-literal.ts'
import noHexColor from './no-hex-color.ts'
import noShortcutInTitle from './no-shortcut-in-title.ts'
import noTestTiming from './no-test-timing.ts'
import noUnitText from './no-unit-text.ts'
import oneDispatcher from './one-dispatcher.ts'
import oneModal from './one-modal.ts'
import ownCss from './own-css.ts'
import primitives from './primitives.ts'
import wayOut from './way-out.ts'

export default definePlugin({
  meta: { name: 'satz' },
  rules: {
    'dismiss-in-popover': dismissInPopover,
    'message-period': messagePeriod,
    'no-cached-rejection': noCachedRejection,
    'no-engine-literal': noEngineLiteral,
    'no-hex-color': noHexColor,
    'no-shortcut-in-title': noShortcutInTitle,
    'no-test-timing': noTestTiming,
    'no-unit-text': noUnitText,
    'one-dispatcher': oneDispatcher,
    'one-modal': oneModal,
    'own-css': ownCss,
    primitives,
    'way-out': wayOut,
  },
})
