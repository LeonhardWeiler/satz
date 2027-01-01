import { describe, expect, it } from 'vite-plus/test'
import { MM } from './types'
import { UNITS, evalExpr, limits, round, step, within } from './field'

describe('evalExpr', () => {
  it('reads numbers with a comma or a point', () => {
    expect(evalExpr('12,5', 0, 'mm')).toBe(12.5)
    expect(evalExpr(' .5 ', 0, 'mm')).toBe(0.5)
  })

  it('computes with precedence and brackets', () => {
    expect(evalExpr('2+3*4', 0, 'mm')).toBe(14)
    expect(evalExpr('(2+3)×4', 0, 'mm')).toBe(20)
    expect(evalExpr('10 − 2 x 3', 0, 'mm')).toBe(4)
    expect(evalExpr('-(4-6)', 0, 'mm')).toBe(2)
  })

  it('applies a leading operator to the current value', () => {
    expect(evalExpr('+5', 10, 'mm')).toBe(15)
    expect(evalExpr('*2', 10, 'mm')).toBe(20)
    expect(evalExpr('/4', 10, 'mm')).toBe(2.5)
    expect(evalExpr('-5', 10, 'mm')).toBe(-5)
  })

  it('converts units into the unit of the field', () => {
    expect(evalExpr('1cm', 0, 'mm')).toBe(10)
    expect(evalExpr('1in', 0, 'mm')).toBeCloseTo(25.4)
    expect(evalExpr('72pt', 0, 'mm')).toBeCloseTo(25.4)
    expect(evalExpr('1in', 0, 'pt')).toBeCloseTo(72)
    expect(evalExpr('10mm + 1cm', 0, 'mm')).toBe(20)
    expect(evalExpr('50%', 0, '%')).toBe(50)
    expect(evalExpr('3mm', 0, '°')).toBe(3)
  })

  it('rejects what is not an expression', () => {
    for (const s of ['', 'abc', '1+', '(1', '1)', '2..3', '1/0', '5km']) expect(evalExpr(s, 1, 'mm')).toBeNull()
  })
})

describe('step', () => {
  it('is 1, 10 with Shift and 0.1 with Alt except on integer fields', () => {
    expect(step({ shiftKey: false, altKey: false })).toBe(1)
    expect(step({ shiftKey: true, altKey: false })).toBe(10)
    expect(step({ shiftKey: false, altKey: true })).toBe(0.1)
    expect(step({ shiftKey: false, altKey: true }, true)).toBe(1)
  })
})

describe('limits', () => {
  it.each(Object.entries(UNITS))('stops the step buttons at min and max in %s', (_, per) => {
    const [min, max] = [2 * MM, 20000 * MM]
    const at = (v: number) => limits(round(v / per, 2), min, max, per, 2)
    expect(at(min)).toEqual([true, false])
    expect(at(max)).toEqual([false, true])
    expect(at((min + max) / 2)).toEqual([false, false])
  })
})

describe('within', () => {
  it.each(Object.entries(UNITS))('rounds to a value the engine takes in %s', (_, per) => {
    expect(within(-3.5, 1, 14400, per, 2)).toBe(1)
    expect(within(1e9, 1, 14400, per, 2)).toBe(14400)
    expect(within(12.345, 1, 14400, per, 2)).toBeCloseTo(round(12.345, 2) * per)
  })
})
