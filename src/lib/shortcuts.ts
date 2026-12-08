export type ShortcutModifier = '⌘' | 'Ctrl'
type ShortcutEvent = Pick<KeyboardEvent, 'key' | 'metaKey' | 'ctrlKey' | 'altKey' | 'shiftKey'>

export const generalShortcuts = {
  newNote: { key: 'n', description: 'Nueva nota' },
  search: { key: 'k', description: 'Buscar' },
  preview: { key: 'e', description: 'Alternar entre vista en vivo y lectura' },
  sidebar: { key: 'b', description: 'Mostrar u ocultar la barra lateral' },
  outline: { key: 'Shift+O', description: 'Esquema de la nota' },
  split: { key: '\\', description: 'Dividir la vista' },
  daily: { key: 'd', description: 'Nota del día' },
  calendar: { key: 'Shift+C', description: 'Calendario' },
  tasks: { key: 't', description: 'Tareas' },
  newTab: { key: 'Shift+T', description: 'Nueva pestaña' },
  closeTab: { key: 'w', description: 'Cerrar la pestaña activa' },
  help: { key: '?', description: 'Atajos de teclado' },
} as const

type GlobalAction = keyof typeof generalShortcuts
const globalActions = Object.keys(generalShortcuts) as GlobalAction[]

export const shortcutGroups = [
  { title: 'General', modified: true, shortcuts: Object.values(generalShortcuts) },
  {
    title: 'Editor', modified: false, shortcuts: [
      { key: '[[', description: 'Autocompletar notas' },
      { key: '#', description: 'Autocompletar etiquetas' },
      { key: 'Tab', description: 'Aceptar la sugerencia' },
      { key: 'Pegar imagen', description: 'Guardar la imagen en attachments/' },
      { key: '▾ en el margen', description: 'Plegar o desplegar una sección o una lista' },
      { key: 'Tab/⇧Tab en listas', description: 'Anidar o desanidar el elemento con sus subelementos' },
    ],
  },
  {
    title: 'Pestañas de notas', modified: false, shortcuts: [
      { key: '←/→', description: 'Mover el foco entre las pestañas' },
      { key: 'Inicio/Fin', description: 'Enfocar la primera o la última pestaña' },
      { key: 'Enter/Espacio', description: 'Activar la pestaña enfocada' },
      { key: 'Supr', description: 'Cerrar la pestaña enfocada' },
    ],
  },
  {
    title: 'Búsqueda', modified: false, shortcuts: [
      { key: '↑/↓', description: 'Moverse por los resultados' },
      { key: 'Enter', description: 'Abrir el resultado' },
      { key: 'Tab', description: 'Completar el filtro' },
      { key: 'Esc', description: 'Cerrar' },
    ],
  },
]

export function shortcutModifier(platform: string, userAgent: string): ShortcutModifier {
  return (/^Mac/i.test(platform) || /\bMacintosh\b/i.test(userAgent)) ? '⌘' : 'Ctrl'
}

export function formatShortcut(key: string, modifier: ShortcutModifier): string {
  const shifted = key.startsWith('Shift+')
  const symbol = (shifted ? key.slice(6) : key).toUpperCase()
  const prefix = modifier === '⌘' ? (shifted ? '⌘⇧' : '⌘') : (shifted ? 'Ctrl+Shift+' : 'Ctrl+')
  return `${prefix}${symbol}`
}

export function shortcutForEvent(event: ShortcutEvent): GlobalAction | undefined {
  if (!(event.metaKey || event.ctrlKey) || event.altKey) return
  const key = event.key.toLowerCase()
  if (key === generalShortcuts.help.key || (key === '/' && event.shiftKey)) return 'help'
  const combination = event.shiftKey ? `shift+${key}` : key
  return globalActions.find((action) => generalShortcuts[action].key.toLowerCase() === combination)
}
