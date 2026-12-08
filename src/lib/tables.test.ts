import { describe, expect, it } from 'vitest'
import { deleteColumn, deleteRow, formatTable, insertColumn, insertRow, parseTable, setAlign, setCell } from './tables'

const source = 'Name | Place\n:--- | ---:\n[[Note]]\n| A\\|B | Here |'
const table = () => parseTable(source)

describe('Markdown tables', () => {
  it('accepts optional outer pipes, escaped pipes, and ragged rows', () => {
    expect(table()).toEqual({
      header: ['Name', 'Place'], align: ['left', 'right'], rows: [['[[Note]]', ''], ['A|B', 'Here']],
    })
  })

  it('pads columns and generates all four delimiter forms', () => {
    const parsed = parseTable('| a | b | c | d |\n| --- | :-- | :-: | --: |\n| wide | | x | yy |')
    expect(formatTable(parsed)).toBe('| a    | b   | c   | d   |\n| ---- | :-- | :-: | --: |\n| wide |     | x   | yy  |')
  })

  it('round-trips escaped pipes and formats idempotently', () => {
    const edited = setCell(table(), 0, 1, 'X|Y')
    const formatted = formatTable(edited)
    expect(formatted).toContain('X\\|Y')
    expect(parseTable(formatted)).toEqual(edited)
    expect(formatTable(parseTable(formatted))).toBe(formatted)
  })

  it('inserts and removes body rows without removing the header', () => {
    const start = table()
    const inserted = insertRow(start, 1)
    expect(inserted.rows).toEqual([['[[Note]]', ''], ['', ''], ['A|B', 'Here']])
    expect(deleteRow(inserted, 1)).toEqual(start)
    expect(deleteRow(start, -1)).toEqual(start)
    expect(deleteRow(deleteRow(start, 0), 0)).toEqual({ ...start, rows: [] })
  })

  it('inserts and removes columns alongside their alignment, keeping the last column', () => {
    const start = table()
    const inserted = insertColumn(start, 1)
    expect(inserted).toEqual({ header: ['Name', '', 'Place'], align: ['left', null, 'right'], rows: [['[[Note]]', '', ''], ['A|B', '', 'Here']] })
    expect(deleteColumn(inserted, 1)).toEqual(start)
    const one = deleteColumn(start, 0)
    expect(one).toEqual({ header: ['Place'], align: ['right'], rows: [[''], ['Here']] })
    expect(deleteColumn(one, 0)).toEqual(one)
  })

  it('sets header and body cells and column alignment without mutating input', () => {
    const start = table()
    const edited = setAlign(setCell(setCell(start, -1, 0, 'New'), 1, 1, 'There'), 0, 'center')
    expect(edited).toEqual({ header: ['New', 'Place'], align: ['center', 'right'], rows: [['[[Note]]', ''], ['A|B', 'There']] })
    expect(start).toEqual(table())
    expect(setCell(start, 3, 0, 'ignored')).toEqual(start)
    expect(setAlign(start, 3, null)).toEqual(start)
  })
})
