import type { TaskHit } from './api'

type TaskGroup = { title: string; folder: string; tasks: TaskHit[] }

export function taskQuery(filter: string, includeDone: boolean): string {
  const query = filter.trim()
  return includeDone ? (query ? `${query} hechas` : 'hechas') : query
}

export function groupTasks(hits: readonly TaskHit[]): TaskGroup[] {
  const groups = new Map<string, TaskGroup>()
  for (const hit of hits) {
    let group = groups.get(hit.title)
    if (!group) {
      group = { title: hit.title, folder: hit.folder, tasks: [] }
      groups.set(hit.title, group)
    }
    group.tasks.push(hit)
  }
  return [...groups.values()]
}
