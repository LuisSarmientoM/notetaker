export type TableAlignment = 'left' | 'center' | 'right' | null

export type MarkdownTable = {
  header: string[]
  align: TableAlignment[]
  rows: string[][]
}

function splitRow(line: string) {
  const cells: string[] = ['']
  const source = line.trim()
  let endsWithSeparator = false
  for (let i = Number(source.startsWith('|')); i < source.length; i++) {
    const char = source[i]
    endsWithSeparator = char === '|'
    if (endsWithSeparator) cells.push('')
    else if (char === '\\' && source[i + 1] === '|') {
      cells[cells.length - 1] += '|'
      i++
    } else cells[cells.length - 1] += char
  }
  if (endsWithSeparator) cells.pop()
  return cells.map((cell) => cell.trim())
}

export function parseTable(source: string): MarkdownTable {
  const [heading = '', delimiter = '', ...body] = source.trim().split(/\r?\n/u)
  const header = splitRow(heading)
  const markers = splitRow(delimiter)
  const align = header.map((_, col) => {
    const marker = markers[col] ?? ''
    return marker.startsWith(':') ? (marker.endsWith(':') ? 'center' : 'left') : (marker.endsWith(':') ? 'right' : null)
  })
  return { header, align, rows: body.map((line) => {
    const cells = splitRow(line)
    return header.map((_, col) => cells[col] ?? '')
  }) }
}

export function formatTable({ header, align, rows }: MarkdownTable): string {
  const [heading, ...body] = [header, ...rows].map((row) => row.map((cell) => cell.replaceAll('|', '\\|')))
  const widths = heading.map((cell) => cell.length)
  for (const row of body) row.forEach((cell, col) => { widths[col] = Math.max(widths[col], cell.length) })
  const width = widths.map((value) => Math.max(3, value))
  const delimiter = width.map((size, col) => {
    const left = align[col] === 'left' || align[col] === 'center' ? ':' : ''
    const right = align[col] === 'right' || align[col] === 'center' ? ':' : ''
    return left + '-'.repeat(size - left.length - right.length) + right
  })
  const line = (cells: string[]) => `| ${cells.map((cell, col) => cell.padEnd(width[col])).join(' | ')} |`
  return [heading, delimiter, ...body].map(line).join('\n')
}

export function insertRow(table: MarkdownTable, at: number): MarkdownTable {
  return { ...table, rows: table.rows.toSpliced(at, 0, table.header.map(() => '')) }
}

export function deleteRow(table: MarkdownTable, at: number): MarkdownTable {
  return at < 0 || at >= table.rows.length ? table : { ...table, rows: table.rows.toSpliced(at, 1) }
}

export function insertColumn(table: MarkdownTable, at: number): MarkdownTable {
  return {
    header: table.header.toSpliced(at, 0, ''),
    align: table.align.toSpliced(at, 0, null),
    rows: table.rows.map((row) => row.toSpliced(at, 0, '')),
  }
}

export function deleteColumn(table: MarkdownTable, at: number): MarkdownTable {
  if (table.header.length <= 1 || at < 0 || at >= table.header.length) return table
  return {
    header: table.header.toSpliced(at, 1),
    align: table.align.toSpliced(at, 1),
    rows: table.rows.map((row) => row.toSpliced(at, 1)),
  }
}

export function setCell(table: MarkdownTable, row: number, col: number, text: string): MarkdownTable {
  if (col < 0 || col >= table.header.length || row < -1 || row >= table.rows.length) return table
  const cells = row === -1 ? table.header : table.rows[row]
  const value = text.replace(/\r\n?|\n/gu, ' ').trim()
  if (cells[col] === value) return table
  const updated = cells.with(col, value)
  return row === -1 ? { ...table, header: updated } : { ...table, rows: table.rows.with(row, updated) }
}

export function setAlign(table: MarkdownTable, col: number, value: TableAlignment): MarkdownTable {
  if (col < 0 || col >= table.header.length || table.align[col] === value) return table
  return { ...table, align: table.align.with(col, value) }
}
